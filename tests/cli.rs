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
