# Requirements Document
## Introduction
S11 adds one optional module, `ssh-tunnel`: local TCP port forwarding on a server's existing SSH connection, with saved configurations. It is available in Deploy and, by explicit opt-in, in generated apps. Doctor is unchanged. These requirements are derived from `design.md`.
## Glossary
- **Tunnel**: a saved configuration (name, local port, remote host, remote port) for one server.
- **Running tunnel**: a Tunnel whose loopback listener is open.
- **Forwarded connection**: one accepted local socket and its `direct-tcpip` channel.
## Requirements
### Requirement 1: Transport
1. Forwarded connections SHALL use `direct-tcpip` channels on the server's existing SSH connection, reusing its authentication and pinned host key, and SHALL NOT open a new SSH connection.
2. Forwarding code SHALL be compiled only with the `forward` feature of `ossiframe-ssh` and the `tunnels` feature of `ossiframe-desktop`. No russh type SHALL appear in a public API.
3. Only local forwarding SHALL exist: no reverse forwarding, no SOCKS or dynamic forwarding.
### Requirement 2: Listeners
1. Every listener SHALL bind to `127.0.0.1` (IPv4 loopback only). No command or API SHALL accept a bind address.
2. Local ports SHALL be 1024 to 65535.
3. A port already in use on this computer SHALL be reported as a conflict, and a second saved Tunnel with the same local port in the app SHALL be refused.
4. The page SHALL state that any program on this computer can use a running tunnel's port.
### Requirement 3: Destinations and saved configurations
1. Remote hosts SHALL be validated as IPv4 or IPv6 literals or hostnames (at most 253 bytes), and remote ports SHALL be 1 to 65535. The default host SHALL be `127.0.0.1`.
2. Tunnels SHALL be saved in SQLite, at most 32 per server, deleted with their server, and SHALL contain no secrets. The tunnel table SHALL have its own ordered migrations and version.
3. Doctor's database SHALL NOT gain the tunnel table.
4. Presets (MySQL, PostgreSQL, Redis, HTTP, HTTPS, Custom) SHALL fill the remote port and suggest a local port.
### Requirement 4: Running tunnels
1. Tunnels SHALL start and stop only on the user's action or an explicit call by the app's own code. Nothing SHALL start automatically, and nothing SHALL reconnect automatically.
2. At most 8 Running tunnels per server and 16 in total, and at most 16 Forwarded connections per tunnel and 64 in total, SHALL exist. Pending channel opens SHALL count toward these limits. Connections beyond the limit SHALL be closed at once and counted.
3. Each tunnel SHALL report its listener state separately from destination reachability (untested, reachable, refused). A listening tunnel SHALL NOT be shown as working before a channel open succeeds. It SHALL also report open, pending, total and rejected connections, bytes sent and received, and its last error.
4. Stop SHALL cancel pending opens, close every Forwarded connection and close the listener before it returns. No listener or connection SHALL outlive it.
7. When one side of a Forwarded connection ends its output, only the corresponding write side SHALL be shut down, preserving TCP half-close.
5. Disconnect, connection loss, server removal and host key change SHALL stop every tunnel of that server with a visible reason.
6. The user SHALL be able to copy a tunnel's local endpoint.
### Requirement 5: Boundaries
1. Forwarded data SHALL NOT be logged, stored, inspected or sent to the copilot; only byte counts SHALL be kept.
5. Documentation SHALL state that forwarding is not read-only: client applications used through a tunnel can change remote services.
2. THE module SHALL register zero operations, the copilot's tool allowlist SHALL reject it, and the page SHALL have no AI action.
3. Doctor SHALL NOT depend on `ssh-tunnel` or the `forward`/`tunnels` features, and SHALL register no `tunnel_*` command.
4. Tunnel management SHALL be a public Rust API usable without the terminal, filesystem, provisioning or AI modules.
### Requirement 6: Apps and generator
1. Deploy SHALL include the module.
2. THE generator SHALL include `ssh-tunnel` only with `--enable-tunnels` and SHALL refuse the flag without the module.
3. Generated apps with and without tunnels SHALL build in standalone mode.
4. No new dependency SHALL be added beyond tokio features already in the tree.
5. THE Tunnels page SHALL use the S09 shared components.
### Requirement 7: Verification
1. Unit tests SHALL cover validation, loopback binding, port conflicts, limits, counters, disconnect cleanup, refusal mapping, the `ToolSet` rejection and the Doctor and Deploy drift checks.
2. Live checks by the user on the Deploy server SHALL be recorded in `docs/verification/s11-ssh-tunnel.md`.
