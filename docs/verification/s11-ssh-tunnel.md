# S11 SSH Tunnel: verification

Status: **Not verified** live. Tunnels is a release blocker for v0.1.0 (`docs/known-limitations.md`).

## What was checked

- Unit tests at revision `ff0b949`:
  - `ossiframe-desktop` tunnels manager: 10, and its store: 3. They cover hostile input, IPv4 loopback-only listeners, port conflicts, limits per server and in total, stop closing active connections, disconnect stopping every tunnel of that server, a refused destination, and half-close.
  - `ossiframe-ssh` forward transport: 1 (refusal messages).
- Drift tests: Doctor has no tunnel command, module or feature. Deploy registers exactly the `tunnel_*` commands. The copilot tool set rejects the module.
- Full local test run at the end of S11: 772 passed, 0 failed.
- CI: [CI #20](https://github.com/shojibur/Ossiframe/actions/runs/46244472418) on `2bfa79d` passed.

## Not recorded

- A MySQL client and an HTTP request through a tunnel on the Deploy server.
- A port conflict with a local listener; stop with open connections; concurrent start and stop.
- Disconnect cleanup; a refused forward with `AllowTcpForwarding no`.
- That the listener is not reachable from another machine.
