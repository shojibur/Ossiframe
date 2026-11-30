#!/usr/bin/env bash
# Kiro hook: module composition and generator validation.
# Runs when a module manifest or UI entry, an app's page list, the starter template or the
# generator changes. Checks the catalog the generator reports (ids, dependencies, opt-in flags),
# runs the generator tests, and type-checks an app whose page list changed. Generates nothing.
# shellcheck source=.kiro/hooks/scripts/lib.sh
. "$(dirname "$0")/lib.sh"
hook_init module-composition

catalog() {
  cargo run -q -p ossiframe-cli -- list --json > target/kiro-hooks/catalog.json || return 1
  python3 - target/kiro-hooks/catalog.json <<'PY'
import json, sys
data = json.load(open(sys.argv[1]))
mods = data["modules"] if isinstance(data, dict) else data
ids = {m["id"] for m in mods}
problems = []
for m in mods:
    for d in m.get("dependencies", m.get("needs", [])) or []:
        if d not in ids:
            problems.append(f"{m['id']} depends on unknown module {d}")
deps = {m["id"]: set(m.get("dependencies", m.get("needs", [])) or []) for m in mods}
def cyclic(n, seen):
    if n in seen:
        return True
    return any(cyclic(d, seen | {n}) for d in deps.get(n, ()))
problems += [f"dependency cycle through {n}" for n in ids if cyclic(n, set())]
flags = [m["optInFlag"] for m in mods if m.get("optInFlag")]
if len(flags) != len(set(flags)):
    problems.append(f"duplicate opt-in flags: {flags}")
print(f"catalog: {len(ids)} modules, {len(flags)} opt-in flags")
if problems:
    print("\n".join(problems))
    sys.exit(1)
PY
}

catalog >> "$HOOK_LOG" 2>&1
step_result "module catalog (ossiframe-cli list --json)" $?
step "generator tests" cargo test -q -p ossiframe-cli
step "application recipes (dry runs)" tools/check-recipes.sh

# The page list of an app changed: type-check that app. Without a path, type-check both.
case "$CHANGED" in
  apps/*/src/modules.ts) apps=("$(echo "$CHANGED" | cut -d/ -f2)") ;;
  "") apps=(doctor deploy) ;;
  *) apps=() ;;
esac
for app in "${apps[@]:-}"; do
  [ -n "$app" ] || continue
  step "typecheck @ossiframe/$app" pnpm --filter "@ossiframe/$app" typecheck
done
hook_done
