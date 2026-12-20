# SigmaOS-init-systemd Component Wiki

Systemd init system component for SigmaOS. Provides systemd unit files for SigmaOS services and sets the default target to multi‑user. The installer can select this init system via the TUI.

## Overview

SigmaOS-init-systemd is a SigmaOS component. **Kind:** init · **Category:** sigmaos

**Provides:** `init`

**Depends on:** (none)

**License:** GPL-3.0-or-later · **Maturity:** Alpha

**Test evidence:** Unit files and installer wiring updated; weekly activation has not yet been validated in an installed-system boot

## Engineering principles

SigmaOS components follow fleet-wide rules: single responsibility,
fail-fast errors, secure defaults, SOLID/GRASP, DRY/KISS/YAGNI,
AAA + FIRST testing, SigmaOS identity only, GPL-3.0-or-later, and
`#![forbid(unsafe_code)]` outside kernel/driver modules.

## Development & verification

Run the build/test/lint gates before committing:

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

See `AGENTS.md` and `COMPONENT.toml` for the full contract and agent rules.

## Roadmap

**Next milestone:** Verify weekly snapshot activation in QEMU and package the profile loader before enabling its unit

## See Also

- [Home](Home.md)
- [SigmaOS connector](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry and hub

---

*This page summarizes registry metadata; implementation details are established from the component repository's source, CI, and release evidence.*
