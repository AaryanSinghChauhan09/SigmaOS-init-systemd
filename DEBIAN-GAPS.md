# SigmaOS-init-systemd — Gaps to Become a Complete Debian Linux Distribution Component

> **Component:** `SigmaOS-init-systemd` · **Language:** `rust` · **Declared Status:** `Implemented`
> **Description:** systemd unit renderer, unit normalizer, and enable-state manager for SigmaOS

## Current Debian-Track Readiness Snapshot

- **`.deb` Builder (`scripts/build-deb.sh` / `debian/control`):** Present
- **Registered in `SigmaOS-pkgs-deb` (`trixie-sigmaos`):** Yes
- **`debian/` Packaging Metadata:** Present
- **Tests (`tests/` or inline):** Present
- **CI Workflows (`.github/workflows/`):** Present
- **Wiki Staging (`wiki/Home.md`):** Present
- **Rust Memory Safety:** Enforced (`#![forbid(unsafe_code)]`)
- **Contract Provides:** `init-systemd`, `unit-normalization`, `systemd-enable-state-ledger`
- **Next Declared Milestone:** Wire systemd enable-state ledgers into the SigmaOS init-freedom CI matrix alongside OpenRC/runit/s6 adapters

## Gaps to Fill for Full Debian Distribution Parity

- [x] **Clean-room `piuparts` & `autopkgtest` (DEP-8):** `debian/tests/control` + offline `debian/tests/smoke` exercise the installed payload (help/version, convert, dry-run, enable-state lifecycle, render/validate/default-target) and `tests/dep8_smoke.sh` runs the same smoke against the locally built release binary on every push.
- [x] **Reproducible build & multiarch parity:** `scripts/build-deb.sh` pins `SOURCE_DATE_EPOCH`, clamps staged mtimes, emits a `.buildinfo` record validated at publish time, and `tests/reproducible-deb.sh` proves byte-identical double builds; cross-arch environment plumbing (`SIGMAOS_DEB_ARCH`) covers `amd64`, `arm64`, `armhf`, and `riscv64`.

## References

- [SigmaOS Debian Edition & Packaging Guide](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Debian-Edition-And-Packaging-Guide)
- [SigmaOS Debian & Derivatives Gap Analysis](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Debian-And-Derivatives-Gap-Analysis)
- [SigmaOS-pkgs-deb Overlay](https://github.com/AaryanSinghChauhan09/SigmaOS-pkgs-deb)
- [SigmaOS-ISO Live & Installer](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO)
