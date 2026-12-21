#!/usr/bin/env sh
# Per-user macOS Finder Quick Action integration. Default mode is read-only.
set -eu
MODE=check APP_PATH= DRY_RUN=no JSON=no FORCE=no
SERVICE_DIR=${OMNIFORM_MACOS_SERVICE_DIR:-${HOME:-}/Library/Services/OMNIFORM.workflow}
usage() { printf '%s\n' 'Usage: omniform-macos-integration.sh [--check|--install|--uninstall|--dry-run] [--app-path PATH] [--json] [--force]'; }
report() {
  arch=$(uname -m 2>/dev/null || printf unknown); version=$(sw_vers -productVersion 2>/dev/null || printf unknown)
  present=false; [ -d "$SERVICE_DIR" ] && present=true
  if [ "$JSON" = yes ]; then printf '{"platform":"macos","supported":%s,"architecture":"%s","os_version":"%s","service_path":"%s","service_present":%s,"mutation":"explicit install/uninstall only"}\n' "$SUPPORTED" "$arch" "$version" "$SERVICE_DIR" "$present"
  else printf 'platform=macos\nsupported=%s\narchitecture=%s\nos_version=%s\nservice_path=%s\nservice_present=%s\nmutation=explicit install/uninstall only\n' "$SUPPORTED" "$arch" "$version" "$SERVICE_DIR" "$present"; fi
}
valid_service_path() {
  case "$SERVICE_DIR" in
    */Library/Services/OMNIFORM.workflow) return 0 ;;
    *) return 1 ;;
  esac
}
resolve_app() {
  [ -n "$APP_PATH" ] || { printf '%s\n' 'install requires --app-path.' >&2; exit 64; }
  [ -f "$APP_PATH" ] && [ -x "$APP_PATH" ] && { printf '%s' "$APP_PATH"; return; }
  [ -d "$APP_PATH" ] && [ -x "$APP_PATH/Contents/MacOS/omniform" ] && { printf '%s' "$APP_PATH/Contents/MacOS/omniform"; return; }
  printf 'app path must be an executable or an app containing Contents/MacOS/omniform: %s\n' "$APP_PATH" >&2; exit 66
}
write_file() {
  target=$1
  if [ -e "$target" ] && [ "$FORCE" != yes ] && ! grep -q 'X-OMNIFORM-Managed=true\|X-OMNIFORM-Managed' "$target"; then
    printf 'refusing to overwrite unmanaged file: %s (use --force)\n' "$target" >&2
    exit 1
  fi
  tmp=${target}.tmp.$$; printf '%s\n' "$2" > "$tmp"; chmod 0644 "$tmp"; mv -f "$tmp" "$target"
}
managed_service() {
  [ -f "$SERVICE_DIR/Contents/Resources/omniform-run.sh" ] && grep -q 'X-OMNIFORM-Managed=true' "$SERVICE_DIR/Contents/Resources/omniform-run.sh"
}
shell_quote() { printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\"'\\\"'/g")"; }
install() {
  command_path=$(resolve_app)
  quoted_command=$(shell_quote "$command_path")
  valid_service_path || { printf '%s\n' 'refusing an unsafe service path' >&2; exit 64; }
  if [ "$DRY_RUN" = yes ]; then printf 'mode=dry-run\noperation=install\napp=%s\nwould_write=%s\n' "$command_path" "$SERVICE_DIR"; return; fi
  mkdir -p "$SERVICE_DIR/Contents/Resources"
  write_file "$SERVICE_DIR/Contents/Info.plist" "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\"><dict>
<key>CFBundleIdentifier</key><string>com.omniform.quick-action</string>
<key>CFBundleName</key><string>OMNIFORM Quick Action</string>
<key>CFBundlePackageType</key><string>WWRK</string>
<key>CFBundleVersion</key><string>1</string>
<key>X-OMNIFORM-Managed</key><true/>
</dict></plist>"
  write_file "$SERVICE_DIR/Contents/Resources/omniform-run.sh" "#!/bin/sh
# X-OMNIFORM-Managed=true
exec $quoted_command \"$@\""
  chmod 0755 "$SERVICE_DIR/Contents/Resources/omniform-run.sh"
  write_file "$SERVICE_DIR/Contents/document.wflow" "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<workflow><key>X-OMNIFORM-Managed</key><true/><action>com.omniform.quick-action</action><script>Resources/omniform-run.sh</script></workflow>"
  /System/Library/CoreServices/pbs -update 2>/dev/null || true
  printf 'installed=true\nservice=%s\n' "$SERVICE_DIR"
}
uninstall() {
  valid_service_path || { printf '%s\n' 'refusing an unsafe service path' >&2; exit 64; }
  if [ "$DRY_RUN" = yes ]; then printf 'mode=dry-run\noperation=uninstall\nwould_remove=%s\n' "$SERVICE_DIR"; return; fi
  if [ -e "$SERVICE_DIR" ] && [ "$FORCE" != yes ] && ! managed_service; then
    printf 'refusing to remove an unmanaged Quick Action: %s (use --force)\n' "$SERVICE_DIR" >&2
    exit 1
  fi
  [ ! -e "$SERVICE_DIR" ] || rm -rf -- "$SERVICE_DIR"
  /System/Library/CoreServices/pbs -update 2>/dev/null || true
  printf 'uninstalled=true\nservice=%s\n' "$SERVICE_DIR"
}
case "$(uname -s 2>/dev/null || true)" in Darwin) SUPPORTED=true;; *) SUPPORTED=false;; esac
while [ "$#" -gt 0 ]; do
  case "$1" in --check|--mode) [ "$1" = --check ] && { MODE=check; shift; continue; }; [ "$#" -ge 2 ] || { usage >&2; exit 64; }; MODE=$2; shift 2;; --install) MODE=install; shift;; --uninstall) MODE=uninstall; shift;; --dry-run) DRY_RUN=yes; shift;; --app-path) [ "$#" -ge 2 ] || { usage >&2; exit 64; }; APP_PATH=$2; shift 2;; --json) JSON=yes; shift;; --force) FORCE=yes; shift;; --help|-h) usage; exit 0;; *) printf 'unknown option: %s\n' "$1" >&2; usage >&2; exit 64;; esac
done
[ "$MODE" = check ] || [ "$MODE" = install ] || [ "$MODE" = uninstall ] || { printf 'invalid mode: %s\n' "$MODE" >&2; exit 64; }
if [ "$MODE" = check ]; then report; exit 0; fi
[ "$SUPPORTED" = true ] || { [ "$DRY_RUN" = yes ] && { printf 'mode=dry-run\nplatform=macos\nsupported=false\nmutations=false\n'; exit 0; }; printf '%s\n' 'This integration can only install on macOS.' >&2; exit 69; }
[ -n "${HOME:-}" ] || { printf '%s\n' 'HOME is required' >&2; exit 64; }
case "$MODE" in install) install;; uninstall) uninstall;; esac
