#!/usr/bin/env bash
# Kiro hook: Rust formatting and targeted tests for the crate that owns the changed file.
# Checks formatting of that one file and runs that crate's tests. It never reformats files.
# The app crates and the generator are tested by their own hooks (doctor-boundary,
# module-composition), so this hook only checks their formatting.
# shellcheck source=.kiro/hooks/scripts/lib.sh
. "$(dirname "$0")/lib.sh"
hook_init rust-check

case "$CHANGED" in
  target/* | */target/* | */node_modules/*) hook_done ;;
  *.rs) ;;
  *) hook_done ;;
esac
[ -f "$CHANGED" ] || hook_done # deleted or moved

step "rustfmt --check $CHANGED" rustfmt --check --edition 2024 "$CHANGED"

pkg="$(crate_of "$CHANGED")"
case "$pkg" in
  "") echo "no crate found for $CHANGED" >> "$HOOK_LOG" ;;
  ossiframe-doctor | ossiframe-deploy | ossiframe-cli)
    echo "tests for $pkg run in their own hook" >> "$HOOK_LOG" ;;
  *) step "cargo test -p $pkg" cargo test -q -p "$pkg" --all-features ;;
esac
hook_done
