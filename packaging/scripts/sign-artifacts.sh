#!/usr/bin/env bash
set -euo pipefail

required=0
if [[ ${1:-} == "--required" ]]; then
  required=1
  shift
fi
if [[ $# -ne 1 ]]; then
  echo "usage: $0 [--required] ARTIFACT_DIRECTORY" >&2
  exit 64
fi

artifact_dir=$1
key=${OMNIFORM_SIGNING_KEY:-}
if [[ -z "$key" ]]; then
  echo "signing skipped safely: OMNIFORM_SIGNING_KEY is not set" >&2
  if (( required )); then exit 78; fi
  exit 0
fi
if ! command -v gpg >/dev/null 2>&1; then
  echo "signing unavailable: gpg is not installed" >&2
  if (( required )); then exit 69; fi
  exit 0
fi
if [[ ! -d "$artifact_dir" ]]; then
  echo "signing skipped safely: artifact directory does not exist: $artifact_dir" >&2
  if (( required )); then exit 66; fi
  exit 0
fi

shopt -s nullglob
artifacts=("$artifact_dir"/*)
if (( ${#artifacts[@]} == 0 )); then
  echo "signing skipped safely: no artifacts found in $artifact_dir" >&2
  if (( required )); then exit 66; fi
  exit 0
fi
signed=0
for artifact in "${artifacts[@]}"; do
  [[ -f "$artifact" && "$artifact" != *.sig && "$(basename "$artifact")" != "SHA256SUMS" ]] || continue
  gpg --batch --yes --local-user "$key" --detach-sign --output "$artifact.sig" "$artifact"
  signed=$((signed + 1))
done
(( signed > 0 )) || { echo "no signable artifacts found" >&2; exit 66; }
echo "detached signatures generated for $signed artifact(s)"
