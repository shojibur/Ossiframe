# S14 Documentation and Release Readiness: verification

Status: **In progress.** This file records the documentation checks. The visual review, screenshots, live blocker checks and the release dry run are not done yet.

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

## Not done yet

- Visual consistency review on release builds of Doctor, Deploy and a generated app.
- Screenshots captured from release builds while the user operates the apps.
- Live checks of the release blockers in `docs/known-limitations.md`.
- Release dry run and the downloaded-build check on a clean macOS user.
