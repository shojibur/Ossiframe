# Implementation Plan: Developer Experience and Module Management (S12)
## Overview
The record first, then discovery and presets, then add and remove, scaffolding and interactive mode, then docs and checks. Generator code only (`tools/ossiframe-cli`, `templates/starter`, docs). Plain unit tests.
## Tasks
- [x] 1. Project record
  - `ossiframe.json` (schema 1) written by `new`, with Managed file and module folder hashes; read and validate it; check the rev (Local_Mode excepted).
  - Add `serde`, `serde_json` and `sha2` to the CLI crate; all are already in `Cargo.lock`.
  - _Requirements: 4.1, 4.2_
- [x] 2. Discovery and presets
  - `list` and `list --json` from the catalog.
  - `--preset` expansion; errors name the missing Opt-in flags.
  - `--dry-run` on `new`.
  - _Requirements: 1.1, 1.2, 2.1, 2.2, 3.1_
- [x] 3. `add` and `remove`
  - Re-render Managed files from the updated record, with the hash check before any write and `.ossiframe-new` proposals.
  - Copy or delete module UI folders (tree hash checked).
  - Dependency and Opt-in handling; `--dry-run`.
  - Tests: re-render equals fresh `new`; edited file refused; dependency refusal; flag cleared and commands gone.
  - _Requirements: 5.1, 5.2, 5.3, 5.4, 2.2_
- [x] 4. `new-module`
  - Generalize the example-module render path to local modules.
  - Scaffold from `examples/custom-module`, with id validation; registration through the record; `--dry-run`.
  - _Requirements: 6.1, 6.2_
- [x] 5. `new --interactive`
  - Prompts over an injected reader, opt-in confirmations, the printed equivalent command, and the TTY check.
  - Tests with scripted input.
  - _Requirements: 3.2, 3.3_
- [x] 6. Docs and checks
  - Developer guide: commands, presets, the record, the refusal rules, and running from a checkout; standalone distribution deferred.
  - Required checks.
  - End to end outside the repository: `new --preset observe`, then `add ssh-tunnel --enable-tunnels`, then `remove ssh-tunnel`, then `new-module`, building after each step; and the hand-edit refusal.
  - _Requirements: 7.1, 8.1, 8.2_
## Notes
- No live server checks; live verification of S04, S05, S07, S08, S10 and S11 stays pending.
- Do not commit, push or publish without explicit user approval.
