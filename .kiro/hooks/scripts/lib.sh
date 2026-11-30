#!/usr/bin/env bash
# Shared helpers for the Kiro agent hooks in .kiro/hooks/. Sourced, not run.
#
# Kiro passes the hook event as JSON on STDIN; file events carry an absolute `file_path`.
# Each hook writes its full output to target/kiro-hooks/<hook>.log (git-ignored) and, on failure,
# prints a short summary to STDERR and exits 1 so Kiro reports it to the agent.
# Hooks only run local checks: they never connect to servers, deploy, commit, push or publish.
# shellcheck shell=bash

set -uo pipefail

KIRO_HOOK_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$KIRO_HOOK_ROOT" || exit 1
unset CARGO_TARGET_DIR
# Hooks never reach the network: cargo uses only what is already downloaded.
export CARGO_NET_OFFLINE=true
# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

# hook_init <hook-name>: reads the event, sets HOOK_NAME, HOOK_LOG, CHANGED (repo-relative path).
hook_init() {
  HOOK_NAME="$1"
  mkdir -p target/kiro-hooks
  HOOK_LOG="target/kiro-hooks/$HOOK_NAME.log"
  local event
  event="$(cat)"
  # The Kiro docs do not name the field that carries the saved file's path, so accept the likely
  # names and record the keys that actually arrived. The first real trigger then shows the shape in
  # the log, and a hook that finds no path does nothing instead of guessing.
  local parsed
  parsed="$(printf '%s' "$event" | python3 -c '
import json, os, sys
try:
    e = json.load(sys.stdin)
except Exception:
    print("")
    print("<event is not JSON>")
    sys.exit(0)
ti = e.get("tool_input") if isinstance(e.get("tool_input"), dict) else {}
p = ""
for src in (e, ti):
    for k in ("file_path", "filePath", "path", "file"):
        if isinstance(src.get(k), str) and src[k]:
            p = src[k]
            break
    if p:
        break
root = os.getcwd()
print(os.path.relpath(p, root) if p.startswith(root) else p)
print(",".join(sorted(e)) if isinstance(e, dict) else "<event is not an object>")
')"
  CHANGED="$(printf '%s\n' "$parsed" | sed -n 1p)"
  EVENT_KEYS="$(printf '%s\n' "$parsed" | sed -n 2p)"
  NO_PATH=0
  [ -n "$CHANGED" ] || NO_PATH=1
  local keys="$EVENT_KEYS"
  {
    echo "hook: $HOOK_NAME"
    echo "time: $(date '+%Y-%m-%d %H:%M:%S %z')"
    echo "event keys: ${keys:-<empty>}"
    echo "file: ${CHANGED:-<none: the event carried no file path>}"
  } > "$HOOK_LOG"
  HOOK_FAILED=0
}

# step <label> <command...>: runs a check, appends its output to the log, records failure.
step() {
  local label="$1"
  shift
  echo "--- $label: $*" >> "$HOOK_LOG"
  if "$@" >> "$HOOK_LOG" 2>&1; then
    echo "ok: $label" >> "$HOOK_LOG"
  else
    echo "FAILED: $label" >> "$HOOK_LOG"
    echo "$HOOK_NAME: $label failed (details: $HOOK_LOG)" >&2
    HOOK_FAILED=1
  fi
}

# step_result <label> <exit status>: records a check that was run directly (not through step), so the
# linter can see that the function is called. Use: check >> "$HOOK_LOG" 2>&1; step_result "label" $?
step_result() {
  if [ "$2" -eq 0 ]; then
    echo "ok: $1" >> "$HOOK_LOG"
  else
    echo "FAILED: $1" >> "$HOOK_LOG"
    echo "$HOOK_NAME: $1 failed (details: $HOOK_LOG)" >&2
    HOOK_FAILED=1
  fi
}

# need_path: for a hook that cannot decide what to check without the saved file. Fails loudly instead
# of reporting success for a check that did not run.
need_path() {
  if [ "$NO_PATH" -eq 1 ]; then
    echo "result: FAILED (no file path in the event)" >> "$HOOK_LOG"
    echo "$HOOK_NAME: the event carried no file path (keys: ${EVENT_KEYS:-none}), so nothing was validated. See $HOOK_LOG" >&2
    exit 1
  fi
}

# hook_done: prints the result and exits 1 if any step failed.
hook_done() {
  if [ "$HOOK_FAILED" -ne 0 ]; then
    echo "result: FAILED" >> "$HOOK_LOG"
    tail -n 25 "$HOOK_LOG" >&2
    exit 1
  fi
  echo "result: ok" >> "$HOOK_LOG"
  if [ "$NO_PATH" -eq 1 ]; then
    echo "$HOOK_NAME: ok (no file path in the event; see $HOOK_LOG for what was checked)"
  else
    echo "$HOOK_NAME: ok ($CHANGED)"
  fi
  exit 0
}

# crate_of <path>: package name of the nearest Cargo.toml above the path.
crate_of() {
  local dir
  dir="$(dirname "$1")"
  while [ "$dir" != "." ] && [ "$dir" != "/" ]; do
    if [ -f "$dir/Cargo.toml" ] && grep -q '^\[package\]' "$dir/Cargo.toml"; then
      sed -n 's/^name *= *"\(.*\)"/\1/p' "$dir/Cargo.toml" | head -n 1
      return
    fi
    dir="$(dirname "$dir")"
  done
}
