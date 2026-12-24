// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
#![deny(clippy::all)]
//! sigmaos-init-systemd — systemd service unit renderer and validator.

use std::env;
use std::fs;
use std::process::ExitCode;

const USAGE: &str = "usage: sigmaos-init-systemd <command> [args]\n\
commands:\n\
  render-unit <name> <exec-start> [description] [flags]  emit hardened .service unit\n\
  validate <file>                                validate [Unit]/[Service]/[Install] sections\n\
  default-target                                 print default boot target\n\
render-unit flags:\n\
  --type simple|oneshot|notify|forking|idle|dbus\n\
  --user NAME  --group NAME  --restart POLICY\n\
  --env KEY=VALUE (repeatable)  --after UNIT (repeatable)\n\
  --wanted-by TARGET";

const SERVICE_TYPES: &[&str] = &["simple", "oneshot", "notify", "forking", "idle", "dbus"];
const RESTART_POLICIES: &[&str] = &[
    "no",
    "on-success",
    "on-failure",
    "on-abnormal",
    "on-watchdog",
    "on-abort",
    "always",
];

#[derive(Default)]
struct UnitOptions {
    service_type: Option<String>,
    user: Option<String>,
    group: Option<String>,
    restart: Option<String>,
    environment: Vec<(String, String)>,
    after: Vec<String>,
    wanted_by: Option<String>,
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

fn render_unit(
    name: &str,
    exec_start: &str,
    desc: &str,
    opts: &UnitOptions,
) -> Result<String, String> {
    if !valid_name(name) {
        return Err(format!("invalid unit name '{name}'"));
    }
    if !valid_exec(exec_start) {
        return Err(format!(
            "ExecStart must be an absolute path: '{exec_start}'"
        ));
    }
    if let Some(t) = &opts.service_type {
        if !SERVICE_TYPES.contains(&t.as_str()) {
            return Err(format!("unsupported Type '{t}'"));
        }
    }
    if let Some(r) = &opts.restart {
        if !RESTART_POLICIES.contains(&r.as_str()) {
            return Err(format!("unsupported Restart '{r}'"));
        }
    }
    for (k, v) in &opts.environment {
        if !valid_env(k, v) {
            return Err(format!("invalid Environment '{k}={v}'"));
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

fn validate_unit(text: &str) -> Result<(), String> {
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
                return Err(format!("line {}: unclosed section '{line}'", idx + 1));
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
            return Err(format!(
                "line {}: expected Key=Value, got '{line}'",
                idx + 1
            ));
        };
        if section == "Service" && k.trim() == "ExecStart" {
            if !valid_exec(v.trim()) {
                return Err(format!("line {}: ExecStart must start with '/'", idx + 1));
            }
            has_exec = true;
        }
    }
    if !has_unit || !has_service || !has_exec {
        return Err("unit must contain [Unit], [Service], and ExecStart=".to_string());
    }
    Ok(())
}

fn take_value(args: &[String], i: &mut usize, flag: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("{flag} requires a value"))
}

fn parse_render_args(args: &[String]) -> Result<(String, String, String, UnitOptions), String> {
    if args.len() < 3 {
        return Err(USAGE.to_string());
    }
    let name = args[1].clone();
    let exec = args[2].clone();
    let mut opts = UnitOptions::default();
    let mut desc = String::new();
    let mut i = 3;
    // First non-flag arg after exec is the description.
    if i < args.len() && !args[i].starts_with('-') {
        desc = args[i].clone();
        i += 1;
    }
    while i < args.len() {
        match args[i].as_str() {
            "--type" => opts.service_type = Some(take_value(args, &mut i, "--type")?),
            "--user" => opts.user = Some(take_value(args, &mut i, "--user")?),
            "--group" => opts.group = Some(take_value(args, &mut i, "--group")?),
            "--restart" => opts.restart = Some(take_value(args, &mut i, "--restart")?),
            "--wanted-by" => opts.wanted_by = Some(take_value(args, &mut i, "--wanted-by")?),
            "--env" => {
                let v = take_value(args, &mut i, "--env")?;
                let Some((k, val)) = v.split_once('=') else {
                    return Err(format!("--env expects KEY=VALUE, got '{v}'"));
                };
                opts.environment.push((k.to_string(), val.to_string()));
            }
            "--after" => opts.after.push(take_value(args, &mut i, "--after")?),
            other => return Err(format!("unknown flag '{other}'")),
        }
        i += 1;
    }
    Ok((name, exec, desc, opts))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match cmd {
        "-h" | "--help" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        "default-target" => {
            println!("multi-user.target");
            ExitCode::SUCCESS
        }
        "render-unit" => match parse_render_args(&args) {
            Ok((name, exec, desc, opts)) => match render_unit(&name, &exec, &desc, &opts) {
                Ok(u) => {
                    print!("{u}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("sigmaos-init-systemd: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(e) => {
                eprintln!("sigmaos-init-systemd: {e}");
                ExitCode::from(2)
            }
        },
        "validate" => {
            let Some(file) = args.get(1) else {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            };
            let text = match fs::read_to_string(file) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("sigmaos-init-systemd: {file}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match validate_unit(&text) {
                Ok(()) => {
                    println!("valid: {file}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("sigmaos-init-systemd: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        other => {
            eprintln!("sigmaos-init-systemd: unknown command '{other}'");
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
