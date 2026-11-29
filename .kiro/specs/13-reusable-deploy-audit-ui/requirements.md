# Requirements Document
## Introduction
S13 moves Doctor's audit UI and report export into `linux-audit`, and Deploy's application deployment commands into `app-deploy`. Doctor, Deploy and generated apps then compose the same modules. These requirements are derived from `design.md`.
## Requirements
### Requirement 1: Reusable audit UI
1. `linux-audit` SHALL provide the audit pages (Overview, Diagnostics, Security, Network, Services, Software, Reports) and the scan store as module UI, exporting `moduleUis` with unchanged page ids.
2. Report building and export SHALL be `linux-audit` commands behind its `tauri` feature, with the save dialog opened from Rust and no `dialog:` permission.
3. The audit pages SHALL work without `ai-assistant`, showing no AI actions when it is absent.
4. `linux-audit` SHALL stay read-only and SHALL need no opt-in flag.
### Requirement 2: Reusable application deployment
1. The 14 `app_*` commands, their DTOs, the application provisioner, the event sink and setup SHALL live in `app-deploy` behind a `tauri` feature, with their tests.
2. `app-deploy` SHALL declare its dependency on `ubuntu-provisioning` and SHALL use the shared provisioning engine and claim registry.
3. A generated app SHALL get `app-deploy` only with `--enable-app-deploy` and `--enable-provisioning`. Each flag SHALL be refused without its module.
### Requirement 3: Apps unchanged for users
1. Doctor and Deploy SHALL keep their pages, behavior, safety disclosures and capabilities. The only exception is the renamed report commands in Doctor.
2. Doctor SHALL still register no mutating, provisioning, application, file, tunnel or terminal command; its drift tests SHALL check this.
3. No new dependency SHALL be added.
### Requirement 4: Generator and project record
1. The generator SHALL copy the audit and deploy UIs, render the module commands and setup, and keep command lists equal to the modules' lists by tests.
2. The project record SHALL gain the `appDeploy` opt-in (schema 2) and SHALL read schema 1 records.
3. `add` and `remove` SHALL work for both modules.
### Requirement 5: Verification
1. Unit and drift tests SHALL cover the moved code, command names, gating, rendering and record migration.
2. Doctor and Deploy screenshots SHALL match the S09 screens.
3. Generated apps with `--preset audit` and with `app-deploy` SHALL build standalone in Local_Mode, and Git-pinned once published.
