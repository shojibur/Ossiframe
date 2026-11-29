# S14 Documentation and Release Readiness: verification

Status: **In progress.** This file records the documentation checks and the visual review. Screenshots, live blocker checks and the release dry run are not done yet.

## Diagrams in `docs/architecture.md`

Checked on 2026-11-29 against the code, not by eye.

Commands and files:

- `cargo metadata --no-deps --format-version 1` (features and Ossiframe dependencies of every workspace package).
- `cargo tree -p ossiframe-doctor -e features` and `cargo tree -p ossiframe-deploy -e features`.
- `cargo run -q -p ossiframe-cli -- list --json` (module ids, manifest dependencies, opt-in flags, presets).
- `apps/doctor/src-tauri/src/lib.rs` and `apps/deploy/src-tauri/src/lib.rs` (`.register` calls), `apps/*/src/modules.ts`, `crates/ossiframe-desktop/src/{dispatch,activity,store}.rs`, `crates/ossiframe-core/src/{executor,command}.rs`, `tools/ossiframe-cli/src/render.rs`, `templates/starter/src/modules.ts`, `packages/ui/src/module-ui.ts`.

| Diagram | Result |
|---|---|
| Crate features | Matches. `ossiframe-ssh`: `terminal`, `sftp`, `forward`. `ossiframe-desktop`: `tauri`; `provisioning` (with `tauri`); `terminal`, `files` and `tunnels` enable the matching `ossiframe-ssh` features. Module features match their manifests |
| Module dependencies | Matches `list --json`. `linux-audit`, `linux-logs`, `ai-assistant` and `ubuntu-provisioning` depend on `linux-inventory`; `app-deploy` on `ubuntu-provisioning`; the others have none |
| App composition | Matches. Doctor registers linux-inventory, linux-audit, linux-monitoring, linux-logs and ai-assistant, with only the desktop `tauri` feature. Deploy registers linux-inventory, linux-monitoring, linux-logs, ssh-terminal, ssh-filesystem, ssh-tunnel, ubuntu-provisioning and ai-assistant, and uses app-deploy through its commands |
| Request path | Matches `dispatch.rs` (`run_operation` and `poll_operation` wrap the connection in `ReadOnly`), `executor.rs` (`ReadOnly` refuses every privilege other than `User`) and the provisioning engine used by provisioning and app-deploy |

Note: `ssh-terminal`, `ssh-filesystem` and `ssh-tunnel` have a Cargo dependency on `ossiframe-mod-ai-assistant` for their unit tests. It is not a manifest dependency and is not drawn.

Not checked: the Mermaid rendering itself (not rendered locally), and the plan lifetime and remote lock unit name, which were carried over from the previous architecture page.

## Developer guide

- The CLI reference was copied from `ossiframe-cli <command> --help` for every command.
- The custom module tutorial was followed end to end from a local checkout.
- `cargo test -p ossiframe-cli`: 98 passed, 0 failed.

## Required checks after the documentation changes

Run on 2026-11-29 on the uncommitted S14 tree (based on `ff0b949`).

| Check | Result |
|---|---|
| `cargo test --workspace --all-features` | 803 passed, 0 failed |
| `cargo fmt --check` | Passed |
| `cargo clippy --workspace --all-targets -- -D warnings`, with and without `--all-features` | Passed |
| `pnpm typecheck`, `pnpm lint`, `pnpm build` | Passed |
| `cargo audit` | Passed (exit 0, 610 crates) |
| `shellcheck` | Not run: not installed locally. No script changed in S14; CI runs it |

Re-run after the visual fixes and the Windows workflow: the same results (803 tests passed). `.github/workflows/windows.yml` parses as YAML; it has not run on GitHub.

## Visual consistency review

Run on 2026-11-29. Release builds (`tauri build --bundles app`) of Doctor, Deploy and a generated app were built after the fixes below. The generated app used every UI module with all opt-in flags (`--ossiframe-local`).

How the pages were reviewed: the production frontend of each build (the same `dist` that the bundle embeds) was opened in Chrome with mocked IPC responses, at 1440 x 900 and at the minimum window size of 900 x 600, in light and dark themes. No server was contacted. The native windows were not captured, because this machine does not allow the shell to control app windows.

Pages: Doctor Overview, Diagnostics, Security, Reports, disconnected and welcome states; Deploy Applications, application detail, Provisioning Software and Operation, Monitoring, Logs, Files (read-only and read/write), Tunnels, Terminal, Assistant panel, Add server, welcome, collapsed sidebar and quick switcher; generated app Overview, Applications, Provisioning and welcome.

Defects fixed (CSS and text only):

| Defect | Fix |
|---|---|
| Status labels (icon and text) sat about 2 px above the rest of a table row | `Status` aligns to the middle of the line (`packages/ui/src/status.tsx`) |
| Generated apps showed a placeholder circle instead of page icons for every module except the audit pages | Each module page has a default icon, matching Doctor and Deploy (`modules/*/ui/index.ts`) |
| Host key fingerprints broke in the middle of the hash in the page header and the disconnected state | They wrap at the space first and break only if they still do not fit |
| Log lines broke in the middle of words | Lines wrap at word boundaries (`modules/linux-logs/ui/LogsPage.tsx`) |
| At the minimum window size, badges wrapped inside their border, and the "unusable name" badge squeezed the file name to one character per line | Badges do not wrap; in Files the badge moves under the name and sizes stay on one line |
| Domains and release ids in the Applications list broke mid-token | They stay whole |
| Reports and Services used the symbol "∪" ("loaded ∪ installed") | Plain words: "loaded or installed" (UI text and the HTML report label) |

Open, not changed (would need layout work):

- At 900 x 600 the Tunnels table is wider than the window. Start, Stop and Delete need a horizontal scroll.
- Generated apps list provisioning pages flat, so "Software" appears both under Audit and as a provisioning page (the documented flat-navigation limitation).

Branding: Doctor, Deploy and the starter template use the same placeholder icon (a plain dark circle), so the two apps cannot be told apart in the Dock or Finder. Bundle names, identifiers, window titles and version 0.1.0 are correct in both `Info.plist` files.

## Not done yet

- The native windows of the release builds, checked while the user operates them.
- Screenshots captured from release builds while the user operates the apps.
- Live checks of the release blockers in `docs/known-limitations.md`.
- Release dry run and the downloaded-build check on a clean macOS user.
