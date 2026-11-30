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
| Server Monitor | `linux-inventory`, `linux-monitoring` | none | Partly verified: inventory ran on a real server, live metrics did not |
| SSH Workspace | `linux-inventory`, `ssh-terminal`, `ssh-filesystem` | `--enable-terminal`, `--enable-files` | Not verified |
| Security Auditor | `linux-inventory`, `linux-audit` | none | Verified live (Doctor audit, read-only) |
| Remote File Manager | `ssh-filesystem` | `--enable-files`, and `--enable-file-write` only if uploads and changes are wanted | Not verified |
| Database Gateway | `ssh-tunnel` | `--enable-tunnels` | Not verified. It forwards a local port to a port reached from the server; it is not a database client |
| AI Server Assistant | `linux-inventory`, `linux-audit`, `ai-assistant` | none | Not verified: no request to a provider with a real key has run |
| PHP Hosting Manager | `ubuntu-provisioning`, `app-deploy` | `--enable-provisioning`, `--enable-app-deploy` | Partly verified: one provisioning run and one static-site deployment; Laravel, rollback and removal did not run. Changes the server as root |
| Server Log Explorer | `linux-inventory`, `linux-logs` | none | Not verified |

## Custom module concepts

Docker Manager, Kubernetes Desktop, WordPress Manager, Backup Manager, Database Manager, GPU Server Manager, Node.js/Python Hosting Manager. Each is labelled a concept, names the existing recipe it could start from, states what custom development would be needed, and is marked not implemented and not verified. Application deployment supports Laravel, PHP and static sites only, so the Node.js/Python concept needs a new module.

## What Ossiframe already does for you

A table in `docs/modules.md`: hard part, what Ossiframe does, and a link to the owner (`security.md`, `architecture.md`, `cli.md`). Rows: SSH and host keys; credential storage; running commands safely; privilege; safe changes (operation states, approval, unknown outcome); storage; desktop shell and UI (`ServerWorkspace`); Tauri wiring; the generator and module registry; the optional AI assistant. Every row was checked against the owning document and the code: the starter's `App.tsx` is one `ServerWorkspace`, the UI package exports the dialogs and components named, and the generated example module is 77 lines of Rust (with a test) and a 43-line page. Password login and the AI assistant carry their "not verified" status in the row. The tone follows `documentation.md`: specific facts, no marketing language.

## Smaller ideas for a first module

Six ideas in `recipes.json` under `ideas`, shown by `<ConceptList source="ideas" />`: Package Update Checker, Scheduled Jobs Viewer, Disk Usage Explorer, Reboot Required Checker, Clock Checker and Recent Logins Viewer. Each is one or two read-only operations and a page, and does not duplicate an existing module (inventory, monitoring and logs already cover services, metrics and logs). Whether the SSH user can read the data is a per-server question, and the text says so. The `ports` example module (233 lines with its tests) is the complete pattern to copy.

## Component

One Vue single-file component, no library. A grid of recipe cards (title, status badge, description, module chips, flag chips) and, below it, a command panel for the selected recipe with a copy button. The first recipe is selected by default, so the static HTML is complete. The cards are buttons (`aria-pressed`), the copy result is announced through an `aria-live` region, and copying falls back to a hidden textarea when the Clipboard API is unavailable. Styles use `--vp-c-*` variables, so dark mode needs no extra rules. The grid is two columns from 640 px and one column below.

## Validation

`tools/check-recipes.sh` checks, for every recipe: unique id; every module in the catalog and not an example; every opt-in flag of its modules present in `flags`, and every flag known to `new --help`; a valid status word; an evidence link to an existing file; and the exact displayed command, parsed with `shlex`, run with `--dry-run` into a temporary directory that must stay absent. The resolved module list printed by the dry run must contain every listed module. Concepts and ideas must carry no command and no status, and must start from existing recipes.
