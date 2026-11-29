# S08 Shared Infrastructure Tools: verification

Status: **Not verified** live. Monitoring, logs and the terminal are release blockers for v0.1.0 (`docs/known-limitations.md`).

## What was checked

- Unit tests at revision `ff0b949`:
  - `modules/linux-monitoring`: 17 (parsing of `/proc`, `df` and process output; unprivileged commands with short timeouts). The chart rate maths is frontend code without unit tests.
  - `modules/linux-logs`: 28 (file tail, rotation and truncation, journal cursors, hostile arguments, permission denied shown as unavailable, export file name and size limit).
  - `ossiframe-desktop` terminal manager: 14. `ossiframe-ssh` shell transport: 2.
- Drift tests: Doctor has no terminal command, module or feature. Deploy's handler, `build.rs` and capability lists match for the terminal, logs and shared commands.
- CI: [CI #12](https://github.com/shojibur/Ossiframe/actions/runs/46156163597) on `cfd5d5a` and [CI #13](https://github.com/shojibur/Ossiframe/actions/runs/46158950928) on `68272b1` passed.

## Not recorded

- Monitoring values compared with the server's own tools.
- Each log source, including permission messages, tail and export.
- The terminal on the Deploy server.
