# Implementation Plan: SSH Tunneling (S11)
## Overview
Transport, then the desktop manager and store, then the module commands and UI, then apps, generator, docs and checks. Plain unit tests only for the high-risk parts.
## Tasks
- [x] 0. ADR-0010 "SSH tunneling" (and the steering text if review asks for it).
  - _Requirements: 1.3, 2.1, 4.1, 5.3_
- [x] 1. `ossiframe-ssh` feature `forward`: `open_forward` and `ForwardStream` over `channel_open_direct_tcpip(..).into_stream()`, with an open timeout and typed refusal errors. Check the russh 0.65 API again first.
  - _Requirements: 1.1, 1.2_
- [x] 2. `ossiframe-desktop` feature `tunnels`
  - [x] 2.1 Validation types (name, local port, remote host, remote port) and the `tunnel_configs` table, created only with the feature: save, list, update and delete; the 32 per server limit; refusal of a duplicate local port.
    - Unit tests: hostile input; port bounds; duplicate port; cascade delete.
    - _Requirements: 2.2, 2.3, 3.1, 3.2, 3.3_
  - [x] 2.2 `Connection::open_forward` and the `Tunnels` manager:
    - loopback listener;
    - accept loop with connection limits;
    - counting copy;
    - start, stop and status;
    - `AddrInUse` mapping;
    - stop on `close_channels`;
    - a free-port suggestion.
    - Unit tests: loopback address; limits; counters with a fake connection and a local echo destination; stop closes connections; disconnect stops tunnels; refusal recorded.
    - _Requirements: 2.1, 4.2, 4.3, 4.4, 4.5, 5.1, 5.4_
- [x] 3. `modules/ssh-tunnel`: module (zero operations) and commands (feature `tauri`), `COMMAND_NAMES`.
  - Unit tests: `ToolSet` rejects the module; command names; error mapping.
  - _Requirements: 5.2_
- [x] 4. Tunnels page (`modules/ssh-tunnel/ui`) with S09 components:
  - the table, the New and Edit dialog with presets and "Suggest free port";
  - Start and Stop, status polling while the page is visible;
  - endpoint copy, the safety notice and the states.
  - _Requirements: 2.4, 3.4, 4.3, 4.6, 6.5_
- [x] 5. Apps, generator, docs and checks
  - Deploy registration and drift tests.
  - Doctor drift tests and the CI guard.
  - Generator catalog entry and `--enable-tunnels` with tests.
  - Docs: developer guide, security, known limitations.
  - Required checks; generated apps with and without tunnels built outside the repository.
  - _Requirements: 5.3, 6.1, 6.2, 6.3, 6.4, 7.1_
- [ ] 6. Live verification (by the user)
  - [ ] 6.1 STOP: ask the user to run the live checks in the design on the Deploy server.
  - [ ] 6.2 Record the results in `docs/verification/s11-ssh-tunnel.md`.
    - _Requirements: 7.2_
## Notes
- Task 4 can run alongside task 3 once the command types are fixed.
- Live verification of S04, S05, S07, S08 and S10 stays pending and is not blocked by S11.
- Do not commit, push or publish without explicit user approval. Delete build output after production builds (`tools/clean-build.sh`).
