# Changelog

## Unreleased

### Fixed
- Let the weekly timer start the snapshot oneshot each time by removing the service's boot enablement and `RemainAfterExit` state.
- Declare the timer's service target explicitly and rely on timer activation instead of `Requires=`.

## [0.1.0] - 2026-12-02

### Added
- Initial SigmaOS SigmaOS-init-systemd component
