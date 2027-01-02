#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# tests/reproducible-deb.sh — prove the .deb build is deterministic and
# that the emitted .buildinfo record matches the payload checksum.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

command -v dpkg-deb >/dev/null || { echo "SKIP: dpkg-deb not installed"; exit 0; }
command -v sha256sum >/dev/null || { echo "SKIP: sha256sum not installed"; exit 0; }

FIRST="$("${ROOT}/scripts/build-deb.sh" --output "${WORK}/one" | tail -1)"
SECOND="$("${ROOT}/scripts/build-deb.sh" --output "${WORK}/two" | tail -1)"
[[ -f "$FIRST" && -f "$SECOND" ]] || { echo "FAIL: missing built .deb" >&2; exit 1; }

ONE="$(sha256sum "$FIRST" | awk '{print $1}')"
TWO="$(sha256sum "$SECOND" | awk '{print $1}')"
[[ "$ONE" == "$TWO" ]] || { echo "FAIL: builds differ: $ONE vs $TWO" >&2; exit 1; }

BUILDINFO="${SECOND%.deb}.buildinfo"
[[ -f "$BUILDINFO" ]] || { echo "FAIL: missing .buildinfo sidecar: $BUILDINFO" >&2; exit 1; }
grep -q "^ ${TWO} " "$BUILDINFO" \
    || { echo "FAIL: .buildinfo checksum mismatch for $TWO" >&2; exit 1; }

echo "reproducible-deb: identical sha256 ${TWO} with pinned .buildinfo record"
