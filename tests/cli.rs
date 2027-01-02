// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! CLI contract tests for `sigmaos-init-systemd` (help/version exit 0,
//! usage errors exit 2, operational failures exit 1, convert/enable
//! lifecycle plus the standalone render/validate contract).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-init-systemd"))
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sigmaos-init-systemd-cli-{}-{}-{}",
        std::process::id(),
        tag,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

const UNIT: &str = "\
[Unit]
Description=SigmaOS agent supervisor

[Service]
ExecStart=/usr/bin/sigmaos-agent --foreground
Restart=always

[Install]
WantedBy=multi-user.target
";

#[test]
fn help_and_version_exit_zero_on_stdout_aaa() {
    // Arrange / Act / Assert
    for flag in ["--help", "-h"] {
        let out = bin().arg(flag).output().expect("run");
        assert!(out.status.success(), "{flag} failed");
        assert!(String::from_utf8_lossy(&out.stdout).contains("usage:"));
    }
    for flag in ["--version", "-V"] {
        let out = bin().arg(flag).output().expect("run");
        assert!(out.status.success(), "{flag} failed");
        assert!(String::from_utf8_lossy(&out.stdout).contains("sigmaos-init-systemd"));
    }
}

#[test]
fn usage_errors_exit_two_aaa() {
    // Arrange / Act / Assert
    let out = bin().arg("definitely-not-a-command").output().expect("run");
    assert_eq!(out.status.code(), Some(2));
    assert!(!out.stderr.is_empty());
    let out = bin().arg("convert").output().expect("run");
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn convert_writes_normalized_unit_and_wants_links_aaa() {
    // Arrange
    let dir = scratch("convert");
    let unit = dir.join("sigma-agent.service");
    fs::write(&unit, UNIT).expect("unit file");
    let out = dir.join("root");
    // Act
    let status = bin()
        .arg("convert")
        .arg("--unit")
        .arg(&unit)
        .arg("--out")
        .arg(&out)
        .arg("--json")
        .output()
        .expect("convert");
    // Assert
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    assert!(out.join("sigma-agent.service").is_file());
    assert!(out
        .join("multi-user.wants/sigma-agent.service")
        .symlink_metadata()
        .is_ok());
    assert!(String::from_utf8_lossy(&status.stdout).contains("\"unit\":\"sigma-agent.service\""));

    let dry = dir.join("root-dry");
    let status = bin()
        .arg("convert")
        .arg("--unit")
        .arg(&unit)
        .arg("--out")
        .arg(&dry)
        .arg("--dry-run")
        .output()
        .expect("dry convert");
    assert!(status.status.success());
    assert!(!dry.join("sigma-agent.service").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn enable_disable_and_is_enabled_lifecycle_aaa() {
    // Arrange
    let dir = scratch("lifecycle");
    let state = dir.join("state");
    // Act
    let enabled = bin()
        .arg("is-enabled")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .arg("--json")
        .output()
        .expect("is-enabled before");
    // Assert
    assert_eq!(enabled.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&enabled.stdout).contains("\"enabled\":false"));

    let enable = bin()
        .arg("enable")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .output()
        .expect("enable");
    assert!(enable.status.success());

    let dry = bin()
        .arg("disable")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .arg("--dry-run")
        .output()
        .expect("dry disable");
    assert!(dry.status.success());
    assert!(state
        .join("multi-user.wants/sigma-agent.service")
        .symlink_metadata()
        .is_ok());

    let after = bin()
        .arg("is-enabled")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .output()
        .expect("is-enabled after");
    assert!(after.status.success());
    assert_eq!(String::from_utf8_lossy(&after.stdout).trim(), "true");

    let disable = bin()
        .arg("disable")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .output()
        .expect("disable");
    assert!(disable.status.success());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_renders_hardened_unit_and_validates_aaa() {
    // Arrange
    let dir = scratch("render");
    let path = dir.join("sigma-demo.service");
    // Act
    let rendered = bin()
        .args(["render-unit", "sigma-demo", "/usr/bin/sigma-demo", "Demo"])
        .output()
        .expect("render");
    fs::write(&path, &rendered.stdout).unwrap();
    let val = bin()
        .args(["validate", path.to_str().unwrap()])
        .output()
        .expect("validate");
    let level = bin().arg("default-target").output().expect("target");
    let bad = bin()
        .args(["render-unit", "sigma-demo", "relative/bin"])
        .output()
        .expect("bad render");
    // Assert
    let text = String::from_utf8_lossy(&rendered.stdout);
    assert!(text.contains("NoNewPrivileges=true"));
    assert!(text.contains("ProtectSystem=strict"));
    assert!(val.status.success());
    assert_eq!(
        String::from_utf8_lossy(&level.stdout).trim(),
        "multi-user.target"
    );
    assert!(!bad.status.success());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_render_unit_flags_and_validation_aaa() {
    // Arrange
    // Act
    let out = bin()
        .args([
            "render-unit",
            "sigma-oneshot",
            "/usr/bin/x",
            "Oneshot",
            "--type",
            "oneshot",
            "--user",
            "sigmaos",
            "--group",
            "sigmaos",
            "--env",
            "FOO=bar",
            "--env",
            "BAZ=1",
            "--restart",
            "always",
            "--after",
            "network.target",
            "--wanted-by",
            "multi-user.target",
        ])
        .output()
        .expect("render");
    let bad_type = bin()
        .args(["render-unit", "x", "/usr/bin/x", "D", "--type", "bogus"])
        .output()
        .expect("bad type");
    let bad_env = bin()
        .args(["render-unit", "x", "/usr/bin/x", "D", "--env", "1BAD=v"])
        .output()
        .expect("bad env");
    // Assert
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Type=oneshot"));
    assert!(text.contains("User=sigmaos"));
    assert!(text.contains("Restart=always"));
    assert!(text.contains("Environment=\"FOO=bar BAZ=1\""));
    assert!(text.contains("After=network.target"));
    assert!(!bad_type.status.success());
    assert!(!bad_env.status.success());
}

#[test]
fn convert_reports_missing_unit_as_operational_failure_aaa() {
    // Arrange
    let dir = scratch("missing");
    // Act
    let out = bin()
        .arg("convert")
        .arg("--unit")
        .arg(dir.join("nope.service"))
        .arg("--out")
        .arg(dir.join("out"))
        .output()
        .expect("missing unit");
    // Assert
    assert_eq!(out.status.code(), Some(1));
    assert!(!out.stderr.is_empty());
    let _ = fs::remove_dir_all(&dir);
}
