# SigmaOS-init-systemd — Development Plan

> **Last Updated:** 2027-01-02 · **Domain:** Init System & Service Supervision · **Maturity:** `Implemented`

## 1. Current State & Contract

- **Description:** systemd unit renderer, unit normalizer, and enable-state manager for SigmaOS
- **Language / Scope:** `Rust` (2 source files, 1180 non-empty LOC, 4 test files)
- **Provides:** `init-systemd`, `unit-normalization`, `systemd-enable-state-ledger`
- **Depends On:** None declared
- **Test Evidence:** cargo test --offline: 9 library AAA tests (parse happy/failure, semantic restart rejection, normalized unit emission + .wants links, missing ExecStart, traversal-shaped unit/target rejection, atomic dry-run writes, enable-state idempotence + unsafe identity rejection, render/validate contract) and 7 CLI contract tests (help/version exit 0, usage exit 2, convert + dry-run, enable/is-enabled lifecycle, render-unit/validate/default-target, render-unit flags, missing-unit exit 1); cargo clippy -D warnings and cargo fmt --check clean; tests/dep8_smoke.sh and tests/reproducible-deb.sh pass locally

## 2. Open-Source OS Parity Benchmarks

External distributions are referenced strictly as engineering benchmarks; shipped `SigmaOS-init-systemd` code and docs remain 100% SigmaOS-branded (`GPL-3.0-or-later`).

- **Fleet Domain Benchmarks:** Devuan init-freedom, systemd unit/socket activation, OpenRC dependency graphs, runit/s6 lightweight supervision, FreeBSD rc.d.
- **Debian / Stable Baseline:** Debian `systemd` / `sysvinit` / Devuan `openrc`/`runit` unit separation and `policy-rc.d` discipline
- **Cross-Distro Inspiration:** Linux Mint desktop session service readiness, non-blocking startup, and clear service diagnostics
- **Domain Engineering Rule:** Keep unit mechanism separate from policy; avoid PID-1 lock-in and test cyclic dependency rejection.

## 3. Phased Development Roadmap

### Phase 1 — Active Milestone
- Wire systemd enable-state ledgers into the SigmaOS init-freedom CI matrix alongside OpenRC/runit/s6 adapters

### Phase 2 — Open-Source OS Parity & Hardening
- Ensure unit/service lifecycle transitions are covered by isolated AAA tests.
- Verify dependency ordering and cyclic-graph rejection tests pass.
- Document swappable init integration in `STATUS.md` and `wiki/`.

### Phase 3 — Fleet Integration & Release Readiness
- Keep `COMPONENT.toml` (`provides`/`depends_on`) and `tools-sigmaos.sh` synced with `SigmaOS/COMPONENTS.toml`.
- Maintain AAA + FIRST unit and `tests/` CLI integration tests (including deterministic failure-path tests).
- Sync `STATUS.md`, `CHANGELOG.md`, and `wiki/` to `origin/main` and `<repo>.wiki.git`.

## 4. Verification Gate

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

## 5. See Also

- [Home](Home.md)
- [README](../README.md) · [STATUS](../STATUS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [Future Plan: Linux & BSD Parity](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Future-Plan-Linux-and-BSD-Parity)
- [Competitor Parity & Gap Matrix](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Competitor-Parity-And-Gap-Matrix)
