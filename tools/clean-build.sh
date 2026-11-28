#!/usr/bin/env bash
# Frees disk space used by Rust build output. Cargo never deletes old build
# artifacts, so the target directory only grows; rebuilding recreates it.
#
# Usage:
#   tools/clean-build.sh         keep the built .app bundles, delete the rest
#   tools/clean-build.sh --all   delete the whole target directory
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
target="${CARGO_TARGET_DIR:-$root/target}"

if [ ! -d "$target" ]; then
  echo "nothing to clean: $target does not exist"
  exit 0
fi

before="$(du -sh "$target" | awk '{print $1}')"

if [ "${1:-}" = "--all" ]; then
  rm -rf -- "$target"
  echo "deleted $target ($before)"
  exit 0
fi

# Keep target/release/bundle/macos (the .app bundles); delete everything else.
shopt -s dotglob nullglob
for entry in "$target"/*; do
  [ "$(basename "$entry")" = release ] || rm -rf -- "$entry"
done
for entry in "$target"/release/*; do
  [ "$(basename "$entry")" = bundle ] || rm -rf -- "$entry"
done
for entry in "$target"/release/bundle/*; do
  [ "$(basename "$entry")" = macos ] || rm -rf -- "$entry"
done

after="$(du -sh "$target" | awk '{print $1}')"
echo "cleaned $target: $before -> $after (kept the .app bundles)"
