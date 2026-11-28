# Implementation Plan: Shared Infrastructure Tools (S08)

## Overview

Steering exception first (it blocks the terminal tasks only), then monitoring, logs and terminal, which are independent and can be built in parallel, then app and generator wiring and checks. Plain unit tests only for the high-risk parts.

## Tasks

- [ ] 0. Steering exception for the terminal
  - After user approval: ADR-0008 "Interactive terminal" and the two matching sentences in `.kiro/steering/engineering.md`, as worded in the design.
  - _Requirements: 6.1, 6.2, 6.3_

- [ ] 1. `linux-monitoring`
  - [ ] 1.1 Operations `sample` and `processes`, with parsers for `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`, `/proc/diskstats` (real disks only), `/proc/net/dev` (no `lo`), `/proc/uptime`, `df` and `ps`. Bounded output; unprivileged.
    - Unit tests: each parser with real-shaped input and garbage; disk and interface filtering.
    - _Requirements: 2.1, 7.1_
  - [ ] 1.2 `MetricChart` in `@ossiframe/ui` and the Monitoring page: rate maths with counter-reset gaps, approximate process CPU, interval, pause, skipped ticks, 300-sample history, stop when hidden, unmounted or disconnected.
    - Unit tests (TypeScript only if a test runner already exists; otherwise keep rate maths in Rust or plain functions checked by typecheck).
    - _Requirements: 1.2, 1.3, 2.2, 2.3, 2.4, 2.5_

- [ ] 2. `linux-logs`
  - [ ] 2.1 Operations `journal` and `file`, reusing `parse_unit` and log line parsing from `linux-inventory`. Cursor and offset tail, rotation, bounds, permission messages.
    - Unit tests: hostile arguments run nothing; cursor and offset handling; rotation; permission-denied message.
    - _Requirements: 3.1, 3.2, 3.3, 3.5_
  - [ ] 2.2 `logs_save` (feature `tauri`): backend save dialog, plain text, bounded size.
    - _Requirements: 3.4_
  - [ ] 2.3 Logs page: sources, filters, search, tail, pause, filter, copy, export, plain-text rendering, "Analyze with AI" through `AssistButton`.
    - _Requirements: 1.2, 3.4, 3.6, 4.1_
  - [ ] 2.4 Copilot `logs` context: typed lines with caps, refused without log consent, masked and redacted.
    - Unit tests: refused without log consent; caps; masking applied.
    - _Requirements: 4.2_

- [ ] 3. `ssh-terminal`
  - [ ] 3.1 `ossiframe-ssh` `open_shell` (PTY, shell, write, resize, close, output stream) and `Connection::open_shell` in `ossiframe-desktop`. Check the russh 0.65 channel API first.
    - _Requirements: 5.1, 6.1_
  - [ ] 3.2 Session manager and Tauri commands (feature `tauri`): open with an output `Channel`, write, resize, close, list; limits; close all on disconnect and removal; no logging of terminal data.
    - Unit tests: write and resize bounds; session limits; sessions closed on disconnect; `ToolSet` rejects `ssh-terminal`.
    - _Requirements: 5.4, 5.5, 6.2_
  - [ ] 3.3 Terminal page: xterm.js with fit addon, tabs, full screen, copy and paste, multi-line paste confirmation, the review notice and the running-operation notice.
    - _Requirements: 5.2, 5.3, 5.6_

- [ ] 4. Apps, generator and checks
  - Doctor: register monitoring and logs. Deploy: register all three and add `tauri-plugin-dialog`. Drift tests: Doctor has no `terminal_*` and no `ssh-terminal`; Deploy's three command lists match.
  - Generator: catalog entries; `--enable-terminal` gating like `--enable-provisioning`. CI generated-projects job builds an app with all three.
  - Docs: developer guide module catalog, security (terminal), known limitations. Existing checks pass.
  - _Requirements: 6.3, 7.2, 7.3, 7.4_

- [ ] 5. Live verification (by the user)
  - [ ] 5.1 STOP: ask the user to run the checks in Requirement 8 through the apps.
  - [ ] 5.2 Record the results in `docs/verification/s08-shared-infrastructure-tools.md`.
    - _Requirements: 8.1_

## Notes

- Tasks 1, 2 and 3.1 to 3.2 are independent and can run in parallel. Task 3.3 and the terminal parts of task 4 wait for task 0.
- Do not commit, push or publish without explicit user approval.
