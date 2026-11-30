#!/usr/bin/env bash
# Validates the application recipes on the Modules documentation page
# (docs/.vitepress/theme/recipes.json) against the real generator, in both generation modes
# (standalone, pinned to a Git commit, and local development):
#   - every module exists in `ossiframe-cli list --json` and is not an example module
#   - the opt-in flags of the recipe match the catalog and the flags in the displayed command
#   - the displayed command, exactly as the page builds it, passes `ossiframe-cli new ... --dry-run`
#     (the dry run resolves every listed module and writes nothing), and then generates a project
#     in a temporary directory that is deleted afterwards
#   - the generated project uses Git dependencies at the pinned commit (standalone) or path
#     dependencies on this checkout (local), and the generator's printed next steps equal the
#     launch instruction on the page
#   - verification statuses are well formed and cannot claim more than the evidence allows
#   - the custom module concepts and ideas are well formed
# No network, no server, nothing is written outside a temporary directory.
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
known_flags = set(re.findall(r"--enable-[a-z-]+", cli("new", "--help").stdout))
head = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
root = os.getcwd()

STATUS = {"Verified live", "Partly verified", "Implemented", "Not verified"}
# Modules with live evidence in docs/compatibility.md (inventory and audit: Doctor on a real server;
# monitoring and journal logs: Doctor, partly; provisioning and deployment: one run each; Deploy's
# terminal, file browsing and tunnel start: partly, 2026-11-30). Extend only together with that page.
LIVE = {"linux-inventory", "linux-audit"}
PARTLY = LIVE | {"ubuntu-provisioning", "app-deploy", "linux-monitoring", "linux-logs",
                 "ssh-terminal", "ssh-filesystem", "ssh-tunnel"}
REQUIRED = {"id", "title", "summary", "modules", "flags", "dir", "command",
            "modulesStatus", "modulesNote", "recipeStatus"}

modes = data["modes"]
if data.get("defaultMode") not in modes: bad("defaultMode is not one of the modes")
if set(modes) != {"standalone", "local"}: bad("modes must be standalone and local")
launch_steps = [s.strip() for s in data["launch"].split("&&")]

def full_command(r, mode):
    return f"{r['command']} {modes[mode]['suffix']}"

ids = [r.get("id") for r in data["recipes"]]
if len(ids) != len(set(ids)): bad("duplicate recipe ids")
dry_runs = generations = 0

with tempfile.TemporaryDirectory() as tmp:
    for r in data["recipes"]:
        rid = r.get("id", "<no id>")
        missing = REQUIRED - set(r)
        if missing:
            bad(f"{rid}: missing fields {sorted(missing)}"); continue
        for k in ("modulesStatus", "recipeStatus"):
            if r[k] not in STATUS: bad(f"{rid}: {k} {r[k]!r} is not one of {sorted(STATUS)}")
        # A status may not claim more than the modules' evidence allows, and a recipe is not verified as a
        # generated app without a record.
        if r["modulesStatus"] == "Verified live" and not set(r["modules"]) <= LIVE:
            bad(f"{rid}: Verified live, but {sorted(set(r['modules']) - LIVE)} have no live evidence")
        if r["modulesStatus"] == "Partly verified" and not set(r["modules"]) <= PARTLY:
            bad(f"{rid}: Partly verified, but {sorted(set(r['modules']) - PARTLY)} have no live evidence")
        if r["recipeStatus"] != "Not verified":
            ev = r.get("recipeEvidence", "")
            if not ev or not os.path.isfile(os.path.join("docs", ev)):
                bad(f"{rid}: recipeStatus {r['recipeStatus']!r} needs a recipeEvidence record in docs/")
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

        for mode in modes:
            label = f"{rid} [{mode}]"
            try:
                tokens = shlex.split(full_command(r, mode))
            except ValueError as e:
                bad(f"{label}: command does not parse ({e})"); continue
            if tokens[:6] != ["cargo", "run", "-p", "ossiframe-cli", "--", "new"]:
                bad(f"{label}: command must start with `cargo run -p ossiframe-cli -- new`"); continue
            args = tokens[5:]
            if args[1] != r["dir"]: bad(f"{label}: dir {r['dir']} is not the directory in the command ({args[1]})")
            in_cmd = {t for t in args if t.startswith("--enable-")}
            if in_cmd != set(r["flags"]): bad(f"{label}: the command has {sorted(in_cmd)}, the recipe lists {sorted(r['flags'])}")
            if "--modules" not in args or args[args.index("--modules") + 1].split(",") != r["modules"]:
                bad(f"{label}: --modules differs from the recipe modules {r['modules']}")
            if "--dry-run" in args: bad(f"{label}: the displayed command must not contain --dry-run")
            if mode == "standalone":
                if "--rev" not in args or args[args.index("--rev") + 1] != "$(git rev-parse HEAD)":
                    bad(f"{label}: standalone must use --rev \"$(git rev-parse HEAD)\"")
                if "--ossiframe-local" in args: bad(f"{label}: standalone must not use --ossiframe-local")
            else:
                if "--ossiframe-local" not in args or args[args.index("--ossiframe-local") + 1] != "$PWD":
                    bad(f"{label}: local must use --ossiframe-local \"$PWD\"")
                if "--rev" in args: bad(f"{label}: local must not use --rev")

            def real(args):
                """The command as a shell would run it from this checkout, with ~/ in a temporary directory."""
                out = []
                for t in args:
                    if t == "$PWD": t = root
                    elif t == "$(git rev-parse HEAD)": t = head
                    elif t.startswith("~/"): t = target
                    out.append(t)
                return out

            target = os.path.join(tmp, f"{rid}-{mode}")
            # 1. dry run: resolves the modules, writes nothing
            res = cli(*real(args), "--dry-run")
            dry_runs += 1
            text = res.stdout + res.stderr
            if res.returncode != 0:
                bad(f"{label}: dry run failed: {text.strip()[:200]}")
            else:
                block = text.split("Modules (dependencies included):", 1)[-1]
                resolved = set(re.findall(r"^\s+([a-z][a-z0-9-]*)\s*$", block, re.M))
                for m in r["modules"]:
                    if m not in resolved: bad(f"{label}: the dry run does not include {m} (resolved: {sorted(resolved)})")
            if os.path.exists(target): bad(f"{label}: the dry run wrote {target}")

            # 2. real generation into the temporary directory
            res = cli(*real(args))
            generations += 1
            text = res.stdout + res.stderr
            if res.returncode != 0:
                bad(f"{label}: generation failed: {text.strip()[:200]}"); continue
            if not os.path.isfile(os.path.join(target, "ossiframe.json")): bad(f"{label}: no ossiframe.json was generated")
            cargo = open(os.path.join(target, "src-tauri", "Cargo.toml"), encoding="utf-8").read()
            if mode == "standalone":
                if f'rev = "{head}"' not in cargo or 'git = "https://github.com/shojibur/Ossiframe"' not in cargo:
                    bad(f"{label}: the generated Cargo.toml has no Git dependency pinned to {head[:7]}")
                if f'path = "{root}' in cargo: bad(f"{label}: standalone must have no path dependency on the checkout")
            else:
                if f'path = "{root}/crates/ossiframe-core"' not in cargo:
                    bad(f"{label}: the generated Cargo.toml has no path dependency on this checkout")
                if "rev = " in cargo and "github.com/shojibur/Ossiframe" in cargo:
                    bad(f"{label}: local must have no pinned Git dependency")
            # 3. the next steps the generator prints equal the launch instruction on the page
            after = text.split("Next:", 1)[-1].splitlines()
            steps = [l.strip() for l in after if l.strip()][:3]
            if len(steps) < 3 or not steps[0].startswith("cd ") or steps[1:] != launch_steps:
                bad(f"{label}: the generator prints {steps}, the page says {launch_steps}")

ids_set = set(ids)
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

expected_c = ["Docker Manager", "Kubernetes Desktop", "WordPress Manager", "Backup Manager",
              "Database Manager", "GPU Server Manager", "Node.js/Python Hosting Manager"]
expected_i = ["Pending Package List", "Scheduled Jobs Viewer", "Disk Usage Explorer",
              "Clock Checker", "Recent Logins Viewer"]
expected_r = ["Server Monitor", "SSH Workspace", "Security Auditor", "Remote File Manager",
              "Database Gateway", "AI Server Assistant", "PHP Hosting Manager", "Server Log Explorer"]
if [c["title"] for c in data["concepts"]] != expected_c: bad("concept titles differ from the specified list")
if [c["title"] for c in data["ideas"]] != expected_i: bad("idea titles differ from the reviewed list")
if [r["title"] for r in data["recipes"]] != expected_r: bad("recipe titles differ from the specified list")

if problems:
    print("\n".join(problems))
    sys.exit(1)
print(f"Recipes: ok ({len(data['recipes'])} recipes, both modes: {dry_runs} dry runs and {generations} generations; "
      f"{len(data['concepts'])} concepts, {len(data['ideas'])} ideas)")
PY
