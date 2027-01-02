# AGENTS.md — SigmaOS-init-systemd

## Build & Test
```sh
cargo fmt --all -- --check
cargo clippy --offline --all-targets --all-features -- -D warnings
cargo build --offline
cargo test --offline
bash -n scripts/build-deb.sh debian/tests/smoke tests/dep8_smoke.sh tests/reproducible-deb.sh
bash tests/dep8_smoke.sh
bash tests/reproducible-deb.sh
```

## Rules
- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets; destructive or state-mutating paths default to `--dry-run`.
- GPL-3.0-or-later. SigmaOS identity only (no upstream distro names in code, help text, or docs).
- Single `main` branch; feature branches only for isolated test work, merged after tests pass.
- Docs in `wiki/`; keep `docs/` minimal.
- `COMPONENT.toml` and `tools-sigmaos.sh` must stay up to date.
- Help/version flags are handled before subcommand dispatch and exit 0 on stdout; usage errors exit 2.

## Skills
Read `.agents/skills/sigmaos-init-systemd-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
Also load:
- `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md`
- `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md`
- `~/.agents/skills/sigmaos-kernel-and-system-maintenance/SKILL.md`
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
