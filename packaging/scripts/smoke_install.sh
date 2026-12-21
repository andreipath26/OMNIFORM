#!/usr/bin/env bash
set -euo pipefail

[[ $# -ge 2 ]] || { echo "usage: $0 FORMAT PACKAGE [--upgrade-from PACKAGE]" >&2; exit 64; }
format=$1; package=$2; shift 2
upgrade_from=""
if [[ ${1:-} == --upgrade-from ]]; then upgrade_from=${2:?missing upgrade package}; shift 2; fi
[[ $# -eq 0 ]] || { echo "unknown option: $1" >&2; exit 64; }

case "$format" in
  deb)
    if [[ -n "$upgrade_from" ]]; then sudo dpkg --install "$upgrade_from"; fi
    sudo dpkg --install "$package"
    command -v omniform >/dev/null
    omniform --version >/dev/null
    sudo dpkg --remove omniform
    ! command -v omniform >/dev/null || { echo 'CLI remained after DEB removal' >&2; exit 65; }
    ;;
  rpm)
    if [[ -n "$upgrade_from" ]]; then sudo rpm --upgrade --replacepkgs "$upgrade_from"; fi
    sudo rpm --upgrade --replacepkgs "$package"
    rpm -ql omniform | grep -Fx /usr/bin/omniform >/dev/null
    sudo rpm --erase omniform
    ! rpm -q omniform >/dev/null 2>&1 || { echo 'RPM remained after removal' >&2; exit 65; }
    ;;
  *) echo "install smoke is implemented for deb and rpm; $format uses payload/launcher checks" >&2; exit 69 ;;
esac
