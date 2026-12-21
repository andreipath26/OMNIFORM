#!/usr/bin/env bash
set -euo pipefail

required=0
if [[ ${1:-} == "--required" ]]; then required=1; shift; fi
[[ $# -eq 1 ]] || { echo "usage: $0 [--required] ARTIFACT_DIRECTORY" >&2; exit 64; }
dir=$1
[[ -d "$dir" ]] || { echo "missing artifact directory: $dir" >&2; exit 66; }
command -v gpg >/dev/null 2>&1 || { echo "gpg is required for signature verification" >&2; exit 69; }

count=0
shopt -s nullglob
expected=0
for signature in "$dir"/*.sig; do
  artifact=${signature%.sig}
  [[ -f "$artifact" ]] || { echo "signature has no artifact: $signature" >&2; exit 65; }
  gpg --batch --verify "$signature" "$artifact"
  count=$((count + 1))
done
for artifact in "$dir"/*; do
  [[ -f "$artifact" ]] || continue
  case "$artifact" in
    *.sig|*/SHA256SUMS) continue ;;
  esac
  expected=$((expected + 1))
  [[ -f "$artifact.sig" ]] || {
    echo "missing detached signature for $(basename "$artifact")" >&2
    (( required )) && exit 78
  }
done
if (( expected == 0 )); then
  echo "no signable artifacts found in $dir" >&2
  (( required )) && exit 78
fi
if (( required && count != expected )); then
  echo "verified $count of $expected required detached signatures" >&2
  exit 78
fi
echo "verified $count detached signature(s)"
