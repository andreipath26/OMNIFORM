#!/usr/bin/env sh
set -eu

MODE=diagnose
APP_PATH=""
JSON=0
SERVICE_DIR="${HOME}/Library/Services/OMNIFORM.workflow"
TEMPLATE_DIR=$(CDPATH= cd -- "$(dirname -- "$0")/templates" && pwd)
usage() { printf '%s\n' 'Usage: omniform-macos-integration.sh [--mode diagnose|install|uninstall] [--app-path PATH] [--json]' >&2; }
while [ "$#" -gt 0 ]; do
  case "$1" in
    --mode) [ "$#" -ge 2 ] || { usage; exit 64; }; MODE=$2; shift 2 ;;
    --app-path) [ "$#" -ge 2 ] || { usage; exit 64; }; APP_PATH=$2; shift 2 ;;
    --json) JSON=1; shift ;;
    --check|--dry-run) MODE=diagnose; shift ;;
    -h|--help) usage; exit 0 ;;
    *) printf 'unknown option: %s\n' "$1" >&2; usage; exit 64 ;;
  esac
done
[ "$MODE" = diagnose ] || [ "$MODE" = install ] || [ "$MODE" = uninstall ] || { printf 'invalid mode: %s\n' "$MODE" >&2; exit 64; }
[ "$(uname -s 2>/dev/null || true)" = Darwin ] || { printf '%s\n' 'This integration can only run on macOS.' >&2; exit 69; }
ARCH=$(uname -m 2>/dev/null || printf unknown)
VERSION=$(sw_vers -productVersion 2>/dev/null || printf unknown)
PRESENT=false; [ -d "$SERVICE_DIR" ] && PRESENT=true
report() {
  if [ "$JSON" -eq 1 ]; then
    printf '{"platform":"macos","architecture":"%s","os_version":"%s","user_scope":"%s","service_present":%s,"default_mode":"diagnose; no mutations"}\n' "$ARCH" "$VERSION" "$HOME" "$PRESENT"
  else
    printf 'platform=macos\narchitecture=%s\nos_version=%s\nuser_scope=%s\nservice_path=%s\nservice_present=%s\ndefault_mode=diagnose; no mutations\n' "$ARCH" "$VERSION" "$HOME" "$SERVICE_DIR" "$PRESENT"
  fi
}
case "$MODE" in
  diagnose) report ;;
  install)
    [ -n "$APP_PATH" ] || { printf '%s\n' 'install requires --app-path.' >&2; exit 64; }
    [ -e "$APP_PATH" ] || { printf 'app path does not exist: %s\n' "$APP_PATH" >&2; exit 66; }
    mkdir -p "$SERVICE_DIR/Contents"
    sed "s|@@OMNIFORM_APP_PATH@@|$APP_PATH|g" "$TEMPLATE_DIR/Info.plist.in" > "$SERVICE_DIR/Contents/Info.plist"
    sed "s|@@OMNIFORM_APP_PATH@@|$APP_PATH|g" "$TEMPLATE_DIR/document.wflow.in" > "$SERVICE_DIR/Contents/document.wflow"
    chmod 755 "$SERVICE_DIR/Contents/document.wflow"
    /System/Library/CoreServices/pbs -update 2>/dev/null || true
    printf 'installed=%s\nmutations=true\n' "$SERVICE_DIR" ;;
  uninstall)
    [ ! -e "$SERVICE_DIR" ] || rm -rf "$SERVICE_DIR"
    /System/Library/CoreServices/pbs -update 2>/dev/null || true
    printf 'removed=%s\nmutations=true\n' "$SERVICE_DIR" ;;
esac
