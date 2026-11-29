# Implementation Plan: Reusable Application Deployment and Audit UI (S13)
## Overview
Moves first, each one keeping Doctor or Deploy unchanged, then the generator, then checks. Tasks 1 and 2 are independent.
## Tasks
- [ ] 1. Audit UI and reports into `linux-audit`
  - Move the audit UI files and the report commands (renamed, behind `tauri`) with their tests.
  - Doctor composes the module.
  - Update Doctor's drift tests.
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 3.1, 3.2_
- [ ] 2. Deploy commands into `app-deploy`
  - Move `apps/deploy/src-tauri/src/apps/` behind `tauri`, with its tests.
  - Add the manifest dependency on `ubuntu-provisioning`.
  - Deploy calls `ossiframe_mod_app_deploy::commands::setup`; its lists are unchanged.
  - _Requirements: 2.1, 2.2, 3.1_
- [ ] 3. Generator
  - `linux-audit` UI and commands.
  - The `app-deploy` entry with `--enable-app-deploy` and `check_app_deploy`, plus the setup, handler, permission and `build.rs` tokens and drift tests.
  - Record schema 2 with schema 1 read support.
  - `add` and `remove` tests for both modules.
  - _Requirements: 2.3, 4.1, 4.2, 4.3_
- [ ] 4. Checks and review
  - Required checks.
  - Doctor and Deploy screenshots compared with S09.
  - Standalone generated apps (`--preset audit`, and `app-deploy` with both flags) in Local_Mode; Git-pinned after publication.
  - Docs.
  - STOP for review.
  - _Requirements: 3.3, 5.1, 5.2, 5.3_
## Notes
- No server behavior changes; S05 live verification stays pending and covers the moved commands.
- Do not commit, push or publish without explicit user approval.
