# Requirements Document

## Introduction

S08 adds three optional modules: `linux-monitoring`, `linux-logs` and `ssh-terminal`. Monitoring and logs are read-only and available in Doctor, Deploy and generated apps. The terminal is an opt-in interactive shell for Deploy and generated apps, never Doctor. These requirements are derived from `design.md`.

## Glossary

- **Sample**: one read of the server's counters by `linux-monitoring`.
- **Log_Source**: the journal, or one of the fixed files `nginx-access`, `nginx-error`, `php-fpm`, `mysql-error`.
- **Terminal_Session**: one PTY channel on an existing SSH connection.
- **Active page**: a Monitoring or Logs page that is mounted, visible, not paused, and whose server is connected.

## Requirements

### Requirement 1: Agentless and local-first

1. THE modules SHALL install nothing on the server and SHALL need no external service or database.
2. Monitoring and log reads SHALL run only while their page is active, and SHALL stop when it is paused, hidden, unmounted or disconnected.
3. History, log buffers and terminal scrollback SHALL be kept in memory only.

### Requirement 2: Monitoring

1. THE Monitoring page SHALL show CPU %, memory and swap use, disk use per filesystem, disk read and write throughput, network receive and transmit throughput, load average and top processes.
2. THE user SHALL be able to choose an interval of 2, 5, 10 or 30 seconds and to pause and resume.
3. Rates SHALL be computed from counter deltas, and a counter reset SHALL show a gap instead of a spike. Process CPU % SHALL be labelled approximate.
4. History SHALL be limited to the last 300 samples per server and SHALL be cleared on disconnect.
5. A tick SHALL be skipped while the previous read is still running.

### Requirement 3: Logs

1. THE Logs page SHALL read the journal (filtered by unit, priority, time range and search text) and each supported Log_Source, with at most 1,000 lines per read.
2. Arguments SHALL be validated: unit names as in S07, priority 0 to 7, time range from a fixed list, search text at most 200 characters without newline or NUL, sources from the fixed list, no arbitrary paths.
3. Live tail SHALL poll every 2 seconds using the journal cursor or the file offset, SHALL handle file rotation, and SHALL keep at most 5,000 lines.
4. THE user SHALL be able to pause and resume, filter loaded lines, copy lines, and export loaded lines to a text file chosen in a save dialog opened by the backend.
5. A source the user cannot read SHALL show a clear message and SHALL NOT be read with elevated privileges.
6. Lines SHALL render as plain text.

### Requirement 4: AI analysis of logs

1. "Analyze with AI" on the Logs page SHALL send only the selected or visible lines (at most 500 lines and 32 KiB) as a `logs` context, only when the user clicks.
2. THE backend SHALL refuse the `logs` context unless consent for that server and provider includes logs, and SHALL mask and redact the lines as other log data.

### Requirement 5: Terminal

1. THE terminal SHALL open a PTY shell on the server's existing SSH connection, reusing its authentication and pinned host key.
2. It SHALL support resizing, multiple tabs, full screen, and copy and paste.
3. Pasting text with a line break SHALL require confirmation.
4. Each write SHALL be at most 64 KiB; sessions SHALL be limited to 4 per server and 8 in total; all sessions SHALL close on disconnect or server removal.
5. Terminal input and output SHALL never be logged, stored, or sent to the copilot or any other component.
6. THE terminal SHALL show that commands run directly as the SSH user without review, and SHALL show a notice when an Ossiframe operation is running or unresolved on that server.

### Requirement 6: Separation

1. Terminal sessions SHALL NOT use the structured operation engine or the per-server operation lock.
2. THE copilot SHALL have no access to terminal sessions, and its tool allowlist SHALL reject `ssh-terminal`.
3. Doctor SHALL NOT depend on `ssh-terminal` and SHALL register no `terminal_*` command; it SHALL still expose no mutating command.

### Requirement 7: Reuse and generator

1. Monitoring and logs reads SHALL run through `run_operation` and the `ReadOnly` executor.
2. THE generator SHALL offer `linux-monitoring` and `linux-logs`, and SHALL offer `ssh-terminal` only with `--enable-terminal`.
3. Generated apps with these modules SHALL build in standalone mode.
4. No new Rust dependency SHALL be added; the only new npm dependencies SHALL be `@xterm/xterm` and `@xterm/addon-fit`.

### Requirement 8: Verification

1. Live checks by the user SHALL cover monitoring values against the server's own tools, each log source including permission messages, tail and export, and the terminal on the Deploy server, recorded in `docs/verification/s08-shared-infrastructure-tools.md`.
