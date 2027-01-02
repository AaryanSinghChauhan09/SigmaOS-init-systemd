# SigmaOS-init-systemd — Component Guide

systemd adapter for the SigmaOS init-freedom family: explicit options or
unit files in, hardened unit files and `.wants` memberships out.

## Architecture

- `src/lib.rs` — pure mechanism: unit parsing, hardened rendering,
  normalization, atomic unit/link writes, and `.wants` enable-state
  queries. Typed errors (`InitSystemdError`), zero third-party
  dependencies.
- `src/main.rs` — policy/CLI layer: `convert`, `enable`, `disable`,
  `is-enabled`, plus the standalone `render-unit`, `validate`, and
  `default-target` commands.

## Normalization rules

| Unit field | Normalized emission |
|------------|---------------------|
| `Description=` | `Description=` with a fallback title |
| `After=` | deduplicated, sorted ordering line defaulting to `network.target` |
| `ExecStart=` | quoted argv joined onto one deterministic line |
| `User=` / `WorkingDirectory=` | preserved verbatim |
| `Restart=` | preserved, defaulting to `on-failure` |
| `Environment=` | deduplicated, sorted, emitted as one quoted line |
| hardening | `NoNewPrivileges=true`, `PrivateTmp=true`, `ProtectSystem=strict` |
| `WantedBy=` | one line per target plus `<target>.wants/<unit>` membership links |

## Enable-state semantics

`enable`/`disable`/`is-enabled` operate on `.wants` membership symlinks
(`<state>/<target>.wants/<unit>` → `/etc/systemd/system/<unit>`), written
atomically through a temporary symlink plus rename, and skipped under
`--dry-run`. `is-enabled` exits nonzero when the unit is not enabled, so
maintainer scripts can gate on it directly.

## Packaging

`scripts/build-deb.sh` produces `sigmaos-init-systemd` `.deb` payloads with
pinned `SOURCE_DATE_EPOCH`, normalized permissions and mtimes, generated
manpages, and a `.buildinfo` record. `debian/tests/{control,smoke}` carry
the DEP-8 contract exercised locally by `tests/dep8_smoke.sh`.

## Verification

See the fleet verification gate in `AGENTS.md`; the reproducibility proof
lives in `tests/reproducible-deb.sh`.
