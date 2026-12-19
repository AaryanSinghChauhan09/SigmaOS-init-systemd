// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
#![deny(clippy::all)]
//! sigmaos-init-systemd — systemd service unit renderer and validator.

use std::env;
use std::fs;
use std::process::ExitCode;

const USAGE: &str = "usage: sigmaos-init-systemd <command> [args]\n\
commands:\n\
  render-unit <name> <exec-start> [description]  emit hardened .service unit\n\
  validate <file>                                validate [Unit]/[Service]/[Install] sections\n\
  default-target                                 print default boot target";

fn valid_exec(cmd: &str) -> bool {
    cmd.starts_with('/') && !cmd.contains('\n')
}

fn render_unit(name: &str, exec_start: &str, desc: &str) -> Result<String, String> {
    if name.trim().is_empty() || name.contains(['/', ' ', '\n']) {
        return Err(format!("invalid unit name '{name}'"));
    }
    if !valid_exec(exec_start) {
        return Err(format!(
            "ExecStart must be an absolute path: '{exec_start}'"
        ));
    }
    Ok(format!(
        "[Unit]\nDescription={desc}\nAfter=network.target\n\n\
[Service]\nType=simple\nExecStart={exec_start}\nRestart=on-failure\n\
NoNewPrivileges=true\nPrivateTmp=true\nProtectSystem=strict\n\n\
[Install]\nWantedBy=multi-user.target\n"
    ))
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
        "render-unit" => {
            if args.len() < 3 {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            let desc = args.get(3).map(String::as_str).unwrap_or("SigmaOS Service");
            match render_unit(&args[1], &args[2], desc) {
                Ok(u) => {
                    print!("{u}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("sigmaos-init-systemd: {e}");
                    ExitCode::FAILURE
                }
            }
        }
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
