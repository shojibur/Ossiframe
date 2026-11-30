#!/usr/bin/env bash
# Kiro hook: Rust formatting and targeted tests for the crate that owns the changed file.
# Checks formatting of that one file and runs that crate's tests, for every crate including the apps
# and the generator (other hooks may run some of the same tests; a repeat costs seconds, a skipped
# test costs a missed regression). It never reformats files.
# Without a file path in the event it falls back to the Rust files git reports as changed, and fails
# if there are none: it never reports success for a check that did not run.
# shellcheck source=.kiro/hooks/scripts/lib.sh
. "$(dirname "$0")/lib.sh"
hook_init rust-check

files=()
if [ "$NO_PATH" -eq 1 ]; then
  echo "no path in the event: using the Rust files git reports as changed" >> "$HOOK_LOG"
  while IFS= read -r f; do
    files+=("$f")
  done < <(git status --porcelain --untracked-files=all | sed -n 's/^.. //; s/.* -> //; /\.rs$/p')
  if [ "${#files[@]}" -eq 0 ]; then
    need_path
  fi
else
  case "$CHANGED" in
    target/* | */target/* | */node_modules/*) hook_done ;;
    *.rs) files=("$CHANGED") ;;
    *) hook_done ;;
  esac
fi

packages=()
for f in "${files[@]}"; do
  case "$f" in
    target/* | */target/* | */node_modules/*) continue ;;
  esac
  if [ -f "$f" ]; then
    step "rustfmt --check $f" rustfmt --check --edition 2024 "$f"
  else
    echo "$f was deleted or moved: formatting skipped, tests still run" >> "$HOOK_LOG"
  fi
  pkg="$(crate_of "$f")"
  if [ -z "$pkg" ]; then
    echo "NOTE: no owning crate for $f, so no tests ran for it" >> "$HOOK_LOG"
    echo "rust-check: no owning crate for $f; tests were not run for it" >&2
    continue
  fi
  case " ${packages[*]:-} " in *" $pkg "*) ;; *) packages+=("$pkg") ;; esac
done
for pkg in "${packages[@]:-}"; do
  [ -n "$pkg" ] || continue
  step "cargo test -p $pkg" cargo test -q -p "$pkg" --all-features
done
hook_done
