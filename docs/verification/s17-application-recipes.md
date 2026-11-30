# S17 Application recipes: verification

Status: **Implemented; recipes validated with the real generator in dry-run mode.** No application was generated or built for the recipes, and nothing was run on a server. Checked on macOS Apple Silicon on 2026-11-30.

## Scope

The Modules page of the documentation site has new sections: "What can you build with Ossiframe?" (eight recipes built from existing modules, with a selector and a copyable command), "What Ossiframe already does for you" (ten hard parts a developer does not have to build), and "Extend with custom modules" (seven concepts and six smaller first-module ideas, all needing a module to be written). No application feature, dependency or screenshot was added. The data lives in `docs/.vitepress/theme/recipes.json`.

## Recipe validation (`tools/check-recipes.sh`)

For every recipe the script checks the modules against `ossiframe-cli list --json`, the opt-in flags against the catalog and against the flags in the displayed command, and then runs the displayed command exactly as shown with `--dry-run` into a temporary directory.

| Check | Result |
| ----- | ------ |
| 8 recipes, 8 dry runs | all pass; every listed module is in the resolved module list; nothing was written |
| 7 concepts and 6 ideas | no command, no status, each starts from an existing recipe |
| Titles and order | equal to the specified lists |
| Mutation: a required flag removed from a command | caught (the command has no `--enable-tunnels`; the real CLI refuses the dry run) |
| Mutation: a module that does not exist | caught (not in the catalog; not in the resolved list) |
| Mutation: an identifier the CLI rejects | caught (the dry run fails with the CLI's message) |

The script runs in CI after the tests, in the module-composition hook (a catalog or flag change can break a recipe) and in the documentation hook when the recipes or the page change.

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

The six smaller ideas (Package Update Checker, Scheduled Jobs Viewer, Disk Usage Explorer, Reboot Required Checker, Clock Checker, Recent Logins Viewer) are concepts. They do not duplicate inventory, monitoring or logs. The text does not claim that the SSH user can read the data on every server, and it has not been tried on one.

## Status words

Each status follows `docs/compatibility.md` and the weakest module it relies on. Security Auditor is **Verified live** (Doctor discovery and audit ran on a real server). Server Monitor and PHP Hosting Manager are **Partly verified** (inventory ran, live monitoring did not; one provisioning run and one static-site deployment ran, Laravel, rollback and removal did not). SSH Workspace, Remote File Manager, Database Gateway, AI Server Assistant and Server Log Explorer are **Not verified**. The AI recipe notes that no request to a provider with a real key has run. The statuses are written by hand: when the compatibility page changes, update `recipes.json`.

## Page

- `pnpm docs:build` passes, including the dead-link check. The static HTML contains all eight recipes and all seven concepts.
- Rendered in headless Chrome at 1280 px and 390 px, in light and dark mode: no horizontal overflow, readable contrast, badges carry text as well as colour.
- A real mouse click selects a recipe and updates the command; the copy button copies, and reading the clipboard back returned exactly the displayed command; Enter and Space select a card; Tab moves between cards.

## Not verified

- Generating and building an app for each recipe. The CI "generated projects" job builds other combinations; these eight were only dry-run.
- Browsers other than Chrome, and screen reader output of the copy announcement.
- That the recipes make useful applications. They are combinations of modules; most of those modules have not run on a real server.
