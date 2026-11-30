#!/usr/bin/env bash
# Kiro hook: Doctor security boundary and IPC capability validation.
# Runs when the agent changes an app's capabilities, permissions, command registration or
# manifests, or the read-only dispatch path. Reuses the CI checks:
#   - tools/check-doctor-boundary.sh (dependency and feature guard)
#   - the Doctor and Deploy drift tests (handler, build.rs and capability lists match)
# shellcheck source=.kiro/hooks/scripts/lib.sh
. "$(dirname "$0")/lib.sh"
hook_init doctor-boundary

# Every capability and permission file must be valid JSON.
# shellcheck disable=SC2329 # called through step
valid_json() { python3 -m json.tool "$1" > /dev/null; }
for f in apps/*/src-tauri/capabilities/*.json; do
  step "valid JSON: $f" valid_json "$f"
done
step "Doctor dependency boundary" tools/check-doctor-boundary.sh
step "Doctor drift tests" cargo test -q -p ossiframe-doctor
step "Deploy drift tests" cargo test -q -p ossiframe-deploy
hook_done
