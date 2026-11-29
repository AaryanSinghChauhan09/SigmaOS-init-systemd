# SigmaOS-init-systemd

systemd init system component for SigmaOS.

## Purpose

Provides systemd-based service management for SigmaOS system components. The installer can select this init system during setup.

## Features

- **Service management** — Start/stop SigmaOS services via systemd
- **Runlevel/target integration** — Proper boot sequence integration
- **Snapshot automation** — Scheduled Btrfs snapshot creation
- **Profile management** — System profile application at boot

## Components

- `sigmaos-profile` — Profile management service
- `sigmaos-snapshot` — Btrfs snapshot service

## Usage

Selected during installation via the TUI. Services are managed through the native systemd interface.

## See Also

- [SigmaOS-system-profile](https://github.com/AaryanSinghChauhan09/SigmaOS-system-profile) — Declarative configuration
- [SigmaOS-btrfs-subvols](https://github.com/AaryanSinghChauhan09/SigmaOS-btrfs-subvols) — Snapshot management
- [SigmaOS-installer](https://github.com/AaryanSinghChauhan09/SigmaOS-installer) — Installation wizard
