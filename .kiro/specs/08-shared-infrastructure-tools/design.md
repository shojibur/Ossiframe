# Design Document: Shared Infrastructure Tools (S08)

## Overview

Three optional, reusable modules:

| Module | What | Apps |
|---|---|---|
| `linux-monitoring` | Live CPU, memory, swap, disk usage, disk I/O, network throughput, load average and top processes, with charts | Doctor, Deploy, generated apps |
| `linux-logs` | Journal, NGINX and supported service logs: search, filter, live tail, pause, copy, export, optional AI analysis | Doctor, Deploy, generated apps |
| `ssh-terminal` | Interactive SSH terminal (xterm.js): PTY, resize, tabs, full screen, copy and paste | Deploy and generated apps that opt in. Never Doctor |

All three are agentless and local-first. Nothing is installed on the server. Monitoring and logs sample with short read-only commands only while their page is open and not paused. There is no background service, no external monitoring system, and no metrics database; history stays in memory.

Out of scope: filesystem browsing and SFTP (a future spec), alerts, saved metrics, log retention, terminal recording, and AI access to the terminal.

## What exists and is reused

- `dispatch::run_operation` with the `ReadOnly` executor for every monitoring and log read.
- The per-server operation lock in `ServerService::with_connection`, which serializes operations. Samples must therefore be short: one call per tick, a few seconds timeout, and a tick is skipped if the previous one is still running. Monitoring and logs never hold a long-running stream.
- S07 code in `linux-inventory/src/diagnostics.rs`: unit-name and line-count validation and log line parsing. The existing `service-logs` and `nginx-error-log` operations stay as they are for the copilot.
- S07 `ai-assistant`: consent, the separate log consent, redaction, masking and `AssistButton`.
- Doctor's report export pattern: the backend opens the save dialog (`tauri-plugin-dialog`), and the frontend never supplies a path.
- The existing SSH connection, authentication and pinned host key in `ossiframe-ssh`. The terminal opens a new channel on that connection.
- The generator's opt-in flag pattern from `--enable-provisioning`.

## Decisions

| Decision | Choice | Why | Rejected |
|---|---|---|---|
| Monitoring sampling | Operation `sample` (no arguments): one `cat` of `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`, `/proc/diskstats`, `/proc/net/dev` and `/proc/uptime` (structured argv, no shell), plus `df -P -B1` with pseudo filesystems excluded. Returns raw counters. Operation `processes` (no arguments): `ps -eo pid,user,times,rss,comm --no-headers`, at most 500 lines, top 15 returned | Two cheap commands per tick; everything readable unprivileged | An agent; `top -b` (first iteration is since boot); `/proc/<pid>/stat` per process (needs a shell glob) |
| Rates | The frontend computes CPU %, disk read/write bytes per second and network bytes per second from counter deltas between two samples, using the server's uptime as the clock. A counter reset (reboot, wrap) shows a gap, not a spike. Process CPU % comes from cumulative CPU-seconds deltas and is labelled approximate | Simple; no state on the backend | Backend sampling loop |
| Cadence and history | Interval 2, 5 (default), 10 or 30 s; processes every third tick while their panel is open. Pause and resume. History: the last 300 samples per server, in memory, cleared on disconnect. Sampling stops when the page unmounts, the window is hidden, or the server disconnects | Bounded; no background requests | Persisted metrics |
| Charts | Small SVG line and area charts added to `@ossiframe/ui` (`MetricChart`), no chart library | Few series, no new dependency; the design system work after S08 can restyle them | Chart libraries |
| Log sources | `linux-logs` operation `journal { unit?, priority?, since?, grep?, lines, cursor? }`: `journalctl -o short-iso --show-cursor --no-pager` with `--unit`, `-p 0..7`, `--since` from a fixed list (15 min, 1 h, 6 h, 24 h, 7 days), `--grep` (case-insensitive, at most 200 characters, no newline or NUL), `-n` 1 to 1,000 and `--after-cursor` for tail. Operation `file { source, lines, offset? }` for a fixed list of sources: `nginx-access` and `nginx-error` (`/var/log/nginx/`), `php-fpm` (`/var/log/php8.3-fpm.log`), `mysql-error` (`/var/log/mysql/error.log`). No arbitrary paths. Unit validation reuses `parse_unit` | Covers the services Ossiframe installs; typed arguments only | Arbitrary file paths; root reads |
| Permissions | All reads unprivileged. A source the user cannot read shows "not readable by <user>" with a hint (for example the `adm` group), never `sudo`. Whether the `ubuntu` user can read each source is verified live | Doctor stays read-only; no privilege escalation | `sudo` reads |
| Live tail | Polling: journal by cursor, files by byte offset (`stat -c %s`, then `tail -c +<offset+1>`, at most 256 KiB per tick). A shrunk file (rotation) restarts at the end. Interval 2 s while tailing; pause stops polling. Buffer: the last 5,000 lines in memory | Works with the per-server lock and the existing executor | A long-running `journalctl -f` stream |
| Search and filter | Server side: unit, priority, time range and `--grep` for the journal. Client side: a text filter over the loaded lines. Lines render as plain text | Simple; no HTML injection | Client-side regex over the whole log |
| Copy and export | Copy the selected or visible lines to the clipboard. Export the loaded lines as a `.log` text file through a backend save dialog (`logs_save`, reusing Doctor's dialog pattern) | The frontend never supplies a file path | Frontend file writes |
| AI analysis of logs | An "Analyze with AI" button on the log view sends a new copilot context `logs { source, lines }`: the selected or visible lines, at most 500 lines and 32 KiB. The backend refuses it unless consent includes the separate log choice, then masks and redacts it as other log data | Reuses S07 consent, masking, redaction and limits; user-triggered | Automatic analysis; sending whole logs |
| Terminal transport | A PTY channel on the existing SSH connection. `ossiframe-ssh` gains `open_shell(cols, rows)` (`request_pty` with `xterm-256color`, then `request_shell`) returning a handle with write, resize and close, and an output stream. The desktop `Connection` trait gains `open_shell`, which returns "not supported" by default. Check the russh 0.65 channel API at implementation time | SSH stays inside `ossiframe-ssh`; reuses authentication and the pinned host key; does not take the per-server operation lock | A second SSH connection; a local `ssh` process |
| Terminal IPC | `terminal_open(serverId, cols, rows, onOutput: Channel)` returns a session id. Also `terminal_write(sessionId, data)` (at most 64 KiB per call), `terminal_resize(sessionId, cols, rows)` (bounded), `terminal_close(sessionId)` and `terminal_list(serverId)`. Output streams through a Tauri `Channel` | Streams output efficiently; the write, resize and close commands are as narrow as a terminal allows | Polling for output |
| Terminal limits | At most 4 sessions per server and 8 in total. All sessions close on disconnect or server removal. Scrollback of 5,000 lines in xterm. No auto-reconnect | Bounded resources | Unlimited sessions |
| Terminal safety | A notice on open: commands run directly on the server as the SSH user and Ossiframe does not review them. A pasted text with a line break needs confirmation. A notice when the server has a running or unresolved Ossiframe operation. Terminal input and output are never logged, stored, or sent anywhere else | The user types arbitrary commands; prevent accidents and leaks | A command allowlist (a terminal can't be one) |
| AI and the terminal | The terminal registers no operations, so the copilot's tool allowlist cannot reference it. The copilot has no access to terminal state, and there is no "send to terminal" button. A test asserts that `ToolSet` rejects the module | Keep AI read-only | Letting AI type or read the terminal |
| Doctor boundary | Doctor never depends on `ssh-terminal` and registers no `terminal_*` command. Drift tests assert this, plus the existing no-mutation checks | Doctor's read-only guarantee | — |
| Generator | `linux-monitoring` and `linux-logs` are normal catalog modules (`linux-logs` depends on `linux-inventory`). `ssh-terminal` needs `--enable-terminal`, like `--enable-provisioning`; the flag is refused without the module and the module without the flag | An interactive shell is an explicit opt-in | Terminal on by default |
| Dependencies | npm: `@xterm/xterm` 6.x and `@xterm/addon-fit` (both MIT; versions checked at implementation time). Rust: none new. `tauri-plugin-dialog` (already used by Doctor) is added to Deploy for log export | Only what the terminal needs | Chart and terminal-wrapper libraries |

## Steering exception (needs approval)

The terminal is a generic shell by design, which conflicts with two binding rules:
- `.kiro/steering/engineering.md`, Security: "Frontend IPC exposes typed, intent-level commands only. No generic shell or file access."
- `.kiro/steering/engineering.md`, Architecture: "All remote commands go through the Core executor using a structured command."

Proposed: ADR-0008 "Interactive terminal", and the steering text updated to say: the only generic shell is the opt-in `ssh-terminal` module, a PTY channel inside `ossiframe-ssh`, driven by the user's keystrokes only. It is never available to modules, the operation engine, the copilot, or Doctor. All other remote execution stays structured.

## Components

- `modules/linux-monitoring`: operations `sample` and `processes`, parsers, UI `Monitoring` tab (charts, interval, pause, processes table).
- `modules/linux-logs`: operations `journal` and `file`, the `logs_save` command (feature `tauri`), UI `Logs` tab (source picker, filters, search, tail, pause, copy, export, Analyze with AI).
- `modules/ssh-terminal`: Tauri commands behind feature `tauri`, a session manager, UI `Terminal` tab (tabs, full screen, fit on resize, copy and paste with multi-line confirmation).
- `crates/ossiframe-ssh`: `open_shell`. `crates/ossiframe-desktop`: `Connection::open_shell`.
- `packages/ui`: `MetricChart`.
- `modules/ai-assistant`: context kind `logs`.
- Apps: Doctor registers monitoring and logs; Deploy registers all three. Generator catalog entries and the `--enable-terminal` flag. CI's generated-projects job builds an app with all three.

## Verification

- Unit tests: monitoring parsers for each `/proc` file and `df`, rate maths with counter reset, process delta; log argument validation (hostile unit, `grep` text, `since`, source and offset), cursor and offset tail, rotation; terminal write and resize bounds, session limits, sessions closed on disconnect; copilot `logs` context refused without log consent; Doctor drift tests (no `terminal_*`, no `ssh-terminal` dependency); `ToolSet` rejects `ssh-terminal`.
- Live, by the user through the apps: monitoring on the Doctor server and the Deploy server (values against `top`/`free`/`df` on the server), logs per source including permission messages, tail and export, and the terminal on the Deploy server (PTY, resize, tabs, paste confirmation, disconnect). Recorded in `docs/verification/s08-shared-infrastructure-tools.md`.
