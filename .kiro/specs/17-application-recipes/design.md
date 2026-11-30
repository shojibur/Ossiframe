# Design Document

## Files

| Path | Purpose |
| ---- | ------- |
| `docs/modules.md` | the new sections (recipes, what Ossiframe already does for you, custom module ideas); components `<RecipeGallery />` and `<ConceptList />` |
| `docs/.vitepress/theme/recipes.json` | the single source: recipes (id, title, summary, modules, flags, status, evidence, command) and custom concepts |
| `docs/.vitepress/theme/RecipeGallery.vue` | the gallery and the command panel; registered in `theme/index.ts` |
| `docs/.vitepress/theme/custom.css` | a few classes (`ossi-recipes*`) built on VitePress variables |
| `tools/check-recipes.sh` | validates `recipes.json` against `list --json` and `new --dry-run`; runs in CI |
| `docs/verification/s17-application-recipes.md` | validation results |

## Recipes

All commands run from an Ossiframe checkout with `--ossiframe-local "$PWD"`, like the README quick start. A published revision can be used instead with `--rev <commit>`. Dependencies of a module are added automatically, so the lists show the modules a reader would choose.

| Recipe | Modules | Opt-in flags | Status (from `compatibility.md`) |
| ------ | ------- | ------------ | -------------------------------- |
| Server Monitor | `linux-inventory`, `linux-monitoring` | none | Partly verified: inventory ran on a real server and Doctor's live metrics and history ran on 2026-11-30; the process list, pause and interval changes did not |
| SSH Workspace | `linux-inventory`, `ssh-terminal`, `ssh-filesystem` | `--enable-terminal`, `--enable-files` | Partly verified: a terminal session and a read-only file listing ran on 2026-11-30; the first release build's terminal had no colours or monospace font (fixed in code, not yet confirmed in a new build); transfers did not run |
| Security Auditor | `linux-inventory`, `linux-audit` | none | Verified live (Doctor audit, read-only) |
| Remote File Manager | `ssh-filesystem` | `--enable-files`, and `--enable-file-write` only if uploads and changes are wanted | Partly verified: read-only browsing ran on 2026-11-30; transfers and write mode did not |
| Database Gateway | `ssh-tunnel` | `--enable-tunnels` | Partly verified: a tunnel was listening on 2026-11-30; no client connected through it. It forwards a local port to a port reached from the server; it is not a database client |
| AI Server Assistant | `linux-inventory`, `linux-audit`, `ai-assistant` | none | Not verified: no request to a provider with a real key has run |
| PHP Hosting Manager | `ubuntu-provisioning`, `app-deploy` | `--enable-provisioning`, `--enable-app-deploy` | Partly verified: one provisioning run and one static-site deployment; Laravel, rollback and removal did not run; HTTPS is implemented, not run. Changes the server as root |
| Server Log Explorer | `linux-inventory`, `linux-logs` | none | Partly verified: inventory ran, and Doctor read the journal on 2026-11-30; live tail, export and file sources did not |

## Modes, preview and launch

`recipes.json` has a top-level `modes` object (the standalone and local suffix, the label and the note) and a `launch` template. A recipe stores its base `command` (without a mode) and its `dir`. The component builds the full command as `base + mode suffix (+ --dry-run)` and the launch line as `cd <dir> && pnpm install && pnpm tauri dev`. The validator builds the same strings from the same data.

| Mode | Suffix | For |
| ---- | ------ | --- |
| Standalone (default) | `--rev "$(git rev-parse HEAD)"` | An app pinned to a published commit. It builds without the checkout. The commit must be on GitHub |
| Local development | `--ossiframe-local "$PWD"` | Testing changes to Ossiframe itself, with path dependencies on the checkout |

## Two statuses per recipe

`modulesStatus` is that of the least verified module (Security Auditor: Verified live; PHP Hosting Manager: Partly verified; the others: Not verified, with the verified parts named in the note). `recipeStatus` is Not verified for every recipe: no app generated from a recipe has run on a server. The generated read-only app that ran on a server in S02 and S13 had a different module set, and the page says so.

## Overlap review

Every idea was reviewed against the existing modules. `linux-audit` already reports pending security updates, cached update age and the reboot-required state (the `updates` step), so no idea covers those, and the package idea (Pending Package List) adds only the package names behind the count. Scheduled Jobs Viewer, Disk Usage Explorer, Clock Checker and Recent Logins Viewer do not overlap: audit, inventory and monitoring have no cron or timer view, no per-directory disk use, no clock check and no login records (the Log Explorer can read authentication logs, and the idea says so).

## Platform and credential statements

Windows: the latest Windows CI run has Doctor, Deploy and the generator tests passing; the apps have never run on Windows; the keychain has a macOS backend only; `~/` in key paths needs `HOME`. Credentials: `keyring-core` with the macOS store; the steering and the ADR named the `keyring` crate.

## Custom module concepts

Docker Manager, Kubernetes Desktop, WordPress Manager, Backup Manager, Database Manager, GPU Server Manager, Node.js/Python Hosting Manager. Each is labelled a concept, names the existing recipe it could start from, states what custom development would be needed, and is marked not implemented and not verified. Application deployment supports Laravel, PHP and static sites only, so the Node.js/Python concept needs a new module.

## What Ossiframe already does for you

A table in `docs/modules.md`: hard part, what Ossiframe does, and a link to the owner (`security.md`, `architecture.md`, `cli.md`). Rows: SSH and host keys; credential storage; running commands safely; privilege; safe changes (operation states, approval, unknown outcome); storage; desktop shell and UI (`ServerWorkspace`); Tauri wiring; the generator and module registry; the optional AI assistant. Every row was checked against the owning document and the code: the starter's `App.tsx` is one `ServerWorkspace`, the UI package exports the dialogs and components named, and the generated example module is 77 lines of Rust (with a test) and a 43-line page. Password login and the AI assistant carry their "not verified" status in the row. The tone follows `documentation.md`: specific facts, no marketing language.

## Smaller ideas for a first module

Five ideas in `recipes.json` under `ideas`, shown by `<ConceptList source="ideas" />`: Pending Package List, Scheduled Jobs Viewer, Disk Usage Explorer, Clock Checker and Recent Logins Viewer. Each is one or two read-only operations and a page, and does not duplicate an existing module (inventory, monitoring and logs already cover services, metrics and logs). Whether the SSH user can read the data is a per-server question, and the text says so. The `ports` example module (233 lines with its tests) is the complete pattern to copy.

## Component

One Vue single-file component, no library. A grid of recipe cards (title, status badge, description, module chips, flag chips) and, below it, a command panel for the selected recipe with a copy button. The first recipe is selected by default, so the static HTML is complete. The cards are buttons (`aria-pressed`), the copy result is announced through an `aria-live` region, and copying falls back to a hidden textarea when the Clipboard API is unavailable. Styles use `--vp-c-*` variables, so dark mode needs no extra rules. The grid is two columns from 640 px and one column below.

## Validation

`tools/check-recipes.sh` checks, for every recipe: unique id; every module in the catalog and not an example; every opt-in flag of its modules present in `flags`, and every flag known to `new --help`; a valid status word; an evidence link to an existing file; and the exact displayed command, parsed with `shlex`, run with `--dry-run` into a temporary directory that must stay absent. The resolved module list printed by the dry run must contain every listed module. Concepts and ideas must carry no command and no status, and must start from existing recipes. Both modes are validated for every recipe, with `--dry-run` and by generating into a temporary directory, and the generated `Cargo.toml` must use Git dependencies at the pinned revision (standalone) or path dependencies on the checkout (local).
