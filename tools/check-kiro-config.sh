#!/usr/bin/env bash
# Validates the Kiro configuration in .kiro/ without running Kiro. Reads repository files only:
# no build, no network, no server.
#
# Hooks    schema (version v1, PascalCase trigger, regex matcher, command action, timeout seconds), the
#          command exists and is executable, the matcher selects the files it is meant for and not others,
#          and no hook script contains a forbidden command (ssh, curl, git commit/push, publish, deploy).
# Steering front matter (inclusion always|fileMatch|manual|auto, fileMatchPattern, name and description
#          for auto), file references exist, and each glob selects the files it is meant for.
# Agents   name equals the file name, tools are known, write and web are excluded, resources exist and
#          stay inside the Kiro limits (32 files, 100000 characters), commit/push/rm/network are denied.
# Skills   name equals the folder name and follows the Kiro naming rules.
#
# This checks the configuration against the Kiro documentation (kiro.dev/docs/hooks, steering,
# custom-agents, skills). It cannot prove that Kiro triggers a hook: see docs/verification/s16-*.md.
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 - <<'PY'
import glob, json, os, re, sys

problems = []
def bad(msg): problems.append(msg)

# ---- minimal YAML subset (mappings, scalar lists, lists of mappings, flow lists) -----------------
def scalar(v):
    v = v.strip()
    if v.startswith("[") or v.startswith("{"):
        return json.loads(v)
    if len(v) >= 2 and v[0] == v[-1] and v[0] in "\"'":
        return v[1:-1]
    return {"true": True, "false": False}.get(v, v)

def parse_block(lines, i, indent):
    if lines[i][1].startswith("- "):
        out = []
        while i < len(lines) and lines[i][0] == indent and lines[i][1].startswith("- "):
            rest = lines[i][1][2:]
            if re.match(r"^[\w-]+:( |$)", rest) and not rest.startswith(("[", "{")):
                lines[i] = (indent + 2, rest)  # a mapping starts on the dash line
                item, i = parse_block(lines, i, indent + 2)
                out.append(item)
            else:
                out.append(scalar(rest))
                i += 1
        return out, i
    out = {}
    while i < len(lines) and lines[i][0] == indent:
        m = re.match(r"^([\w-]+):(?: (.*))?$", lines[i][1])
        if not m:
            raise ValueError(f"cannot parse line: {lines[i][1]!r}")
        key, val = m.group(1), m.group(2)
        i += 1
        if val is None or val == "":
            if i < len(lines) and lines[i][0] > indent:
                out[key], i = parse_block(lines, i, lines[i][0])
            elif i < len(lines) and lines[i][0] == indent and lines[i][1].startswith("- "):
                out[key], i = parse_block(lines, i, indent)
            else:
                out[key] = None
        else:
            out[key] = scalar(val)
    return out, i

def front_matter(path):
    text = open(path, encoding="utf-8").read()
    if not text.startswith("---\n"):
        return None, text
    end = text.find("\n---\n", 4)
    if end < 0:
        return None, text
    raw = text[4:end].split("\n")
    lines = [(len(l) - len(l.lstrip(" ")), l.strip()) for l in raw if l.strip() and not l.strip().startswith("#")]
    data, _ = parse_block(lines, 0, lines[0][0]) if lines else ({}, 0)
    return data, text[end + 5:]

def glob_re(pat):
    out, i = "", 0
    while i < len(pat):
        if pat.startswith("**/", i):
            out += "(?:.*/)?"; i += 3
        elif pat.startswith("**", i):
            out += ".*"; i += 2
        elif pat[i] == "*":
            out += "[^/]*"; i += 1
        elif pat[i] == "?":
            out += "[^/]"; i += 1
        else:
            out += re.escape(pat[i]); i += 1
    return re.compile("^" + out + "$")

# ---- hooks ---------------------------------------------------------------------------------------
# Matcher samples: hook name -> (paths that must match, paths that must not match).
HOOK_SAMPLES = {
    "Rust formatting and targeted tests": (
        ["crates/ossiframe-core/src/command.rs", "modules/linux-logs/src/lib.rs", "/abs/crates/x/src/a.rs"],
        ["docs/index.md", "packages/ui/src/field.tsx", "Cargo.toml"]),
    "Doctor security boundary and IPC capabilities": (
        ["apps/doctor/src-tauri/capabilities/main.json", "apps/deploy/src-tauri/build.rs",
         "apps/doctor/src-tauri/src/lib.rs", "crates/ossiframe-desktop/src/dispatch.rs",
         "crates/ossiframe-core/src/executor.rs", "crates/ossiframe-desktop/src/tauri_support.rs",
         "crates/ossiframe-desktop/src/provisioning/commands.rs", "modules/ssh-terminal/src/commands.rs",
         "modules/linux-logs/Cargo.toml", "crates/ossiframe-ssh/Cargo.toml", "Cargo.toml"],
        ["crates/ossiframe-core/src/command.rs", "apps/doctor/src/main.tsx", "docs/security.md", "packages/ui/package.json"]),
    "Module composition and generator": (
        ["modules/linux-audit/Cargo.toml", "modules/linux-audit/ui/index.ts", "apps/deploy/src/modules.ts",
         "templates/starter/src-tauri/src/lib.rs", "tools/ossiframe-cli/src/plan.rs",
         "examples/custom-module/src/lib.rs"],
        ["modules/linux-audit/src/commands.rs", "docs/modules.md", "apps/deploy/src/main.tsx"]),
    "Documentation consistency and site build": (
        ["docs/index.md", "docs/.vitepress/config.mts", "docs/.vitepress/theme/recipes.json", "README.md", "CONTRIBUTING.md", "CHANGELOG.md"],
        ["crates/ossiframe-core/src/lib.rs", "docs/public/brand/doctor.png", "apps/doctor/src/main.tsx"]),
}
FORBIDDEN = re.compile(
    r"(^|[\s;&|(`])(ssh|scp|sftp|curl|wget|nc|rsync)\s"
    r"|git\s+(commit|push|tag|reset|checkout|restore|clean|stash|rebase|merge)\b"
    r"|\b(gh\s+(pr|release|repo)|cargo\s+publish|npm\s+publish|pnpm\s+publish|tauri\s+(build|dev))\b"
    r"|ossiframe-cli\s+(--\s+)?(new|add|remove|new-module|recover)\b"
    r"|\bsudo\b|rm\s+-rf")
seen = set()
for f in sorted(glob.glob(".kiro/hooks/*.json")):
    try:
        cfg = json.load(open(f))
    except Exception as e:
        bad(f"{f}: not valid JSON ({e})"); continue
    if cfg.get("version") != "v1": bad(f"{f}: version must be \"v1\"")
    if not isinstance(cfg.get("hooks"), list) or not cfg["hooks"]: bad(f"{f}: hooks must be a non-empty array"); continue
    for h in cfg["hooks"]:
        name = h.get("name", "<unnamed>")
        seen.add(name)
        ctx = f"{f} [{name}]"
        if not h.get("name"): bad(f"{ctx}: name is required")
        if h.get("trigger") != "PostFileSave":
            bad(f"{ctx}: trigger {h.get('trigger')!r}; only PostFileSave (the documented example) is used here")
        a = h.get("action", {})
        if a.get("type") != "command" or not a.get("command"): bad(f"{ctx}: action must be type command with a command")
        t = h.get("timeout")
        if not isinstance(t, int) or not 1 <= t <= 1800: bad(f"{ctx}: timeout must be seconds, 1 to 1800 (got {t!r})")
        cmd = (a.get("command") or "").split(" ")[0]
        if cmd:
            if not os.path.isfile(cmd): bad(f"{ctx}: command {cmd} does not exist")
            elif not os.access(cmd, os.X_OK): bad(f"{ctx}: command {cmd} is not executable")
            elif not cmd.startswith(".kiro/hooks/scripts/"): bad(f"{ctx}: command must live in .kiro/hooks/scripts/")
        try:
            rx = re.compile(h.get("matcher", ""))
        except re.error as e:
            bad(f"{ctx}: matcher is not a valid regex ({e})"); continue
        yes, no = HOOK_SAMPLES.get(name, ([], []))
        if name not in HOOK_SAMPLES: bad(f"{ctx}: add matcher samples for this hook to tools/check-kiro-config.sh")
        # Kiro does not document whether it passes absolute or workspace-relative paths: test both.
        for p in yes:
            for form in (p, "/w/Ossiframe/" + p):
                if not rx.search(form): bad(f"{ctx}: matcher should select {form}")
        for p in no:
            for form in (p, "/w/Ossiframe/" + p):
                if rx.search(form): bad(f"{ctx}: matcher should not select {form}")
for name in HOOK_SAMPLES:
    if name not in seen: bad(f"hook {name!r} has samples but no hook file")
for s in sorted(glob.glob(".kiro/hooks/scripts/*.sh")) + ["tools/check-doctor-boundary.sh"]:
    for n, line in enumerate(open(s, encoding="utf-8"), 1):
        code = line.split("#", 1)[0] if not re.search(r"""["'].*#.*["']""", line) else line
        if line.lstrip().startswith("#"):
            continue
        if FORBIDDEN.search(code):
            bad(f"{s}:{n}: forbidden command in a hook script: {line.strip()[:80]}")

# ---- steering ------------------------------------------------------------------------------------
STEER_SAMPLES = {
    "rust.md": (["crates/ossiframe-core/src/command.rs", "Cargo.toml", "modules/x/Cargo.toml"], ["docs/index.md", "packages/ui/src/a.tsx"]),
    "frontend.md": (["packages/ui/src/field.tsx", "modules/linux-monitoring/ui/Monitoring.tsx", "apps/deploy/src/main.tsx", "apps/deploy/vite.config.ts", "packages/ui/src/theme.css"], ["crates/ossiframe-core/src/lib.rs", "docs/index.md"]),
    "modules.md": (["modules/linux-audit/src/lib.rs", "tools/ossiframe-cli/src/plan.rs", "templates/starter/src/main.tsx", "apps/doctor/src/modules.ts", "examples/custom-module/src/lib.rs"], ["docs/index.md", "packages/ui/src/field.tsx"]),
    "documentation.md": (["docs/index.md", "README.md", "CHANGELOG.md", "docs/.vitepress/config.mts"], ["crates/ossiframe-core/src/lib.rs", "modules/x/README.md"]),
}
ALWAYS = {"engineering.md", "product.md", "structure.md", "tech.md"}
for f in sorted(glob.glob(".kiro/steering/*.md")):
    base = os.path.basename(f)
    fm, body = front_matter(f)
    if fm is None: bad(f"{f}: missing front matter"); continue
    inc = fm.get("inclusion")
    if inc not in ("always", "fileMatch", "manual", "auto"): bad(f"{f}: inclusion {inc!r} is not always, fileMatch, manual or auto")
    if inc == "fileMatch":
        pats = fm.get("fileMatchPattern")
        pats = [pats] if isinstance(pats, str) else pats
        if not pats: bad(f"{f}: fileMatch needs fileMatchPattern"); continue
        rxs = [glob_re(p) for p in pats]
        yes, no = STEER_SAMPLES.get(base, ([], []))
        if base not in STEER_SAMPLES: bad(f"{f}: add glob samples to tools/check-kiro-config.sh")
        for p in yes:
            if not any(r.match(p) for r in rxs): bad(f"{f}: patterns should select {p}")
        for p in no:
            if any(r.match(p) for r in rxs): bad(f"{f}: patterns should not select {p}")
    if inc == "auto" and not (fm.get("name") and fm.get("description")): bad(f"{f}: auto needs name and description")
    if base in ALWAYS and inc != "always": bad(f"{f}: the architecture and security rules must stay always-included")
    for ref in re.findall(r"#\[\[(?:file|folder):([^\]:]+)", body):
        if not os.path.exists(ref): bad(f"{f}: referenced path {ref} does not exist")
if not any((front_matter(f)[0] or {}).get("inclusion") == "manual" for f in glob.glob(".kiro/steering/*.md")):
    bad("steering: no manual workflow (inclusion: manual) found")

# ---- agents --------------------------------------------------------------------------------------
KNOWN_TOOLS = {"read", "write", "shell", "web", "knowledge", "subagent"}
for f in sorted(glob.glob(".kiro/agents/*.md")):
    fm, body = front_matter(f)
    stem = os.path.basename(f)[:-3]
    if fm is None: bad(f"{f}: missing front matter"); continue
    if fm.get("name") != stem: bad(f"{f}: name {fm.get('name')!r} must equal the file name {stem!r}")
    if not fm.get("description"): bad(f"{f}: description is required")
    tools = set(fm.get("tools") or [])
    if not tools <= KNOWN_TOOLS: bad(f"{f}: unknown tools {sorted(tools - KNOWN_TOOLS)}")
    if "write" in tools: bad(f"{f}: a read-only agent must not list write")
    ex = set(fm.get("excludedTools") or [])
    if not {"write", "web"} <= ex: bad(f"{f}: excludedTools must contain write and web")
    if fm.get("includeMcpJson") is not False or fm.get("includePowers") is not False:
        bad(f"{f}: includeMcpJson and includePowers must be false")
    res = [r[7:] for r in fm.get("resources") or [] if isinstance(r, str) and r.startswith("file://")]
    total = 0
    for r in res:
        if not os.path.isfile(r): bad(f"{f}: resource {r} does not exist")
        else: total += len(open(r, encoding="utf-8").read())
    if len(res) > 32 or total > 100000: bad(f"{f}: resources are {len(res)} files / {total} characters (limits 32 / 100000)")
    for need in ("engineering.md",):
        if f".kiro/steering/{need}" not in res: bad(f"{f}: must load .kiro/steering/{need}")
    rules = (fm.get("permissions") or {}).get("rules") or []
    allow = [m for r in rules if r.get("effect") == "allow" for m in r.get("match", [])]
    deny = [m for r in rules if r.get("effect") == "deny" for m in r.get("match", [])]
    for must in ("git commit*", "git push*", "rm *", "ssh*", "curl *", "sudo *"):
        if must not in deny: bad(f"{f}: deny rule {must!r} is missing")
    for m in deny:
        if re.fullmatch(r"\*[^ *]+\*", m):
            bad(f"{f}: deny rule {m!r} matches any command that merely contains that word (it once blocked every read of src-tauri); anchor it, for example 'tauri *'")
    for m in allow:
        if re.match(r"^(git (commit|push|reset|checkout|restore|tag)|rm|mv|ssh|scp|curl|wget|sudo|pnpm|npm|cargo (run|build|install))\b", m):
            bad(f"{f}: allow rule {m!r} is not read-only")
    if "never" not in body.lower() and "read-only" not in body.lower(): bad(f"{f}: the prompt must state that the agent is read-only")

# ---- skills --------------------------------------------------------------------------------------
for f in sorted(glob.glob(".kiro/skills/*/SKILL.md") + glob.glob("templates/starter/.kiro/skills/*/SKILL.md")):
    fm, _ = front_matter(f)
    folder = os.path.basename(os.path.dirname(f))
    if fm is None: bad(f"{f}: missing front matter"); continue
    n = fm.get("name", "")
    if n != folder: bad(f"{f}: name {n!r} must equal the folder name {folder!r}")
    if not re.fullmatch(r"[a-z0-9]+(-[a-z0-9]+)*", n or "") or len(n) > 64: bad(f"{f}: name must be lowercase letters, digits and hyphens, at most 64")
    d = fm.get("description", "")
    if not d or len(d) > 1024: bad(f"{f}: description is required and at most 1024 characters")

if problems:
    print("\n".join(problems))
    sys.exit(1)
print(f"Kiro configuration: ok ({len(seen)} hooks, {len(glob.glob('.kiro/steering/*.md'))} steering files, {len(glob.glob('.kiro/agents/*.md'))} agents)")
PY
