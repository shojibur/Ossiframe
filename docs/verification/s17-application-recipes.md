# S17 Application recipes: verification

Status: **Implemented; recipes validated with the real generator in both generation modes, by dry run and by generating into a temporary folder.** No generated app was built or launched, and nothing was run on a server. Checked on macOS Apple Silicon on 2026-11-30.

## Scope

The Modules page of the documentation site has new sections: "What can you build with Ossiframe?" (eight recipes built from existing modules, with a selector and a copyable command), "What Ossiframe already does for you" (ten hard parts a developer does not have to build), and "Extend with custom modules" (seven concepts and five smaller first-module ideas, all needing a module to be written). No application feature, dependency or screenshot was added. The data lives in `docs/.vitepress/theme/recipes.json`.

## Recipe validation (`tools/check-recipes.sh`)

For every recipe, in both modes (standalone: `--rev "$(git rev-parse HEAD)"`, the default; local development: `--ossiframe-local "$PWD"`), the script builds the command exactly as the page does and checks it:

| Check | Result |
| ----- | ------ |
| Modules against `ossiframe-cli list --json`, opt-in flags against the catalog and against the command | all pass |
| `--dry-run`: resolves every listed module, writes nothing | 16 of 16 pass |
| Real generation into a temporary folder, deleted afterwards | 16 of 16 pass |
| Standalone project: Git dependencies pinned to the commit, no path dependency on the checkout. Local project: path dependencies on the checkout, no pinned Git dependency | pass |
| The generator's printed next steps (`cd`, `pnpm install`, `pnpm tauri dev`) equal the launch instruction on the page | pass |
| Verification statuses cannot claim more than the evidence: "Verified live" only for modules with live evidence, no recipe "verified as generated" without a record | pass |
| 7 concepts and 5 ideas: no command, no status, each starts from an existing recipe | pass |
| Mutations: launch instruction changed, a status overstated, a recipe marked verified without a record, the local suffix replaced by the standalone one (plus the earlier flag, module and identifier mutations) | all caught |

The script runs in CI after the tests, in the module-composition hook and in the documentation hook. A full run takes about 15 seconds.

## Two kinds of verification

Each card shows **Modules** (the status of the recipe's least verified module, from `docs/compatibility.md`) and **As generated** (whether an app generated from the recipe has run on a server). Only Security Auditor is Verified live for its modules. PHP Hosting Manager, and since 2026-11-30 Server Monitor and Server Log Explorer (Doctor's Monitoring and journal Logs ran on a real server), and SSH Workspace, Remote File Manager and Database Gateway (Deploy's terminal, read-only file browsing and tunnel start ran, see S14), are Partly verified. **As generated is Not verified for all eight.** The only generated app that ran on a real server (S02) had `linux-inventory` and the example `ports` module, so it is not one of these recipes, and the page says so.

## Overlap review of the ideas

Linux audit already has an `updates` step: pending security updates, cached update age and the reboot-required state. No idea repeats those, and the package idea (Pending Package List) adds only the package names behind the count. The other four ideas were checked against the audit, inventory, monitoring and logs modules and do not overlap: no cron or timer view (inventory lists services), no per-directory disk use (monitoring shows filesystems), no clock check, and no login records (Server Log Explorer can read authentication logs, and the idea says so).

## Windows and credential statements

| Statement | Checked against | Change |
| --------- | --------------- | ------ |
| "the `ossiframe-cli` tests failed" on Windows | latest Windows build check on `bbf47d4`: Doctor, Deploy and the generator tests all passed | `known-limitations.md` and `compatibility.md` now say so, link the run, and keep "never run on Windows" |
| "the OS keychain has no Windows backend" | `vault.rs`: macOS store only, other platforms report the keychain unavailable | kept, and stated in `security.md` and the page |
| `~/` key paths use `HOME` | `ident.rs` expands with `HOME` only; the key picker also tries `USERPROFILE` | kept, with the picker detail |
| Steering and ADR-0003 name the `keyring` crate | `Cargo.toml`: `keyring-core` with `apple-native-keyring-store` | `tech.md` corrected, ADR-0003 has a dated revision note |

The managed-file hash separator gap came from an earlier code review and was not re-checked; the text says that.

## "What Ossiframe already does for you"

Each row was checked against the owning document and the code before it was written.

| Claim | Checked against |
| ----- | --------------- |
| Host key trust flow, changed key blocks before credentials | `docs/security.md`, Host keys |
| Keychain only, key list by file name | `docs/security.md`, Credentials |
| Command shape, quoting, stdin secrets, bounded and redacted output | `docs/architecture.md` (Request path), `crates/ossiframe-core` |
| User, root through `sudo -n`, named user, read-only executor | `docs/security.md`, Doctor guarantees |
| Operation states, approval, locking, unknown outcome never retried | `docs/architecture.md` (Operation engine), `.kiro/steering/engineering.md` |
| One `ServerWorkspace` gives the server list, form and dialogs | `templates/starter/src/App.tsx`, `packages/ui/src/server-workspace.tsx` (it mounts `ServerForm`, `CredentialDialog`, `HostKeyDialog`) |
| Tables, dialogs, badges, meters, charts | file names in `packages/ui/src` |
| Size of a minimal module: 77 lines of Rust with a test, a 43-line page | `wc -l` on `templates/module/src/lib.rs` and `ui/Page.tsx` |

Password login and the AI assistant are stated with their "not verified" status. All nine deep links in the table resolve to an existing heading (checked in the built site). The table becomes stacked cards below 640 px, so nothing is cut off on a phone. The page makes no claim of live verification beyond what `docs/compatibility.md` records, and it says so.

The five smaller ideas (Pending Package List, Scheduled Jobs Viewer, Disk Usage Explorer, Clock Checker, Recent Logins Viewer) are concepts. They do not duplicate inventory, monitoring or logs, and the audit's update and reboot checks are not repeated. The text does not claim that the SSH user can read the data on every server, and it has not been tried on one.

## Status words

Each status follows `docs/compatibility.md` and the weakest module it relies on. Security Auditor is **Verified live** (Doctor discovery and audit ran on a real server). Server Monitor and PHP Hosting Manager are **Partly verified** (inventory ran, live monitoring did not; one provisioning run and one static-site deployment ran, Laravel, rollback and removal did not). SSH Workspace, Remote File Manager, Database Gateway, AI Server Assistant and Server Log Explorer are **Not verified**. The AI recipe notes that no request to a provider with a real key has run. The statuses are written by hand: when the compatibility page changes, update `recipes.json`.

## Page

- `pnpm docs:build` passes, including the dead-link check.
- Browser checks (headless Chrome): the homepage has an "Explore App Recipes" hero action and a call-out, and the hero action lands on the recipes. Standalone is the default mode, switching to local and back changes the command, the preview option adds `--dry-run` and dims the launch step with a note, both copy buttons put exactly the displayed text on the clipboard, and the arrow keys move between the modes. Every card shows both statuses. The comparison renders, the gallery links to the custom module tutorial, and all 23 internal links on the page return 200.
- No horizontal overflow at 1280 px or 390 px in light and dark mode. The three-column table becomes stacked cards on a phone.

## Not verified

- Launching a generated app (`pnpm tauri dev`) and building one for each recipe. The launch instruction matches the generator's own printed steps; nothing was run.
- Standalone apps building from a published commit for these recipes. The standalone command pins your checkout's current commit, which must be on GitHub.
- Browsers other than Chrome, and screen reader output.
- That the recipes make useful applications. They are combinations of modules; most of those modules have not run on a real server.
