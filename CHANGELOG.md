# Changelog

## Unreleased

### Added

- systemd-style unit parser, hardened unit normalizer emitting normalized
  unit files plus `.wants` membership links, atomic enable-state management
  with `enable`/`disable`/`is-enabled` CLI, `--json` and `--dry-run`
  modes, and `-V/--version` handling before subcommand dispatch (2027-01-02)
- AAA test suite: 9 library tests and 7 CLI contract tests covering happy
  paths plus malformed-unit, bad `Restart=`, traversal-shaped unit and
  target names, missing `ExecStart`, dry-run, and enable-state failure paths
- overlay packaging parity: deterministic `SOURCE_DATE_EPOCH`, clamped staged
  mtimes, lintian-oriented manpage and permission normalization, and a
  `.buildinfo` record per build
- DEP-8 autopkgtest metadata (`debian/tests/control` + offline
  `debian/tests/smoke`) plus CI gates running it and the byte-identical
  double-build reproducibility check

### Fixed
- Let the weekly timer start the snapshot oneshot each time by removing the service's boot enablement and `RemainAfterExit` state.
- Declare the timer's service target explicitly and rely on timer activation instead of `Requires=`.

## [0.1.0] - 2026-12-02

### Added
- Initial SigmaOS SigmaOS-init-systemd component
