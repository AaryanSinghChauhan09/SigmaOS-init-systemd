# SigmaOS-init-systemd

Systemd init system component for SigmaOS. Provides systemd unit files for SigmaOS services and sets the default target to multi‑user. The installer can select this init system via the TUI.

## Overview

`SigmaOS-init-systemd` — Systemd init system component for SigmaOS. Provides systemd unit files for SigmaOS services and sets the default target to multi‑user. The installer can select this init system via the TUI. It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
