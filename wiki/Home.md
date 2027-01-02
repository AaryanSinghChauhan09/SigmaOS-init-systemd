# SigmaOS-init-systemd

systemd unit renderer, unit normalizer, and enable-state manager for SigmaOS.

**Status:** Implemented · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `init-systemd`, `unit-normalization`, `systemd-enable-state-ledger`
- **Depends on:** none declared
- **Test evidence:** 9 library AAA tests + 7 CLI contract tests; clippy/fmt clean; DEP-8 smoke and reproducible `.deb` double-build tests pass
- **Next milestone:** init-freedom CI matrix coverage alongside OpenRC/runit/s6 adapters

## Overview

SigmaOS ships more than one supervision model. This component owns the
systemd side: it renders hardened service units from explicit options,
normalizes systemd-style unit files into hardened canonical form, and keeps
`.wants` enable-state bookkeeping that maintainer scripts can call during
install, upgrade, and purge.

## Features

- **Unit rendering** — hardened `[Unit]`/`[Service]`/`[Install]` output with
  credential, restart, environment, ordering, and install-target options.
- **Unit normalization** — parse a unit file and re-emit it with stable
  ordering, quoted `ExecStart=` argv, hardening defaults, and `.wants`
  membership links derived from `WantedBy=`.
- **Enable-state ledger** — atomic `.wants` membership symlinks with
  `enable`/`disable`/`is-enabled`, traversal-safe identities, and
  idempotent no-op reporting.
- **Scripting parity** — `--json`, `--dry-run`, help/version handled
  before subcommand dispatch; usage errors exit 2.

## Usage

```sh
sigmaos-init-systemd render-unit sigma-demo /usr/bin/sigma-demo 'Demo service'
sigmaos-init-systemd convert --unit sigma-agent.service --out /etc/systemd/system
sigmaos-init-systemd enable --unit sigma-agent.service --target multi-user.target
sigmaos-init-systemd is-enabled --unit sigma-agent.service --target multi-user.target
```

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --offline --all-targets --all-features -- -D warnings
cargo build --offline
cargo test --offline
bash tests/dep8_smoke.sh
bash tests/reproducible-deb.sh
```

## See Also

- [SigmaOS-init-openrc](https://github.com/AaryanSinghChauhan09/SigmaOS-init-openrc) — OpenRC adapter
- [SigmaOS-init-runit](https://github.com/AaryanSinghChauhan09/SigmaOS-init-runit) — runit adapter
- [SigmaOS-init-s6](https://github.com/AaryanSinghChauhan09/SigmaOS-init-s6) — s6 adapter
- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-init-systemd)
- [Component guide](init-systemd_Wiki.md)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
