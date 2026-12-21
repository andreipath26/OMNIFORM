#!/usr/bin/env sh
# P04 fallback: do not modify desktop files until the target desktop contract
# is finalized. Callers should fall back to the portable CLI/desktop launcher.
set -eu

if [ "${1:-}" != "--check" ]; then
  printf '%s\n' 'OMNIFORM Linux integration is not installed; use the portable CLI/desktop fallback.' >&2
  exit 0
fi

printf 'platform=linux\n'
printf 'session=%s\n' "${XDG_CURRENT_DESKTOP:-unknown}"
printf 'wayland=%s\n' "${WAYLAND_DISPLAY:+yes}${WAYLAND_DISPLAY:-no}"
printf 'native_adapter=unavailable\n'
