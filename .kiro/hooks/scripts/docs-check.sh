#!/usr/bin/env bash
# Kiro hook: documentation consistency and site build.
# Fast checks on every documentation change:
#   - no server IP addresses (documentation ranges and loopback are allowed) or local home paths
#   - balanced `<!-- #region -->` markers, and every `<!--@include: ...#region-->` points to one
# Then the VitePress build (fails on dead internal links). After a successful build, later edits
# within 2 minutes skip it, so a burst of edits does not rebuild the site each time. The build writes only docs/.vitepress/.
# shellcheck source=.kiro/hooks/scripts/lib.sh
. "$(dirname "$0")/lib.sh"
hook_init docs-check
case "$CHANGED" in
  docs/.vitepress/cache/* | docs/.vitepress/dist/* | */node_modules/*) hook_done ;;
esac

consistency() {
  python3 - <<'PY'
import ipaddress, pathlib, re, sys
root = pathlib.Path(".")
files = [root / p for p in ("README.md", "CONTRIBUTING.md", "SECURITY.md", "CHANGELOG.md")]
files += [p for p in (root / "docs").rglob("*.md") if "node_modules" not in p.parts and ".vitepress" not in p.parts]
allowed = [ipaddress.ip_network(n) for n in ("203.0.113.0/24", "198.51.100.0/24", "192.0.2.0/24", "127.0.0.0/8", "0.0.0.0/32")]
ip_re = re.compile(r"(?<![\w.])(\d{1,3}(?:\.\d{1,3}){3})(?![\w.])")
problems = []
regions = {}
for f in files:
    text = f.read_text(encoding="utf-8")
    for n, line in enumerate(text.splitlines(), 1):
        for m in ip_re.finditer(line):
            try:
                ip = ipaddress.ip_address(m.group(1))
            except ValueError:
                continue
            if not any(ip in net for net in allowed):
                problems.append(f"{f}:{n}: IP address {ip} (use 203.0.113.x or example.com)")
        if re.search(r"/Users/[A-Za-z]|/home/[a-z][\w-]*/(?!deploy)", line) and "example" not in line:
            problems.append(f"{f}:{n}: local home path")
    opened = re.findall(r"<!--\s*#region\s+([\w.-]+)\s*-->", text)
    closed = re.findall(r"<!--\s*#endregion\s+([\w.-]+)\s*-->", text)
    if sorted(opened) != sorted(closed):
        problems.append(f"{f}: unbalanced region markers {sorted(set(opened) ^ set(closed))}")
    regions[f.resolve()] = set(opened)
for f in files:
    for n, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
        m = re.search(r"<!--@include:\s*([^#\s]+?)(?:#([\w.-]+))?(?:\{[^}]*\})?\s*-->", line)
        if not m:
            continue
        target = (f.parent / m.group(1)).resolve()
        if not target.exists():
            problems.append(f"{f}:{n}: include target {m.group(1)} does not exist")
        elif m.group(2) and m.group(2) not in regions.get(target, set()):
            problems.append(f"{f}:{n}: region {m.group(2)} not found in {m.group(1)}")
print(f"checked {len(files)} files")
if problems:
    print("\n".join(problems))
    sys.exit(1)
PY
}

consistency >> "$HOOK_LOG" 2>&1
step_result "docs consistency" $?

# The recipes on the Modules page must still work with the generator.
case "$CHANGED" in
  docs/modules.md | docs/.vitepress/theme/recipes.json | docs/.vitepress/theme/RecipeGallery.vue | "")
    step "application recipes (dry runs)" tools/check-recipes.sh ;;
esac

# The stamp exists only after a successful build. After a failed build the next edit always rebuilds,
# so a fix is confirmed at once; after a success, builds run at most every 2 minutes.
stamp=target/kiro-hooks/docs-build.ok
if [ -f "$stamp" ] && [ "$(( $(date +%s) - $(stat -f %m "$stamp" 2>/dev/null || stat -c %Y "$stamp") ))" -lt 120 ]; then
  echo "site build skipped: last successful build less than 2 minutes ago" >> "$HOOK_LOG"
else
  rm -f "$stamp"
  before="$HOOK_FAILED"
  HOOK_FAILED=0
  step "VitePress build (dead links fail)" pnpm -s docs:build
  [ "$HOOK_FAILED" -eq 0 ] && touch "$stamp"
  [ "$before" -ne 0 ] && HOOK_FAILED=1
fi
hook_done
