// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::process::Command;

#[test]
fn cli_renders_hardened_unit_and_validates() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-init-systemd");
    let path = std::env::temp_dir().join(format!(
        "sigmaos-init-systemd-it-{}-{}.service",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));

    // Act
    let rendered = Command::new(bin)
        .args(["render-unit", "sigma-demo", "/usr/bin/sigma-demo", "Demo"])
        .output()
        .expect("render");
    assert!(rendered.status.success());
    std::fs::write(&path, &rendered.stdout).unwrap();
    let val = Command::new(bin)
        .args(["validate", path.to_str().unwrap()])
        .output()
        .expect("validate");
    let bad = Command::new(bin)
        .args(["render-unit", "sigma-demo", "relative/bin"])
        .output()
        .expect("bad render");

    // Assert
    let text = String::from_utf8_lossy(&rendered.stdout);
    assert!(text.contains("NoNewPrivileges=true"));
    assert!(text.contains("ProtectSystem=strict"));
    assert!(val.status.success());
    assert!(!bad.status.success());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn cli_render_unit_flags_and_validation_aaa() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-init-systemd");

    // Act
    let out = Command::new(bin)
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
    let bad_type = Command::new(bin)
        .args(["render-unit", "x", "/usr/bin/x", "D", "--type", "bogus"])
        .output()
        .expect("bad type");
    let bad_env = Command::new(bin)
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
