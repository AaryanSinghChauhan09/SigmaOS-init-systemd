// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! sigmaos-init-systemd — systemd unit rendering/normalization and
//! enable-state (`.wants` membership) management for SigmaOS.
//!
//! The crate deliberately has zero third-party dependencies so overlay
//! builds stay offline-reproducible. Everything the CLI does is available
//! as pure library calls with typed errors, which keeps maintainer-script
//! consumers (`enable`, `disable`, `is-enabled`) testable without a live
//! init system.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Errors surfaced by unit parsing, unit rendering, or enable-state updates.
#[derive(Debug, PartialEq, Eq)]
pub enum InitSystemdError {
    /// Malformed unit text (missing `=`, stray section header, and so on).
    Parse(String),
    /// Well-formed text that violates translation invariants.
    Semantic(String),
    /// Filesystem access failed.
    Io(String),
}

impl fmt::Display for InitSystemdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(m) => write!(f, "unit parse error: {m}"),
            Self::Semantic(m) => write!(f, "unit semantic error: {m}"),
            Self::Io(m) => write!(f, "i/o error: {m}"),
        }
    }
}

impl std::error::Error for InitSystemdError {}

const SERVICE_TYPES: [&str; 6] = ["simple", "oneshot", "notify", "forking", "idle", "dbus"];
const RESTART_POLICIES: [&str; 7] = [
    "no",
    "on-success",
    "on-failure",
    "on-abnormal",
    "on-watchdog",
    "on-abort",
    "always",
];

/// Explicit render options for the standalone unit renderer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitOptions {
    /// `[Service] Type=` policy.
    pub service_type: Option<String>,
    /// `[Service] User=` drop-credential account.
    pub user: Option<String>,
    /// `[Service] Group=` drop-credential group.
    pub group: Option<String>,
    /// `[Service] Restart=` policy.
    pub restart: Option<String>,
    /// `[Service] Environment=` assignments.
    pub environment: Vec<(String, String)>,
    /// `[Unit] After=` ordering references.
    pub after: Vec<String>,
    /// `[Install] WantedBy=` target.
    pub wanted_by: Option<String>,
}

/// Parsed subset of a systemd-style unit file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemdUnit {
    /// Unit identifier (`sigma-agent.service`).
    pub name: String,
    /// `[Unit] Description=`.
    pub description: Option<String>,
    /// `[Service] ExecStart=` split into argv with quoting honoured.
    pub exec_start: Option<Vec<String>>,
    /// `[Service] Restart=` policy.
    pub restart: Option<String>,
    /// `[Service] User=` drop-credential account.
    pub user: Option<String>,
    /// `[Service] WorkingDirectory=`.
    pub working_directory: Option<String>,
    /// `[Install] WantedBy=` targets.
    pub wanted_by: Vec<String>,
    /// `[Service] Environment=` assignments.
    pub environment: Vec<String>,
    /// `[Unit] After=` ordering references.
    pub after: Vec<String>,
}

/// Split a `key=value` pair on the first `=`, trimming surrounding space.
fn split_assignment(line: &str) -> Result<(String, String), InitSystemdError> {
    let (key, value) = line
        .split_once('=')
        .ok_or_else(|| InitSystemdError::Parse(format!("assignment without '=': {line}")))?;
    Ok((key.trim().to_string(), value.trim().to_string()))
}

/// Shell-compatible argv splitter honouring single/double quotes and
/// backslash escapes; used for `ExecStart=` translation.
pub fn split_argv(input: &str) -> Result<Vec<String>, InitSystemdError> {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = input.chars().peekable();
    let mut started_word = false;
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                started_word = true;
                for inner in chars.by_ref() {
                    if inner == '\'' {
                        break;
                    }
                    current.push(inner);
                }
            }
            '"' => {
                started_word = true;
                let mut escaped = false;
                for inner in chars.by_ref() {
                    if escaped {
                        current.push(inner);
                        escaped = false;
                        continue;
                    }
                    match inner {
                        '\\' => escaped = true,
                        '"' => break,
                        other => current.push(other),
                    }
                }
            }
            '\\' => {
                started_word = true;
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            c if c.is_whitespace() => {
                if started_word {
                    words.push(std::mem::take(&mut current));
                    started_word = false;
                }
            }
            other => {
                started_word = true;
                current.push(other);
            }
        }
    }
    if started_word {
        words.push(current);
    }
    if words.is_empty() {
        return Err(InitSystemdError::Semantic("empty argv".to_string()));
    }
    Ok(words)
}

/// Parse a systemd-style unit file body into a [`SystemdUnit`].
pub fn parse_unit(name: &str, text: &str) -> Result<SystemdUnit, InitSystemdError> {
    let mut unit = SystemdUnit {
        name: name.to_string(),
        description: None,
        exec_start: None,
        restart: None,
        user: None,
        working_directory: None,
        wanted_by: Vec::new(),
        environment: Vec::new(),
        after: Vec::new(),
    };
    let mut section = String::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            if section.is_empty() {
                return Err(InitSystemdError::Parse(format!(
                    "line {}: empty section header",
                    index + 1
                )));
            }
            continue;
        }
        let (key, value) = split_assignment(line)?;
        match (section.as_str(), key.as_str()) {
            ("Unit", "Description") => unit.description = Some(value),
            ("Unit", "After") => unit.after.extend(split_list(&value)),
            ("Service", "ExecStart") => {
                let argv = split_argv(&value)?;
                unit.exec_start = Some(argv);
            }
            ("Service", "Restart") => {
                if !RESTART_POLICIES.contains(&value.as_str()) {
                    return Err(InitSystemdError::Semantic(format!(
                        "unsupported Restart= policy '{value}'"
                    )));
                }
                unit.restart = Some(value);
            }
            ("Service", "User") => unit.user = Some(value),
            ("Service", "WorkingDirectory") => unit.working_directory = Some(value),
            ("Service", "Environment") => unit.environment.push(value),
            ("Install", "WantedBy") => unit.wanted_by.extend(split_list(&value)),
            _ => {
                return Err(InitSystemdError::Parse(format!(
                    "line {}: '{key}' outside a recognised section",
                    index + 1
                )));
            }
        }
    }
    Ok(unit)
}

fn split_list(value: &str) -> Vec<String> {
    value
        .split_whitespace()
        .map(str::to_string)
        .collect::<Vec<String>>()
}

/// Unit file name derived from a unit identifier; rejects traversal shapes.
pub fn unit_file_name(unit: &str) -> Result<String, InitSystemdError> {
    if unit.is_empty()
        || unit.starts_with('.')
        || unit.contains('/')
        || unit.contains("..")
        || unit
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || "_.@:-".contains(c)))
    {
        return Err(InitSystemdError::Semantic(format!(
            "unsafe unit file name '{unit}'"
        )));
    }
    Ok(unit.to_string())
}

/// Directory name of the `.wants` membership group for an install target.
pub fn wants_dir_name(target: &str) -> Result<String, InitSystemdError> {
    let stem = target
        .strip_suffix(".target")
        .or_else(|| target.strip_suffix(".service"))
        .unwrap_or(target);
    if stem.is_empty()
        || stem
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || "_.@:-".contains(c)))
    {
        return Err(InitSystemdError::Semantic(format!(
            "unsafe install target '{target}'"
        )));
    }
    Ok(format!("{stem}.wants"))
}

fn valid_exec(cmd: &str) -> bool {
    cmd.starts_with('/') && !cmd.contains('\n')
}

fn valid_name(s: &str) -> bool {
    !s.trim().is_empty() && !s.contains(['/', ' ', '\n'])
}

fn valid_env(k: &str, v: &str) -> bool {
    let mut chars = k.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !v.contains('\n')
}

/// Render a hardened unit file from explicit parts; the library form of
/// the CLI `render-unit` command.
pub fn render_unit(
    name: &str,
    exec_start: &str,
    desc: &str,
    opts: &UnitOptions,
) -> Result<String, InitSystemdError> {
    if !valid_name(name) {
        return Err(InitSystemdError::Semantic(format!(
            "invalid unit name '{name}'"
        )));
    }
    unit_file_name(name)?;
    if !valid_exec(exec_start) {
        return Err(InitSystemdError::Semantic(format!(
            "ExecStart must be an absolute path: '{exec_start}'"
        )));
    }
    if let Some(t) = &opts.service_type {
        if !SERVICE_TYPES.contains(&t.as_str()) {
            return Err(InitSystemdError::Semantic(format!(
                "unsupported Type '{t}'"
            )));
        }
    }
    if let Some(r) = &opts.restart {
        if !RESTART_POLICIES.contains(&r.as_str()) {
            return Err(InitSystemdError::Semantic(format!(
                "unsupported Restart '{r}'"
            )));
        }
    }
    for (k, v) in &opts.environment {
        if !valid_env(k, v) {
            return Err(InitSystemdError::Semantic(format!(
                "invalid Environment '{k}={v}'"
            )));
        }
    }
    let desc = if desc.is_empty() {
        "SigmaOS Service"
    } else {
        desc
    };
    let after = if opts.after.is_empty() {
        "network.target".to_string()
    } else {
        opts.after.join(" ")
    };
    let mut unit = format!(
        "[Unit]\nDescription={desc}\nAfter={after}\n\n\
[Service]\nType={}\nExecStart={exec_start}\n",
        opts.service_type.as_deref().unwrap_or("simple")
    );
    if let Some(u) = &opts.user {
        unit.push_str(&format!("User={u}\n"));
    }
    if let Some(g) = &opts.group {
        unit.push_str(&format!("Group={g}\n"));
    }
    unit.push_str(&format!(
        "Restart={}\n",
        opts.restart.as_deref().unwrap_or("on-failure")
    ));
    if !opts.environment.is_empty() {
        let envs = opts
            .environment
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ");
        unit.push_str(&format!("Environment=\"{envs}\"\n"));
    }
    unit.push_str("NoNewPrivileges=true\nPrivateTmp=true\nProtectSystem=strict\n\n[Install]\n");
    unit.push_str(&format!(
        "WantedBy={}\n",
        opts.wanted_by.as_deref().unwrap_or("multi-user.target")
    ));
    Ok(unit)
}

/// Validate the section and `ExecStart=` shape of a unit file body.
pub fn validate_unit(text: &str) -> Result<(), InitSystemdError> {
    let mut section = String::new();
    let mut has_unit = false;
    let mut has_service = false;
    let mut has_exec = false;
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            let Some(name) = rest.strip_suffix(']') else {
                return Err(InitSystemdError::Parse(format!(
                    "line {}: unclosed section '{line}'",
                    idx + 1
                )));
            };
            section = name.to_string();
            if section == "Unit" {
                has_unit = true;
            } else if section == "Service" {
                has_service = true;
            }
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(InitSystemdError::Parse(format!(
                "line {}: expected Key=Value, got '{line}'",
                idx + 1
            )));
        };
        if section == "Service" && k.trim() == "ExecStart" && valid_exec(v.trim()) {
            has_exec = true;
        }
    }
    if !has_unit || !has_service || !has_exec {
        return Err(InitSystemdError::Semantic(
            "unit must contain [Unit], [Service], and ExecStart=".to_string(),
        ));
    }
    Ok(())
}

/// Generated systemd payload: ordered `(relative path, content)` pairs —
/// the normalized unit file plus the `.wants` membership links that
/// enable it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemdFiles {
    /// Unit the files were generated from.
    pub unit: String,
    /// Deterministically ordered file entries.
    pub files: Vec<(String, String)>,
}

impl SystemdFiles {
    /// Compact JSON rendering (stable ordering, no external crates).
    pub fn to_json(&self) -> String {
        let entries: Vec<String> = self
            .files
            .iter()
            .map(|(path, content)| {
                format!(
                    "{{\"path\":\"{}\",\"bytes\":{}}}",
                    json_escape(path),
                    content.len()
                )
            })
            .collect();
        format!(
            "{{\"unit\":\"{}\",\"files\":[{}]}}",
            json_escape(&self.unit),
            entries.join(",")
        )
    }
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn quote_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "\"\"".to_string();
    }
    if arg.chars().any(char::is_whitespace) || arg.contains('"') {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

/// Translate a parsed unit into a normalized, hardened unit file plus the
/// `.wants` membership links implied by `WantedBy=`.
///
/// Enable-state handling lives in [`set_enabled`] so translation itself
/// stays side-effect free.
pub fn unit_to_systemd(unit: &SystemdUnit) -> Result<SystemdFiles, InitSystemdError> {
    let file_name = unit_file_name(&unit.name)?;
    let argv = unit.exec_start.clone().ok_or_else(|| {
        InitSystemdError::Semantic(format!("unit '{}' has no ExecStart=", unit.name))
    })?;
    let program = argv.first().cloned().ok_or_else(|| {
        InitSystemdError::Semantic(format!("unit '{}' has an empty ExecStart=", unit.name))
    })?;
    if !program.starts_with('/') {
        return Err(InitSystemdError::Semantic(format!(
            "ExecStart program must be absolute: '{program}'"
        )));
    }
    let exec_line = argv
        .iter()
        .map(|arg| quote_arg(arg))
        .collect::<Vec<String>>()
        .join(" ");

    let mut body = String::new();
    body.push_str("[Unit]\n");
    body.push_str(&format!(
        "Description={}\n",
        unit.description.as_deref().unwrap_or("SigmaOS Service")
    ));
    let mut after = unit.after.clone();
    after.sort();
    after.dedup();
    if after.is_empty() {
        after.push("network.target".to_string());
    }
    body.push_str(&format!("After={}\n\n", after.join(" ")));
    body.push_str("[Service]\nType=simple\n");
    body.push_str(&format!("ExecStart={exec_line}\n"));
    if let Some(user) = &unit.user {
        body.push_str(&format!("User={user}\n"));
    }
    if let Some(dir) = &unit.working_directory {
        body.push_str(&format!("WorkingDirectory={dir}\n"));
    }
    body.push_str(&format!(
        "Restart={}\n",
        unit.restart.as_deref().unwrap_or("on-failure")
    ));
    let mut env: Vec<String> = Vec::new();
    for assignment in &unit.environment {
        let (key, value) = assignment.split_once('=').ok_or_else(|| {
            InitSystemdError::Semantic(format!("bad Environment= '{assignment}'"))
        })?;
        if key.is_empty() || key.contains(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            return Err(InitSystemdError::Semantic(format!(
                "bad Environment key in '{assignment}'"
            )));
        }
        env.push(format!("{key}={value}"));
    }
    env.sort();
    env.dedup();
    if !env.is_empty() {
        body.push_str(&format!("Environment=\"{}\"\n", env.join(" ")));
    }
    body.push_str("NoNewPrivileges=true\nPrivateTmp=true\nProtectSystem=strict\n\n");
    body.push_str("[Install]\n");
    if unit.wanted_by.is_empty() {
        body.push_str("WantedBy=multi-user.target\n");
    } else {
        let mut targets = unit.wanted_by.clone();
        targets.sort();
        targets.dedup();
        for target in targets {
            wants_dir_name(&target)?;
            body.push_str(&format!("WantedBy={target}\n"));
        }
    }

    let mut files: Vec<(String, String)> = Vec::new();
    files.push((file_name.clone(), body));
    for target in &unit.wanted_by {
        let dir = wants_dir_name(target)?;
        files.push((
            format!("{dir}/{file_name}"),
            format!("/etc/systemd/system/{file_name}\n"),
        ));
    }
    Ok(SystemdFiles {
        unit: unit.name.clone(),
        files,
    })
}

/// Write a [`SystemdFiles`] payload under `root`, honouring `dry_run`.
///
/// Unit entries are written atomically; `.wants` entries become symlinks
/// pointing at the installed unit path.
pub fn write_systemd_files(
    root: &Path,
    files: &SystemdFiles,
    dry_run: bool,
) -> Result<(), InitSystemdError> {
    for (relative, content) in &files.files {
        let mut path = PathBuf::from(root);
        let mut is_link = false;
        for component in Path::new(relative).components() {
            let as_str = component.as_os_str().to_string_lossy().to_string();
            if as_str == ".." {
                return Err(InitSystemdError::Semantic(format!(
                    "refusing traversal path '{relative}'"
                )));
            }
            if as_str.ends_with(".wants") {
                is_link = true;
            }
            path.push(as_str);
        }
        if dry_run {
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| InitSystemdError::Io(format!("mkdir {}: {e}", parent.display())))?;
        }
        if is_link {
            let target = content.trim_end();
            let tmp = path.with_extension("tmp");
            let _ = fs::remove_file(&tmp);
            std::os::unix::fs::symlink(target, &tmp)
                .map_err(|e| InitSystemdError::Io(format!("symlink {}: {e}", tmp.display())))?;
            if path.symlink_metadata().is_ok() {
                fs::remove_file(&path)
                    .map_err(|e| InitSystemdError::Io(format!("unlink {}: {e}", path.display())))?;
            }
            fs::rename(&tmp, &path)
                .map_err(|e| InitSystemdError::Io(format!("rename {}: {e}", path.display())))?;
        } else {
            let tmp = path.with_extension("tmp");
            fs::write(&tmp, content)
                .map_err(|e| InitSystemdError::Io(format!("write {}: {e}", tmp.display())))?;
            fs::rename(&tmp, &path)
                .map_err(|e| InitSystemdError::Io(format!("rename {}: {e}", path.display())))?;
        }
    }
    Ok(())
}

/// Read enable-state as `(unit, target)` pairs derived from the `.wants`
/// membership symlinks that actually exist under `root`.
pub fn read_enabled(root: &Path) -> Result<Vec<(String, String)>, InitSystemdError> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let groups = fs::read_dir(root)
        .map_err(|e| InitSystemdError::Io(format!("scan {}: {e}", root.display())))?;
    for group in groups {
        let group =
            group.map_err(|e| InitSystemdError::Io(format!("scan {}: {e}", root.display())))?;
        let dir_name = group.file_name().to_string_lossy().to_string();
        if !dir_name.ends_with(".wants") || !group.path().is_dir() {
            continue;
        }
        let target = dir_name.trim_end_matches(".wants").to_string();
        let members = fs::read_dir(group.path())
            .map_err(|e| InitSystemdError::Io(format!("scan {}: {e}", group.path().display())))?;
        for member in members {
            let member = member.map_err(|e| {
                InitSystemdError::Io(format!("scan {}: {e}", group.path().display()))
            })?;
            out.push((
                member.file_name().to_string_lossy().to_string(),
                target.clone(),
            ));
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// Set or clear a `.wants` membership symlink; returns whether state changed.
///
/// Writes are atomic (temp symlink plus rename) and skipped under `dry_run`.
pub fn set_enabled(
    root: &Path,
    unit: &str,
    target: &str,
    enabled: bool,
    dry_run: bool,
) -> Result<bool, InitSystemdError> {
    let file_name = unit_file_name(unit)?;
    let dir = wants_dir_name(target)?;
    let link = root.join(&dir).join(&file_name);
    let exists = link.symlink_metadata().is_ok();
    if exists == enabled {
        return Ok(false);
    }
    if dry_run {
        return Ok(true);
    }
    if enabled {
        fs::create_dir_all(root.join(&dir)).map_err(|e| {
            InitSystemdError::Io(format!("mkdir {}: {e}", root.join(&dir).display()))
        })?;
        let tmp = root.join(&dir).join(format!(".{file_name}.tmp"));
        let _ = fs::remove_file(&tmp);
        std::os::unix::fs::symlink(format!("/etc/systemd/system/{file_name}"), &tmp)
            .map_err(|e| InitSystemdError::Io(format!("symlink {}: {e}", tmp.display())))?;
        fs::rename(&tmp, &link)
            .map_err(|e| InitSystemdError::Io(format!("rename {}: {e}", link.display())))?;
    } else {
        fs::remove_file(&link)
            .map_err(|e| InitSystemdError::Io(format!("unlink {}: {e}", link.display())))?;
    }
    Ok(true)
}

/// Compact JSON rendering of the enable-state set.
pub fn enabled_to_json(entries: &[(String, String)]) -> String {
    let items: Vec<String> = entries
        .iter()
        .map(|(unit, target)| {
            format!(
                "{{\"unit\":\"{}\",\"target\":\"{}\"}}",
                json_escape(unit),
                json_escape(target)
            )
        })
        .collect();
    format!("{{\"enabled\":[{}]}}", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: &str = "\
[Unit]
Description=SigmaOS agent supervisor
After=network.target sigma-agent-logger.service

[Service]
ExecStart=/usr/bin/sigmaos-agent --foreground 'quoted arg'
Restart=on-failure
User=sigma-agent
WorkingDirectory=/var/lib/sigma-agent
Environment=SIGMAOS_AGENT_MODE=foreground
Environment=LOG_LEVEL=debug

[Install]
WantedBy=multi-user.target sigma-agent.target
";

    fn tmp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sigmaos-init-systemd-tests-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp root");
        dir
    }

    #[test]
    fn parse_unit_extracts_every_supported_field_aaa() {
        // Arrange
        // Act
        let unit = parse_unit("sigma-agent.service", UNIT).expect("parse");
        // Assert
        assert_eq!(
            unit.description.as_deref(),
            Some("SigmaOS agent supervisor")
        );
        assert_eq!(
            unit.exec_start.as_deref(),
            Some(
                &[
                    "/usr/bin/sigmaos-agent".to_string(),
                    "--foreground".to_string(),
                    "quoted arg".to_string()
                ][..]
            )
        );
        assert_eq!(unit.restart.as_deref(), Some("on-failure"));
        assert_eq!(unit.user.as_deref(), Some("sigma-agent"));
        assert_eq!(
            unit.wanted_by,
            vec!["multi-user.target", "sigma-agent.target"]
        );
    }

    #[test]
    fn parse_unit_rejects_malformed_line_aaa() {
        // Arrange
        let text = "[Unit]\nDescription missing separator\n";
        // Act
        let err = parse_unit("broken.service", text).unwrap_err();
        // Assert
        assert!(matches!(err, InitSystemdError::Parse(_)), "{err}");
    }

    #[test]
    fn parse_unit_rejects_unknown_restart_policy_aaa() {
        // Arrange
        let text = "[Service]\nExecStart=/usr/bin/true\nRestart=sometimes\n";
        // Act
        let err = parse_unit("broken.service", text).unwrap_err();
        // Assert
        assert!(matches!(err, InitSystemdError::Semantic(_)), "{err}");
    }

    #[test]
    fn unit_to_systemd_emits_normalized_unit_and_wants_links_aaa() {
        // Arrange
        let unit = parse_unit("sigma-agent.service", UNIT).expect("parse");
        // Act
        let files = unit_to_systemd(&unit).expect("translate");
        // Assert
        let paths: Vec<&str> = files.files.iter().map(|(p, _)| p.as_str()).collect();
        assert!(paths.contains(&"sigma-agent.service"));
        assert!(paths.contains(&"multi-user.wants/sigma-agent.service"));
        assert!(paths.contains(&"sigma-agent.wants/sigma-agent.service"));
        let body = &files
            .files
            .iter()
            .find(|(p, _)| p == "sigma-agent.service")
            .expect("unit file")
            .1;
        assert!(body.contains("ExecStart=/usr/bin/sigmaos-agent --foreground \"quoted arg\""));
        assert!(body.contains("User=sigma-agent"));
        assert!(body.contains("WorkingDirectory=/var/lib/sigma-agent"));
        assert!(body.contains("Restart=on-failure"));
        assert!(body.contains("Environment=\"LOG_LEVEL=debug SIGMAOS_AGENT_MODE=foreground\""));
        assert!(body.contains("NoNewPrivileges=true"));
        assert!(body.contains("WantedBy=multi-user.target"));
        assert!(files.to_json().contains("\"unit\":\"sigma-agent.service\""));
    }

    #[test]
    fn unit_to_systemd_requires_exec_start_aaa() {
        // Arrange
        let unit = SystemdUnit {
            name: "sigma-agent.service".to_string(),
            description: None,
            exec_start: None,
            restart: None,
            user: None,
            working_directory: None,
            wanted_by: Vec::new(),
            environment: Vec::new(),
            after: Vec::new(),
        };
        // Act
        let err = unit_to_systemd(&unit).unwrap_err();
        // Assert
        assert!(matches!(err, InitSystemdError::Semantic(_)), "{err}");
    }

    #[test]
    fn unit_and_target_names_reject_traversal_shapes_aaa() {
        // Arrange / Act / Assert
        assert!(unit_file_name("../escape").is_err());
        assert!(unit_file_name("has space.service").is_err());
        assert_eq!(
            unit_file_name("sigma-agent.service").expect("safe"),
            "sigma-agent.service"
        );
        assert!(wants_dir_name("../boot.target").is_err());
        assert_eq!(
            wants_dir_name("multi-user.target").expect("map"),
            "multi-user.wants"
        );
    }

    #[test]
    fn write_systemd_files_is_atomic_and_dry_run_safe_aaa() {
        // Arrange
        let root = tmp_root("write");
        let unit = parse_unit("sigma-agent.service", UNIT).expect("parse");
        let files = unit_to_systemd(&unit).expect("translate");
        // Act
        write_systemd_files(&root, &files, false).expect("write");
        // Assert
        assert!(root.join("sigma-agent.service").is_file());
        assert!(root
            .join("multi-user.wants/sigma-agent.service")
            .symlink_metadata()
            .is_ok());
        let dry_root = tmp_root("write-dry");
        write_systemd_files(&dry_root, &files, true).expect("dry run");
        assert!(!dry_root.join("sigma-agent.service").exists());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&dry_root);
    }

    #[test]
    fn set_enabled_toggles_membership_idempotently_and_rejects_unsafe_ids_aaa() {
        // Arrange
        let root = tmp_root("enable");
        // Act
        assert!(set_enabled(
            &root,
            "sigma-agent.service",
            "multi-user.target",
            true,
            false
        )
        .expect("enable"));
        assert!(!set_enabled(
            &root,
            "sigma-agent.service",
            "multi-user.target",
            true,
            false
        )
        .expect("re-enable"));
        // Assert
        let entries = read_enabled(&root).expect("read");
        assert_eq!(
            entries,
            vec![("sigma-agent.service".to_string(), "multi-user".to_string())]
        );
        assert!(enabled_to_json(&entries).contains("\"unit\":\"sigma-agent.service\""));
        assert!(set_enabled(&root, "../escape.service", "multi-user.target", true, false).is_err());
        assert!(set_enabled(&root, "sigma-agent.service", "../boot.target", true, false).is_err());
        assert!(set_enabled(
            &root,
            "sigma-agent.service",
            "multi-user.target",
            false,
            false
        )
        .expect("disable"));
        assert!(read_enabled(&root).expect("reread").is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn render_and_validate_unit_contract_aaa() {
        // Arrange
        let opts = UnitOptions {
            service_type: Some("oneshot".to_string()),
            user: Some("sigmaos".to_string()),
            group: Some("sigmaos".to_string()),
            restart: Some("always".to_string()),
            environment: vec![("FOO".to_string(), "bar".to_string())],
            after: vec!["network.target".to_string()],
            wanted_by: Some("multi-user.target".to_string()),
        };
        // Act
        let rendered =
            render_unit("sigma-demo", "/usr/bin/sigma-demo", "Demo", &opts).expect("render");
        let validated = validate_unit(&rendered);
        let bad_type = render_unit(
            "sigma-demo",
            "/usr/bin/sigma-demo",
            "Demo",
            &UnitOptions {
                service_type: Some("bogus".to_string()),
                ..UnitOptions::default()
            },
        );
        // Assert
        assert!(rendered.contains("Type=oneshot"));
        assert!(rendered.contains("User=sigmaos"));
        assert!(rendered.contains("Environment=\"FOO=bar\""));
        assert!(rendered.contains("NoNewPrivileges=true"));
        assert!(rendered.contains("ProtectSystem=strict"));
        assert!(validated.is_ok());
        assert!(bad_type.is_err());
        assert!(render_unit(
            "sigma-demo",
            "relative/bin",
            "Demo",
            &UnitOptions::default()
        )
        .is_err());
        assert!(validate_unit("[Unit]\nDescription=x\n").is_err());
    }
}
