# Design Document: SSH Tunneling (S11)
## Overview
One optional module, `ssh-tunnel`, adds local TCP port forwarding on a server's existing SSH connection. A tunnel listens on `127.0.0.1:<local port>` on this computer. Each accepted connection opens a `direct-tcpip` channel to `<remote host>:<remote port>`, as seen from the server. A typical use is reaching MySQL bound to the server's localhost.

| App | Tunnels |
|---|---|
| Deploy | Yes (included) |
| Generated apps | Only with `--enable-tunnels` |
| Doctor | No |

Out of scope:
- reverse forwarding (`tcpip-forward`);
- SOCKS or dynamic forwarding;
- listeners on anything other than loopback;
- automatic start or reconnection;
- a background daemon;
- UDP and Unix sockets.

Tunnels exist only while the app runs and the server is connected.
## What exists and is reused
- **Transport precedent:** the `terminal` and `sftp` pattern (ADR-0008, ADR-0009).
  - A cargo feature in `ossiframe-ssh` and `ossiframe-desktop`.
  - A channel opened on the existing `SshExecutor` handle, which reuses authentication and the pinned host key.
  - A `Connection` trait method that refuses by default.
  - `ServerService::close_channels`, so sessions close on disconnect, removal and host key change.
- **russh 0.65.4** (checked in the local registry source):
  - `Handle::channel_open_direct_tcpip(host, port, originator_address, originator_port)` opens the channel.
  - `Channel::into_stream()` gives an `AsyncRead + AsyncWrite` stream.
  - SSH window flow control applies to the stream.
- **Module contract:** zero operations, like `ssh-terminal` and `ssh-filesystem`, so the copilot's `ToolSet` cannot reach it.
- **Generator opt-in:** the `--enable-terminal` and `--enable-files` pattern.
- **S09 components:** `DataTable`, `Dialog`, `ConfirmDialog`, `Field`, `Input`, `Select`, `Status`, `Notice`, `Mono`, `EmptyState`, `DisconnectedState`, `IconButton` and `icons`.
## Decisions
| Decision | Choice | Why | Rejected |
|---|---|---|---|
| Transport | `ossiframe-ssh` feature `forward`: `SshExecutor::open_forward(host, port, originator_port)` returns a `ForwardStream` wrapper (`AsyncRead + AsyncWrite`) around `channel_open_direct_tcpip(..).into_stream()`. Opening times out after 15 s. Server refusals (for example `AllowTcpForwarding no`) map to a typed error | Reuses the connection; no russh type in public APIs; no new dependency | A local `ssh -L` process; a second connection |
| Manager | `ossiframe-desktop` feature `tunnels` (needs tokio `net` and `io-util`). A `Tunnels` manager owned by `ServerService` provides start, stop, status, and close on `close_channels`. It is a public Rust API, so a trusted app can start a tunnel from its own code without the module's UI or commands. It does not depend on the terminal, files, provisioning or AI features | Reusable building block | Logic inside the module's commands only |
| Module | `ossiframe-mod-ssh-tunnel`: zero operations; Tauri commands behind feature `tauri`; UI in `ui/` | Same shape as other opt-in modules | — |
| Listener | `tokio::net::TcpListener` bound to `127.0.0.1` only. The address is a constant, not a parameter: no IPC or Rust API accepts a bind address. IPv6 loopback is not offered | Loopback only, by construction | `0.0.0.0`, `::`, a configurable bind |
| Local port | 1024 to 65535 (no privileged ports). "Suggest a free port" binds `127.0.0.1:0`, reads the port and releases it; this is advisory and can race | Simple; no root | Ports below 1024 |
| Port conflicts | On save: refuse a second saved tunnel with the same local port on any server of this app. On start: if bind fails with `AddrInUse`, report "Port N is already in use on this computer". A tunnel already listening on the port in this app is reported by name | Clear, early feedback | Scanning ports |
| Remote destination | Host: validated with the existing `Hostname::parse` (IPv4 and IPv6 literals, or a hostname of at most 253 bytes). Remote IPv6 destinations are supported. Default `127.0.0.1`. Port 1 to 65535. The destination is resolved by the server's sshd, not locally | Typed values | Free text |
| Saved configurations | A table `tunnel_configs` (id, server_id with cascade delete, name, local_port UNIQUE, remote_host, remote_port, preset, created_at). The `tunnels` feature creates it through its own ordered migration list with its own version table (`tunnel_schema_version`), applied when the store opens and outside the shared migration list, so Doctor's database is unchanged. A later change appends a migration to that list. Holds no secrets. At most 32 per server | Persisted, minimal, Doctor untouched | A shared migration; JSON in `meta` |
| Start and stop | Only on the user's action, or a trusted app's explicit API call. Nothing starts on connect or app start. Stop signals the listener task, which stops accepting, aborts every pending open and active connection, waits for them, and drops the listener. `stop` returns only after that, so the port is released and no listener or connection outlives it | No daemon, no surprises | Auto-start |
| Connections | Each accepted socket reserves a connection slot first, then opens one forward channel. A pending open counts toward the limits. The two directions are copied separately with 16 KiB buffers and counted. When one side reaches EOF only the write side of the other is shut down (SSH EOF or TCP `shutdown(Write)`), so half-close is preserved; the connection ends when both directions have ended. Channel open failure closes that socket and records the error. There is no idle timeout (database clients keep idle connections) | Bounded memory per connection; SSH flow control applies | `copy_bidirectional` without live counters |
| Limits | Running tunnels: 8 per server, 16 total. Connections, pending opens included: 16 per tunnel, 64 total. Slots are reserved under one mutex. Extra sockets are accepted and closed at once, and counted as rejected | Bounded resources | Unlimited |
| Status and counters | Two separate states. Listener: stopped, listening or failed, which says only that the local port is open. Destination: untested until the first channel open, then reachable or refused (with the reason and time), updated by every open. The page never shows a tunnel as working only because it is listening. Also: open, pending, total and rejected connections, bytes sent and received, and a stop reason (user, disconnected, error). `tunnel_list(serverId)` returns saved tunnels with a status snapshot; the page polls it every second while visible. Counters reset on start | Simple; no streaming channel needed | Event channel per tunnel |
| Disconnect cleanup | `close_channels` (disconnect, connection lost, server removal, host key change) stops every tunnel of that server, with reason "disconnected". No restart. App exit ends listeners with the process | Steering: no automatic reconnection | Reconnect loops |
| Presets | MySQL 3306, PostgreSQL 5432, Redis 6379, HTTP 80, HTTPS 443, and Custom. Each preset fills the remote port and suggests a local port (13306, 15432, 16379, 18080, 18443). Presets are UI data only | Convenience; no backend logic | Service detection on the server |
| Endpoint copy | Copies `127.0.0.1:<port>` to the clipboard on the user's click | User action only | — |
| Safety notice | The page shows: "While a tunnel runs, any program on this computer can connect to its local port and reach the destination through the server." | Loopback is not authentication | — |
| Operations | Tunnels do not mutate the server, so they take no `ServerActivity` claim and do not block operations | Not needed | — |
| Privacy | Forwarded data is never logged, stored or inspected. Only byte counts are kept | Steering | — |
| AI | Zero operations, no copilot context, no AI action on the page. `ToolSet` rejects the module (test) | Requirement | — |
| Doctor | Does not depend on the module or the `forward`/`tunnels` features and registers no `tunnel_*` command. Drift tests and a CI guard check this | Doctor unchanged | — |
| Dependencies | None new. Rust: tokio features `net` and `io-util` on `ossiframe-desktop` (tokio is already a dependency). npm: none | — | — |
## Steering
Local forwarding opens SSH channels inside `ossiframe-ssh`. It runs no remote command and gives no shell or file access, so it does not conflict with the Core-executor rule or the IPC rule. ADR-0010 "SSH tunneling" (approved) records the boundaries: IPv4 loopback only, local forwarding only, user-started, no reconnection, never Doctor. It also records that forwarding is not a read-only capability: a database or admin client used through a tunnel can change the remote service. No steering text changes.
## Components
- `crates/ossiframe-ssh/src/forward.rs` (feature `forward`): `open_forward` and `ForwardStream`.
- `crates/ossiframe-desktop/src/tunnels.rs` (feature `tunnels`): `Connection::open_forward`, which refuses by default; the `Tunnels` manager; validation types; and the `tunnel_configs` store functions.
- `modules/ssh-tunnel`:
  - the module (zero operations);
  - commands (feature `tauri`): `tunnel_list` (saved tunnels with their status), `tunnel_save`, `tunnel_delete`, `tunnel_start`, `tunnel_stop` and `tunnel_suggest_port`;
  - `COMMAND_NAMES`;
  - UI in `ui/`.
- **Deploy:** registration, commands, `build.rs`, capability, a "Tunnels" sidebar entry, and drift tests.
- **Doctor:** drift tests only. **CI:** a Doctor guard.
- **Generator:** a catalog entry and `--enable-tunnels`.
- **Docs:** security section, module catalog, known limitations, and `docs/verification/s11-ssh-tunnel.md` (during live verification).
## UI
- **Page:** "Tunnels" (icon `Cable`), not `offline`. It shows `DisconnectedState` when disconnected, and the saved list stays visible read-only.
- **Table** of saved tunnels:
  - name;
  - the local endpoint as `Mono`, with a copy button;
  - the destination, `host:port` "via <server>";
  - state `Status`;
  - connections (open/total), and traffic (sent and received, human-readable);
  - actions: Start or Stop, Edit (while stopped) and Delete (`ConfirmDialog`).
- **"New tunnel" dialog:**
  - preset `Select`, name, local port with "Suggest free port", remote host and remote port;
  - inline validation;
  - a port conflict shows as a field error.
- **Notices:** the safety notice, the server's forwarding refusal, and "Stopped: server disconnected".
## Verification
- **Unit tests** (high-risk logic only):
  - validation: hostile hosts, ports 0, 1023 and 65536, names;
  - the bind address is always loopback;
  - port conflict on save and on bind;
  - limits for tunnels and connections;
  - counters;
  - disconnect stops every tunnel;
  - forward refusal is mapped and recorded;
  - `ToolSet` rejects the module;
  - Doctor and Deploy drift tests.
  - A test with a fake connection and a local echo destination checks the bytes and the counters end to end.
- **Live checks, by the user, on the Deploy server only:**
  - a MySQL client through a tunnel to `127.0.0.1:3306`;
  - an HTTP request through a tunnel to port 80;
  - a port conflict with a local listener;
  - stop with open connections;
  - concurrent start and stop of the same and of different tunnels;
  - disconnect cleanup;
  - a refused forward with `AllowTcpForwarding no`, if the user wants to test it;
  - checking that the listener is not reachable from another machine.
  - Results are recorded in `docs/verification/s11-ssh-tunnel.md`.
- **Generated app:** with `--enable-tunnels` it builds; without it, it has no `tunnel_*` command.
## Review decisions
- S11 and ADR-0010 are approved.
- Deploy includes tunnels; Doctor never does.
- All proposed limits stay.
- Local listeners use IPv4 loopback only; remote IPv6 destinations are supported.
- Safety details added at review:
  - the listener state is kept separate from destination reachability;
  - pending opens count toward the limits;
  - stop cancels pending opens and connections and leaves no listener;
  - TCP half-close is preserved;
  - the feature schema has its own version list;
  - forwarding is documented as not read-only.
