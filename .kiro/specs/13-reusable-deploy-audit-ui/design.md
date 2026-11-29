# Design Document: Reusable Application Deployment and Audit UI (S13)
## Overview
Today the two largest product features are owned by their apps:
- **Audit UI:** Doctor's audit UI and its report commands live in `apps/doctor/`. The generator's `linux-audit` has no UI, so a generated app gets the scan operations but no pages and no report export.
- **Application deployment:** the S05 `app_*` Tauri commands, their DTOs, the application-aware provisioner, the plan store glue and the operation event sink live in `apps/deploy/src-tauri/src/apps/`. The `app-deploy` module holds only the logic and the UI, and the generator does not offer it.

S13 moves both into their modules, so Doctor, Deploy and generated apps compose the same code. Behavior, safety disclosures and capabilities stay the same. Nothing new is added on the server side.

| Module | Moves in | Apps after S13 |
|---|---|---|
| `linux-audit` | Doctor's audit pages (Overview, Diagnostics, Security, Network, Services, Software, Reports), the scan store, report building and export | Doctor composes it; generated apps with `--modules linux-audit` |
| `app-deploy` | The `app_*` commands, DTOs, provisioner, events and setup | Deploy composes it; generated apps with `--enable-provisioning --enable-app-deploy` |
## What exists and is reused
- **Module UI contract:** a module UI folder may already export `moduleUis` (several pages) and `hooks`; the starter's `modules.ts` flattens them. Pages use the S09 `ModuleUi` fields `group`, `section`, `icon` and `offline`.
- **Optional AI:** `AssistButton` from `@ossiframe/ui` renders nothing without an `AssistProvider`, so the audit and deploy pages work without `ai-assistant`.
- **Scans:** the audit scan runs `linux-audit` operations through the generic `run_operation`. The only Doctor-specific Rust is `report_commands.rs` (`build_report`, `save_report`), which uses `tauri-plugin-dialog` from Rust like `logs_save`.
- **Deployment:** `apps::setup` calls `provisioning::setup_with` with the application-aware provisioner and event sink, then manages `Apps`. Generated provisioning apps call `provisioning::setup`; the renderer already has provisioning tokens.
- **Opt-in pattern:** flags, `check_*` functions, catalog fields and drift tests from S08 to S12. The S12 project record and `add`/`remove` work for any catalog module.
## Decisions
| Decision | Choice | Why | Rejected |
|---|---|---|---|
| Audit UI location | Move `audit-types`, `scan-store`, `FindingsView`, `OverviewPage`, `evidence-pages`, `ReportsPage`, `report-api` and `pages.tsx` to `modules/linux-audit/ui/`. The index exports `moduleUis` with the seven pages (ids unchanged) and `hooks`. Doctor's `modules.ts` imports them and keeps its own groups, icons and order | One copy of the audit UI; Doctor's navigation stays app-level | A second audit UI for generated apps |
| Report commands | Move into `linux-audit` behind a `tauri` feature, renamed `audit_build_report` and `audit_save_report`, with `COMMAND_NAMES`. The save dialog is opened from Rust; no `dialog:` permission | Module-owned commands get a module prefix like `tunnel_*` and `files_*`; generic names would collide | Keeping `build_report`/`save_report` (open question 1) |
| Audit opt-in | None. `linux-audit` stays read-only, so `--modules linux-audit` adds the pages and the two report commands. The generated app gets the dialog plugin as it does for logs and files | Read-only, like monitoring and logs | A flag |
| Deploy commands location | Move `apps/deploy/src-tauri/src/apps/{commands, dto, events, plans, provisioner}` and `mod.rs::setup` into `modules/app-deploy/src/commands/`, behind a `tauri` feature (`ossiframe-desktop/tauri`, `ossiframe-desktop/provisioning`). Exports: `commands::setup`, `APP_COMMAND_NAMES` and the 14 commands. Their tests move with them | The module owns its IPC like the S08 to S11 modules | Leaving Deploy as the only possible deploy app |
| Deploy module dependencies | The `app-deploy` manifest declares a dependency on `ubuntu-provisioning`, which is already true in practice (base stack and engine). The catalog marks `app-deploy` privileged, so `check_privileged` requires `--enable-provisioning` | Explicit dependency; root use is already gated | Hidden coupling |
| Deploy opt-in | A new `--enable-app-deploy` flag, required for `app-deploy` and refused without it, in addition to `--enable-provisioning` | App deployment adds Git access with deploy keys, environment secrets in the keychain, migrations and site removal: its own explicit opt-in, like terminal, files and tunnels | Covering it with `--enable-provisioning` only (open question 2) |
| Generated provisioning setup | When `app-deploy` is selected, the renderer emits `ossiframe_mod_app_deploy::commands::setup(app)?` in place of `provisioning::setup(app)?`, plus the 13 handlers, `build.rs` names and capability entries. A drift test keeps them equal to `APP_COMMAND_NAMES` | Same engine, application-aware provisioner, one claim registry | Two engines |
| AI `records` feature | Unchanged. `ai-assistant` with `records` is still enabled only in provisioning apps; "Diagnose failure" works when the copilot is present | — | — |
| Doctor and Deploy | Both become composition over the modules. Doctor keeps its exact capability except the two renamed report commands, and still has no mutating command. Its drift tests are updated for the names and still forbid `app_*`, `provision_*`, `files_*`, `tunnel_*` and `terminal_*`. Deploy's capability and handler lists are unchanged | Apps unchanged for users | — |
| Copies in generated apps | Module UI folders are copied as today, so a generated app gets `src/modules/linux-audit/` and `src/modules/app-deploy/`. The audit UI imports `linux-inventory`'s `info-store` by relative path; that path is rewritten to the copied location (`../linux-inventory/info-store`) | The existing copy model | A shared npm package for module UIs |
| Dependencies | None new | — | — |
## Components
- `modules/linux-audit`:
  - `ui/` (moved from Doctor);
  - `src/commands.rs` (feature `tauri`: `audit_build_report`, `audit_save_report`, `COMMAND_NAMES`), moved from `apps/doctor/src-tauri/src/report_commands.rs` with its tests.
- `modules/app-deploy/src/commands.rs` (the `app_*` commands, tests in `commands/tests.rs`) and `src/desktop/` (DTOs, events, plans, provisioner, `setup`): moved from `apps/deploy/src-tauri/src/apps/` with their tests. The manifest gains the `ubuntu-provisioning` dependency.
- **Apps:**
  - Doctor: imports, handlers, `build.rs`, capability and drift tests.
  - Deploy: imports and setup call; the lists stay the same.
- **Generator:**
  - `linux-audit` gets `ui_dir` and `tauri_feature`;
  - a new `app-deploy` catalog entry (privileged, `app_deploy` opt-in);
  - `--enable-app-deploy` and `check_app_deploy`;
  - the setup, handler, permission and `build.rs` tokens;
  - command-list drift tests;
  - presets unchanged (no preset includes `app-deploy`).
- **S12 record:** `optIns` gains `appDeploy`, the record schema becomes 2, and schema 1 records are read as `appDeploy: false`.
- **Docs:** developer guide, security notes, known limitations.
## Verification
- **Unit tests:**
  - the moved tests pass in their new crates;
  - the report command names and their drift tests;
  - Doctor drift tests (no mutating or opt-in commands; the two renamed report commands);
  - Deploy drift tests unchanged;
  - generator gating for `--enable-app-deploy` (refused without the module, the module refused without the flag, and `--enable-provisioning` still required);
  - rendered setup uses the app-deploy setup;
  - an S12 schema 1 record is read and written back as schema 2.
- **UI:** Doctor and Deploy screenshots (mock) match the S09 ones page for page, in light and dark. The audit pages work in a generated app without `ai-assistant`, with no AI buttons.
- **Standalone generated apps:**
  - `--preset audit` builds, shows the audit pages and has the two report commands;
  - `--modules app-deploy --enable-provisioning --enable-app-deploy` builds and has the 14 `app_*` commands;
  - `add` and `remove` of both work through the S12 record;
  - checked in Local_Mode, and Git-pinned after the change is published.
- **Live:** none new. S05 live verification of application deployment stays pending and also covers the module-owned commands.
## Review decisions
- S13 is approved. The report commands are `audit_build_report` and `audit_save_report`; `--enable-app-deploy` is kept alongside `--enable-provisioning`; Doctor keeps its combined Overview.
- Implementation notes: the combined Overview keeps the id `linux-inventory` and declares `replaces`, so generated apps show it in place of the inventory page; audit hooks handle only the assessment; `buildNav` refuses duplicate page ids. The report transport is in `@ossiframe/client` (`auditReportApi`). The generator rewrites `../../<id>/ui/` imports when it copies module UIs. Doctor and Deploy now list every module UI folder as a Tailwind `@source`.
## Questions answered at review
1. Rename the report commands to `audit_build_report` and `audit_save_report` (recommended), or keep Doctor's current names?
2. Should `app-deploy` have its own `--enable-app-deploy` flag (recommended), or is `--enable-provisioning` enough?
3. Should Doctor's Overview stay a single page combining inventory and audit summary in `linux-audit`, or split into an inventory page in `linux-inventory` and an audit summary page?
