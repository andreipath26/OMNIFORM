#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: $0 ARTIFACT_DIRECTORY" >&2
  exit 64
fi

artifact_dir=$1
if [[ ! -d "$artifact_dir" ]]; then
  echo "checksum generation skipped: artifact directory does not exist: $artifact_dir" >&2
  exit 0
fi

mapfile -d '' artifacts < <(find "$artifact_dir" -type f ! -name 'SHA256SUMS' ! -name '*.sig' -print0 | sort -z)
if (( ${#artifacts[@]} == 0 )); then
  echo "checksum generation skipped: no built artifacts found in $artifact_dir" >&2
  exit 0
fi

output="$artifact_dir/SHA256SUMS"
: > "$output"
for artifact in "${artifacts[@]}"; do
  relative=${artifact#"$artifact_dir"/}
  (cd "$artifact_dir" && sha256sum -- "$relative") >> "$output"
done
echo "wrote $output"
