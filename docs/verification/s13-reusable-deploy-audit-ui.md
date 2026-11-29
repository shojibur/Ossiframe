# S13 Reusable Deploy and Audit UI: verification

Status: **Implemented.** Generated apps with `linux-audit` and `app-deploy` were checked end to end from a local checkout and from a published revision on 2026-11-29 (macOS Apple Silicon). They were built and tested. They were not run against a server.

## Unit and CI tests

- Full local test run: 803 passed, 0 failed. Drift tests check that Doctor has no `app_*` command and that its capability and `build.rs` list exactly the shared report, AI and logs commands.
- CI: [CI #23](https://github.com/shojibur/Ossiframe/actions/runs/46254322388) on `f1e40e4` failed at `cargo test`. [CI #24](https://github.com/shojibur/Ossiframe/actions/runs/46260973450) on `e69052c` and [CI #25](https://github.com/shojibur/Ossiframe/actions/runs/46261996232) on `ff0b949` passed.

## Local checkout (`--ossiframe-local`)

After each step the script ran `pnpm install`, `tsc`, `vite build`, `cargo check` and the app's tests (2 passed each time).

| Step | Result |
|---|---|
| `new --preset audit` | Modules linux-audit, linux-inventory, linux-logs, linux-monitoring. Capability: 2 `audit_*`, 0 `app_*`; no app-deploy setup |
| `add app-deploy` without `--enable-app-deploy` | Refused: "'app-deploy' creates, deploys and removes applications on servers and is off by default; pass --enable-app-deploy (with --enable-provisioning)…" |
| `add app-deploy --enable-provisioning --enable-app-deploy` | Capability: 14 `app_*`, 2 `audit_*`; setup `ossiframe_mod_app_deploy::commands::setup`; record `"schema": 2` |
| `remove app-deploy` | 0 `app_*`, 2 `audit_*`; no setup; record `"provisioning": false` |
| `remove linux-audit` | 0 `audit_*` |
| `new` with app-deploy | Modules app-deploy, linux-inventory, ubuntu-provisioning; 14 `app_*`, 0 `audit_*` |
| End state | No lock or staging directory left |

## Published revision (Git-pinned)

Source: a fresh clone of published revision `ff0b9494887693bf284f5031d0e516d436433557` (0 dirty files). After each step: `pnpm install`, `tsc`, `vite build`, `cargo check` and the app's tests (2 passed).

| Step | Result |
|---|---|
| `new --preset audit` | 2 `audit_*` commands, 0 `app_*`; 6 Git-pinned dependencies, 0 absolute-path dependencies; build passed |
| `add app-deploy --enable-provisioning --enable-app-deploy` | 14 `app_*` commands; 8 Git-pinned dependencies; build passed |
| `remove app-deploy` | No `app_deploy` or `allow-app-` in `lib.rs`, `capabilities/main.json`, `Cargo.toml` or `build.rs`; build passed |
| `new-module acme-disk` | The module's `ossiframe-core` dependency is pinned to the same revision; build passed; module test passed (1) |
| Command from a dirty checkout | Refused: "the Ossiframe checkout has uncommitted changes; commit or stash them, so the templates match the project's pinned revision" |
| End state | No lock or staging directory left |

## UI check

Screenshots of Doctor, Deploy and the generated apps were taken in a browser with mocked IPC responses. They showed one Overview entry in a generated audit app and the audit and application pages in place. They are not published.

## Not recorded

- The moved audit and application pages in a generated app connected to a real server.
- Known limitation: the generated app's provisioning navigation is flat. Deploy's grouped Provisioning entry is Deploy's own composition.
