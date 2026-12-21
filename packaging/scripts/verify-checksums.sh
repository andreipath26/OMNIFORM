#!/usr/bin/env bash
set -euo pipefail

[[ $# -eq 1 ]] || { echo "usage: $0 ARTIFACT_DIRECTORY" >&2; exit 64; }
dir=$1
[[ -d "$dir" && -f "$dir/SHA256SUMS" ]] || { echo "SHA256SUMS is missing from $dir" >&2; exit 66; }

mapfile -t entries < <(awk 'NF == 2 {print $2}' "$dir/SHA256SUMS")
(( ${#entries[@]} > 0 )) || { echo "SHA256SUMS is empty" >&2; exit 65; }
for name in "${entries[@]}"; do
  [[ "$name" != */* ]] || { echo "checksum entry escapes artifact directory: $name" >&2; exit 65; }
  [[ -f "$dir/$name" ]] || { echo "checksum entry has no file: $name" >&2; exit 65; }
done
(cd "$dir" && sha256sum --check SHA256SUMS)

for file in "$dir"/*; do
  [[ -f "$file" ]] || continue
  [[ "$(basename "$file")" == "SHA256SUMS" || "${file##*.}" == "sig" ]] && continue
  relative=${file#"$dir"/}
  expected_line=$(cd "$dir" && sha256sum -- "$relative")
  grep -Fqx "$expected_line" "$dir/SHA256SUMS" || {
    echo "artifact is absent from SHA256SUMS: $(basename "$file")" >&2
    exit 65
  }
done
