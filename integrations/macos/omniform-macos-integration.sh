#!/usr/bin/env sh
# P04 fallback: do not touch Launch Services until the signed app bundle and
# Quick Action contract are finalized. Use the portable CLI/desktop fallback.
set -eu

if [ "${1:-}" != "--check" ]; then
  printf '%s\n' 'OMNIFORM macOS integration is not installed; use the portable CLI/desktop fallback.' >&2
  exit 0
fi

printf 'platform=macos\n'
printf 'native_adapter=unavailable\n'
printf 'launch_services_changes=none\n'
