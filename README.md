# SigmaOS-init-systemd

systemd init system component for SigmaOS.

## Purpose

Provides systemd-based service management for SigmaOS system components. The installer can select this init system during setup.

## Features

- **Service management** — Start/stop SigmaOS services via systemd
- **Runlevel/target integration** — Proper boot sequence integration
- **Snapshot automation** — Weekly Btrfs snapshots via the enabled timer; the service runs once per timer activation
- **Profile management** — Prototype unit only; not installed until its loader executable is packaged

## Components

- `sigmaos-profile.service` — unintegrated prototype; references `sigmaos-profile-load`
- `sigmaos-snapshot.service` and `sigmaos-snapshot.timer` — weekly Btrfs snapshots

The installed image enables `sigmaos-snapshot.timer`; the oneshot service is
left inactive between runs so each weekly timer event can start it again.

## Usage

The Arch installer uses systemd for installed systems. The snapshot service
and timer are copied from the live image, and the weekly timer is enabled for
Btrfs installs. The profile unit remains unintegrated until its referenced
`sigmaos-profile-load` executable is packaged.

## What's next

- Declared next milestone: Verify weekly snapshot activation in QEMU and package the profile loader before enabling its unit
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-system-profile](https://github.com/AaryanSinghChauhan09/SigmaOS-system-profile) — Declarative configuration
- [SigmaOS-btrfs-subvols](https://github.com/AaryanSinghChauhan09/SigmaOS-btrfs-subvols) — Snapshot management
- [SigmaOS-live-installer](https://github.com/AaryanSinghChauhan09/SigmaOS-live-installer) — Installation wizard
