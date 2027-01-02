// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
#![deny(clippy::all)]
//! CLI entrypoint for `sigmaos-init-systemd`.

use sigmaos_init_systemd_lib::{
    enabled_to_json, parse_unit, read_enabled, render_unit, set_enabled, unit_to_systemd,
    validate_unit, write_systemd_files, UnitOptions,
};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "sigmaos-init-systemd — systemd unit rendering and enable-state management\n\
usage:\n\
  sigmaos-init-systemd convert --unit FILE --out DIR [--json] [--dry-run]\n\
  sigmaos-init-systemd enable --unit NAME --target TARGET [--state DIR] [--json] [--dry-run]\n\
  sigmaos-init-systemd disable --unit NAME --target TARGET [--state DIR] [--json] [--dry-run]\n\
  sigmaos-init-systemd is-enabled --unit NAME --target TARGET [--state DIR] [--json]\n\
  sigmaos-init-systemd render-unit <name> <exec-start> [description] [flags]\n\
  sigmaos-init-systemd validate <file>\n\
  sigmaos-init-systemd default-target\n\
render-unit flags:\n\
  --type simple|oneshot|notify|forking|idle|dbus\n\
  --user NAME  --group NAME  --restart POLICY\n\
  --env KEY=VALUE (repeatable)  --after UNIT (repeatable)\n\
  --wanted-by TARGET\n\
  sigmaos-init-systemd --help | --version";

fn usage_error(message: &str) -> ExitCode {
    eprintln!("sigmaos-init-systemd: {message}\n{USAGE}");
    ExitCode::from(2)
}

fn fail(message: String) -> ExitCode {
    eprintln!("sigmaos-init-systemd: {message}");
    ExitCode::FAILURE
}

fn value_of(name: &str, args: &[String], index: &mut usize) -> Result<String, ExitCode> {
    if let Some(value) = args[*index].strip_prefix(&format!("--{name}=")) {
        return Ok(value.to_string());
    }
    *index += 1;
    match args.get(*index) {
        Some(v) if !v.starts_with("--") => Ok(v.clone()),
        _ => Err(usage_error(&format!("--{name} requires a value"))),
    }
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
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("sigmaos-init-systemd {VERSION}");
        return ExitCode::SUCCESS;
    }
    let Some(command) = args.first().cloned() else {
        return usage_error("no command given");
    };
    let flags = &args[1..];

    let mut unit: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut state = PathBuf::from("/etc/systemd/system");
    let mut json = false;
    let mut dry_run = false;

    let mut i = 0;
    while i < flags.len() {
        let flag = flags[i].clone();
        match flag.as_str() {
            "--unit" => match value_of("--unit", flags, &mut i) {
                Ok(v) => unit = Some(v),
                Err(code) => return code,
            },
            "--out" => match value_of("--out", flags, &mut i) {
                Ok(v) => out = Some(PathBuf::from(v)),
                Err(code) => return code,
            },
            "--target" => match value_of("--target", flags, &mut i) {
                Ok(v) => target = Some(v),
                Err(code) => return code,
            },
            "--state" => match value_of("--state", flags, &mut i) {
                Ok(v) => state = PathBuf::from(v),
                Err(code) => return code,
            },
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            other => {
                if command != "render-unit" && command != "validate" {
                    return usage_error(&format!("unknown flag '{other}'"));
                }
            }
        }
        i += 1;
    }

    match command.as_str() {
        "convert" => {
            let Some(unit_path) = unit else {
                return usage_error("convert requires --unit FILE");
            };
            let Some(out_dir) = out else {
                return usage_error("convert requires --out DIR");
            };
            let text = match fs::read_to_string(&unit_path) {
                Ok(t) => t,
                Err(e) => return fail(format!("cannot read unit {unit_path}: {e}")),
            };
            let name = unit_path
                .rsplit('/')
                .next()
                .unwrap_or(unit_path.as_str())
                .to_string();
            let parsed = match parse_unit(&name, &text) {
                Ok(p) => p,
                Err(e) => return fail(e.to_string()),
            };
            let files = match unit_to_systemd(&parsed) {
                Ok(f) => f,
                Err(e) => return fail(e.to_string()),
            };
            if dry_run {
                if json {
                    println!("{}", files.to_json());
                } else {
                    println!(
                        "dry-run: {} files planned under {}",
                        files.files.len(),
                        out_dir.display()
                    );
                }
                return ExitCode::SUCCESS;
            }
            if let Err(e) = write_systemd_files(&out_dir, &files, false) {
                return fail(e.to_string());
            }
            if json {
                println!("{}", files.to_json());
            } else {
                println!("converted {} -> {} files", parsed.name, files.files.len());
            }
            ExitCode::SUCCESS
        }
        "enable" | "disable" => {
            let Some(unit_name) = unit else {
                return usage_error(&format!("{command} requires --unit NAME"));
            };
            let Some(target_name) = target else {
                return usage_error(&format!("{command} requires --target TARGET"));
            };
            let enabled = command == "enable";
            match set_enabled(&state, &unit_name, &target_name, enabled, dry_run) {
                Ok(changed) => {
                    if json {
                        println!(
                            "{}",
                            enabled_to_json(&read_enabled(&state).unwrap_or_default())
                        );
                    } else {
                        println!(
                            "{command} {}: {}",
                            unit_name,
                            if changed { "changed" } else { "unchanged" }
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e.to_string()),
            }
        }
        "is-enabled" => {
            let Some(unit_name) = unit else {
                return usage_error("is-enabled requires --unit NAME");
            };
            let Some(target_name) = target else {
                return usage_error("is-enabled requires --target TARGET");
            };
            let entries = match read_enabled(&state) {
                Ok(e) => e,
                Err(e) => return fail(e.to_string()),
            };
            let wants_target = target_name
                .strip_suffix(".target")
                .or_else(|| target_name.strip_suffix(".service"))
                .unwrap_or(&target_name)
                .to_string();
            let present = entries
                .iter()
                .any(|(unit, target)| unit == &unit_name && target == &wants_target);
            if json {
                println!("{{\"unit\":\"{unit_name}\",\"target\":\"{target_name}\",\"enabled\":{present}}}");
            } else {
                println!("{present}");
            }
            if present {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "render-unit" => match parse_render_args(&args) {
            Ok((name, exec, desc, opts)) => match render_unit(&name, &exec, &desc, &opts) {
                Ok(u) => {
                    print!("{u}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e.to_string()),
            },
            Err(e) => {
                eprintln!("sigmaos-init-systemd: {e}");
                ExitCode::from(2)
            }
        },
        "validate" => {
            let Some(file) = flags.first().cloned() else {
                return usage_error("validate requires a file");
            };
            let text = match fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return fail(format!("cannot read {file}: {e}")),
            };
            match validate_unit(&text) {
                Ok(()) => {
                    println!("valid: {file}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e.to_string()),
            }
        }
        "default-target" => {
            println!("multi-user.target");
            ExitCode::SUCCESS
        }
        other => usage_error(&format!("unknown command '{other}'")),
    }
}
