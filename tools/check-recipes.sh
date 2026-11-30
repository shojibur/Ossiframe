#!/usr/bin/env bash
# Validates the application recipes on the Modules documentation page
# (docs/.vitepress/theme/recipes.json) against the real generator:
#   - every module exists in `ossiframe-cli list --json` and is not an example module
#   - the opt-in flags of the recipe match the catalog and the flags in the displayed command
#   - the displayed command, exactly as shown, passes `ossiframe-cli new ... --dry-run`, the dry run
#     resolves every listed module, and it writes nothing
#   - status words, evidence links and the custom module concepts are well formed
# Runs the CLI only with --dry-run into a temporary directory. No network, no server, no project written.
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 - <<'PY'
import json, os, re, shlex, subprocess, sys, tempfile

problems = []
def bad(msg): problems.append(msg)

def cli(*args):
    return subprocess.run(["cargo", "run", "-q", "-p", "ossiframe-cli", "--", *args],
                          capture_output=True, text=True)

data = json.load(open("docs/.vitepress/theme/recipes.json"))
catalog = json.loads(cli("list", "--json").stdout)
mods = {m["id"]: m for m in catalog["modules"]}
help_text = cli("new", "--help").stdout
known_flags = set(re.findall(r"--enable-[a-z-]+", help_text))
STATUS = {"Verified live", "Partly verified", "Implemented", "Not verified"}
REQUIRED = {"id", "title", "summary", "modules", "flags", "status", "statusNote", "command"}

ids = [r.get("id") for r in data["recipes"]]
if len(ids) != len(set(ids)): bad("duplicate recipe ids")
root = os.getcwd()
runs = 0
with tempfile.TemporaryDirectory() as tmp:
    for r in data["recipes"]:
        rid = r.get("id", "<no id>")
        missing = REQUIRED - set(r)
        if missing:
            bad(f"{rid}: missing fields {sorted(missing)}"); continue
        if r["status"] not in STATUS: bad(f"{rid}: status {r['status']!r} is not one of {sorted(STATUS)}")
        for m in r["modules"]:
            if m not in mods: bad(f"{rid}: module {m} is not in the catalog")
            elif mods[m]["example"]: bad(f"{rid}: module {m} is an example module")
        # The catalog may describe a flag in words ("--enable-app-deploy (with --enable-provisioning)").
        needed = {f for m in r["modules"] if m in mods and mods[m]["optInFlag"]
                  for f in re.findall(r"--enable-[a-z-]+", mods[m]["optInFlag"])}
        if needed != set(r["flags"]):
            bad(f"{rid}: flags {sorted(r['flags'])} do not match the catalog opt-in flags {sorted(needed)}")
        for f in list(r["flags"]) + list(r.get("optionalFlags", [])):
            if f not in known_flags: bad(f"{rid}: {f} is not a flag of `new`")

        try:
            tokens = shlex.split(r["command"])
        except ValueError as e:
            bad(f"{rid}: command does not parse ({e})"); continue
        if tokens[:6] != ["cargo", "run", "-p", "ossiframe-cli", "--", "new"]:
            bad(f"{rid}: command must start with `cargo run -p ossiframe-cli -- new`"); continue
        args = tokens[5:]
        in_cmd = {t for t in args if t.startswith("--enable-")}
        if in_cmd != set(r["flags"]):
            bad(f"{rid}: the command has {sorted(in_cmd)}, the recipe lists {sorted(r['flags'])}")
        if "--modules" in args:
            listed = args[args.index("--modules") + 1].split(",")
            if listed != r["modules"]: bad(f"{rid}: --modules {listed} differs from modules {r['modules']}")
        else:
            bad(f"{rid}: the command has no --modules")
        if "--ossiframe-local" not in args or args[args.index("--ossiframe-local") + 1] != "$PWD":
            bad(f"{rid}: the command must use --ossiframe-local \"$PWD\"")
        if "--dry-run" in args: bad(f"{rid}: the displayed command must not contain --dry-run")

        # Run the exact command, with the home directory replaced by a temporary one and $PWD by this checkout.
        target = os.path.join(tmp, rid)
        run_args = []
        for t in args:
            if t == "$PWD": t = root
            elif t.startswith("~/"): t = target
            run_args.append(t)
        res = cli(*run_args, "--dry-run")
        runs += 1
        out = res.stdout + res.stderr
        if res.returncode != 0:
            bad(f"{rid}: dry run failed: {out.strip()[:200]}")
        else:
            block = out.split("Modules (dependencies included):", 1)[-1]
            resolved = set(re.findall(r"^\s+([a-z][a-z0-9-]*)\s*$", block, re.M))
            for m in r["modules"]:
                if m not in resolved: bad(f"{rid}: the dry run does not include {m} (resolved: {sorted(resolved)})")
        if os.path.exists(target): bad(f"{rid}: the dry run wrote {target}")

ids_set = set(ids)
modules_with_ui = set(mods)
for kind in ("concepts", "ideas"):
    items = data[kind]
    cids = [c.get("id") for c in items]
    if len(cids) != len(set(cids)): bad(f"duplicate {kind} ids")
    for c in items:
        cid = c.get("id", "<no id>")
        for k in ("id", "title", "idea", "startsFrom", "custom"):
            if k not in c: bad(f"{kind} {cid}: missing {k}")
        if "command" in c or "status" in c: bad(f"{kind} {cid}: must not carry a command or a status")
        for s in c.get("startsFrom", []):
            if s not in ids_set: bad(f"{kind} {cid}: starts from unknown recipe {s}")
        for k in ("idea", "custom"):
            if re.search(r"\b(verified|works today|supported)\b", c.get(k, ""), re.I) and "not " not in c.get(k, "").lower() and "only" not in c.get(k, "").lower():
                bad(f"{kind} {cid}: the {k} text may claim support or verification")
expected_i = ["Package Update Checker", "Scheduled Jobs Viewer", "Disk Usage Explorer",
              "Reboot Required Checker", "Clock Checker", "Recent Logins Viewer"]
if [c["title"] for c in data["ideas"]] != expected_i: bad("idea titles differ from the specified list")
expected = ["Docker Manager", "Kubernetes Desktop", "WordPress Manager", "Backup Manager",
            "Database Manager", "GPU Server Manager", "Node.js/Python Hosting Manager"]
if [c["title"] for c in data["concepts"]] != expected: bad("concept titles differ from the specified list")
expected_r = ["Server Monitor", "SSH Workspace", "Security Auditor", "Remote File Manager",
              "Database Gateway", "AI Server Assistant", "PHP Hosting Manager", "Server Log Explorer"]
if [r["title"] for r in data["recipes"]] != expected_r: bad("recipe titles differ from the specified list")

if problems:
    print("\n".join(problems))
    sys.exit(1)
print(f"Recipes: ok ({len(data['recipes'])} recipes validated with {runs} dry runs, {len(data['concepts'])} concepts, {len(data['ideas'])} ideas)")
PY
