# Architecture

Ossiframe has three layers: Apps compose modules, and modules use Core. Dependencies point one way: App → Modules → Core. Rationale: [decisions](decisions/README.md). Trust boundaries and guarantees: [security.md](security.md). Build, CLI and module development: [developer-guide.md](developer-guide.md).

## System overview

The app runs on your computer and talks to your servers over SSH. Outside services: [Trust boundaries](security.md#trust-boundaries).

```mermaid
flowchart LR
  subgraph PC["Your computer"]
    direction TB
    UI["<b>App UI</b><br/>React"]
    subgraph RS["Rust backend (Tauri)"]
      direction TB
      MOD["<b>Modules</b><br/>read-only and opt-in"]
      CORE["<b>Core</b><br/>typed commands, executor,<br/>SSH, operation engine"]
    end
    DB[("<b>SQLite</b><br/>profiles, host keys,<br/>operation history")]
    KC[("<b>OS keychain</b><br/>passwords, passphrases,<br/>AI keys")]
  end
  SRV["<b>Ubuntu server</b><br/>over SSH, no agent"]
  AI["<b>AI provider</b><br/>optional"]
  UI -- "typed IPC" --> MOD
  MOD --> CORE
  CORE -- "SSH, pinned host key" --> SRV
  CORE --- DB
  CORE --- KC
  MOD -. "assistant only,<br/>after consent" .-> AI

  classDef local stroke:#4f46e5,stroke-width:1.5px
  classDef remote stroke:#b45309,stroke-width:1.5px,stroke-dasharray:5 3
  class UI,MOD,CORE,DB,KC local
  class SRV,AI remote
```

- The dotted arrow exists only in apps that include `ai-assistant`, and only when you click.
- The UI sends typed commands only. Rust builds each remote command. Nothing is installed on the server.

## Layers

```mermaid
flowchart TB
  subgraph Apps["Apps"]
    direction LR
    Doctor["<b>Doctor</b><br/>read-only"]
    Deploy["<b>Deploy</b>"]
    Custom["<b>Your app</b><br/>from the starter template"]
  end
  subgraph Modules["Modules: compiled in, registered by each app"]
    direction LR
    subgraph RO["Read-only"]
      direction LR
      inv["linux-inventory"]
      aud["linux-audit"]
      mon["linux-monitoring"]
      lgs["linux-logs"]
      aia["ai-assistant"]
    end
    subgraph OPT["Opt-in: root, shell, files, ports"]
      direction LR
      prv["ubuntu-provisioning"]
      adp["app-deploy"]
      trm["ssh-terminal"]
      fsy["ssh-filesystem"]
      tnl["ssh-tunnel"]
    end
  end
  CORE["<b>Core</b><br/>ossiframe-core<br/>ossiframe-ssh<br/>ossiframe-desktop<br/>@ossiframe/ui · @ossiframe/client"]
  Doctor --> RO
  Deploy --> RO
  Deploy --> OPT
  Custom -. "any selection" .-> Modules
  Modules --> CORE

  classDef app stroke:#4f46e5,stroke-width:1.5px
  classDef ro stroke:#15803d,stroke-width:1.2px
  classDef opt stroke:#b45309,stroke-width:1.2px
  classDef core stroke:#475569,stroke-width:1.2px
  class Doctor,Deploy,Custom app
  class inv,aud,mon,lgs,aia ro
  class prv,adp,trm,fsy,tnl opt
  class CORE core
```

- Modules are `modules/*` crates (`ossiframe-mod-<name>`) with optional UI folders. Apps are `apps/doctor`, `apps/deploy` and apps generated from `templates/starter`.
- Core never depends on a module or an app, and has no Laravel, PHP, NGINX or MySQL knowledge. Doctor and Deploy never depend on each other.
- A module is a trusted Rust crate that an app registers at compile time. There are no dynamic plugins. Its manifest (id, version, dependencies, capability text) is metadata, not a sandbox. The registry rejects missing dependencies and cycles.

## Crates and cargo features

| Crate               | Contents                                                                                                                             |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `ossiframe-core`    | Validated identifiers, `Executor` trait, `CommandSpec`, quoting, redaction, operation records and states, module manifests, registry |
| `ossiframe-ssh`     | The only crate that uses russh: authentication, host keys, sessions, command execution, optional PTY, SFTP and forwarding channels   |
| `ossiframe-desktop` | Tauri integration, SQLite, keychain, IPC helpers, sessions, operation engine, opt-in terminal, files and tunnels support             |

Optional code is behind cargo features. An app that does not enable a feature does not compile that code.

```mermaid
flowchart LR
  subgraph ssh["ossiframe-ssh"]
    s_term["terminal"]
    s_sftp["sftp"]
    s_fwd["forward"]
  end
  subgraph desk["ossiframe-desktop"]
    d_tauri["tauri"]
    d_prov["provisioning"]
    d_term["terminal"]
    d_files["files"]
    d_tun["tunnels"]
  end
  d_prov --> d_tauri
  d_term --> s_term
  d_files --> s_sftp
  d_tun --> s_fwd
  M_aud["linux-audit / linux-logs: tauri"] --> d_tauri
  M_ai["ai-assistant: tauri"] --> d_tauri
  M_rec["ai-assistant: records"] --> d_prov
  M_app["app-deploy: tauri"] --> d_prov
  M_term["ssh-terminal: tauri"] --> d_term
  M_files["ssh-filesystem: tauri"] --> d_files
  M_write["ssh-filesystem: write"] --> M_files
  M_tun["ssh-tunnel: tauri"] --> d_tun
```

Source: `[features]` tables of `crates/ossiframe-ssh/Cargo.toml`, `crates/ossiframe-desktop/Cargo.toml` and `modules/*/Cargo.toml`, read with `cargo metadata`.

Notes:
- `ubuntu-provisioning` has no cargo feature. Its `provision_*` commands live in `ossiframe-desktop` behind `provisioning`, which an app enables itself.
- `linux-inventory`, `linux-monitoring` and the example module have no features or IPC commands. Without `write`, Files is read-only.
- Doctor enables none of `provisioning`, `terminal`, `files` and `tunnels`. CI checks this ([security.md](security.md#doctor-guarantees)).

## Modules

```mermaid
flowchart LR
  audit["linux-audit"] --> inv["linux-inventory"]
  logs["linux-logs"] --> inv
  ai["ai-assistant"] --> inv
  prov["ubuntu-provisioning"] --> inv
  appd["app-deploy"] --> prov
  mon["linux-monitoring"]
  term["ssh-terminal"]
  files["ssh-filesystem"]
  tun["ssh-tunnel"]
  ports["ports (example)"]
```

Source: `dependencies` in each module manifest (`modules/*/src/lib.rs`, `examples/custom-module`), as printed by `cargo run -p ossiframe-cli -- list --json`.

| Module                | What it provides                                                                                                                      |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `linux-inventory`     | 8 read-only operations: server-info, services, listening-sockets, software, service-status, service-logs, nginx-error-log, http-check |
| `linux-audit`         | 8 scan steps, reports (`audit_build_report`, `audit_save_report`)                                                                     |
| `linux-monitoring`    | Live CPU, memory, disk, network and process metrics                                                                                   |
| `linux-logs`          | Journal and log reads with live tail, `logs_save`                                                                                     |
| `ai-assistant`        | Optional bring-your-own-key assistant, 11 `ai_*` commands                                                                             |
| `ubuntu-provisioning` | Preflight, plan and install of a base stack, as root through `sudo -n`                                                                |
| `app-deploy`          | 19 `app_*` commands: create, deploy, roll back, remove, HTTPS, environment, releases                                                  |
| `ssh-terminal`        | Interactive terminal, 6 `terminal_*` commands                                                                                         |
| `ssh-filesystem`      | SFTP browsing and transfers, 8 read and 5 write `files_*` commands                                                                    |
| `ssh-tunnel`          | Local port forwarding on 127.0.0.1, 6 `tunnel_*` commands                                                                             |
| `ports` (example)     | Listening TCP sockets, in `examples/custom-module`                                                                                    |

Opt-in modules need a generator flag: [developer guide](developer-guide.md#opt-in-modules-in-generated-apps).

## Apps

```mermaid
flowchart LR
  subgraph Doctor
    D1["linux-inventory"]
    D2["linux-audit"]
    D3["linux-monitoring"]
    D4["linux-logs"]
    D5["ai-assistant"]
  end
  subgraph Deploy
    P1["linux-inventory"]
    P2["linux-monitoring"]
    P3["linux-logs"]
    P4["ssh-terminal"]
    P5["ssh-filesystem (write)"]
    P6["ssh-tunnel"]
    P7["ubuntu-provisioning"]
    P8["ai-assistant (records)"]
    P9["app-deploy (commands)"]
  end
  subgraph Generated["Generated app"]
    G0["--modules / --preset: read-only modules"]
    G1["ubuntu-provisioning: --enable-provisioning"]
    G2["app-deploy: --enable-app-deploy"]
    G3["ssh-terminal: --enable-terminal"]
    G4["ssh-filesystem: --enable-files (+ --enable-file-write)"]
    G5["ssh-tunnel: --enable-tunnels"]
  end
```

Source: `.register(...)` calls in `apps/doctor/src-tauri/src/lib.rs` and `apps/deploy/src-tauri/src/lib.rs`; `cargo tree -p ossiframe-doctor -e features` and `-p ossiframe-deploy`; `apps/*/src/modules.ts`; opt-in flags from `cargo run -p ossiframe-cli -- list --json`.

- **Doctor** registers five modules, enables only `ossiframe-desktop/tauri` and has no mutating or privileged command. `linux-audit`'s Overview replaces the inventory page.
- **Deploy** registers eight modules and uses `app-deploy` through its commands and setup, not `.register`. That dependency's `tauri` feature enables `ossiframe-desktop/provisioning`.
- **Generated apps** get only the modules you select. Presets never enable an opt-in flag. Flags and presets: [developer guide](developer-guide.md#presets).
- Each app has a React frontend in `src/`, a Tauri backend in `src-tauri/` and its own SQLite file (`doctor.sqlite3`, `deploy.sqlite3`).

## Request path

```mermaid
flowchart LR
  FE["Frontend (@ossiframe/client)"] -- "typed command" --> TC["Tauri command"]
  TC --> SS["ServerService / dispatch"]
  SS -- "module operation" --> RO["ReadOnly executor"]
  RO --> EX["SSH executor (ossiframe-ssh)"]
  SS -- "approved plan only" --> EN["Operation engine"]
  EN --> EX
  EX -- "exec channel" --> SRV["Server"]
  SS -. "ssh-terminal" .-> PTY["PTY channel"]
  SS -. "ssh-filesystem" .-> SFTP["SFTP channel"]
  SS -. "ssh-tunnel" .-> FWD["direct-tcpip channel"]
  PTY --> SRV
  SFTP --> SRV
  FWD --> SRV
```

Source: `crates/ossiframe-desktop/src/dispatch.rs` (`run_operation`, `poll_operation`), `service.rs`, `provisioning/engine.rs`, `crates/ossiframe-core/src/executor.rs`, `crates/ossiframe-ssh/src/{exec,shell,sftp,forward}.rs`.

- **Module operations** go through `run_operation`, which wraps the connection in `ReadOnly`. It refuses every privilege except `Privilege::User` before the SSH executor is called. It guards only code handed the wrapper.
- **Commands** are a program, argv, timeout, privilege and optional stdin (up to 1 MiB, never in argv or logs). Core quotes every word. `Privilege::Root` renders as `/usr/bin/sudo -n -- <program> ...` and `Privilege::RunAs` as `sudo -n -u <user>`, never `root`.
- **Results** are bounded and redacted, and not streamed to the frontend.
- **Separate channels** (PTY, SFTP, direct-tcpip) exist only in builds that enable them and live inside `ossiframe-ssh`. Modules, the operation engine and the assistant never use them ([security.md](security.md#opt-in-tools)).

## Operation engine

One engine in `ossiframe-desktop` runs provisioning and deployment. It needs the `provisioning` feature, so Doctor does not contain it. It calls a `Provisioner` trait defined in Core, which `ubuntu-provisioning` implements and `app-deploy` reuses.

```mermaid
flowchart LR
  UI["UI: ids + digest"] --> Cmd["provision_* / app_* commands"]
  Cmd --> Pre["preflight (read-only + sudo -n probe)"]
  Pre --> Plan["Plan + digest (memory, 10 min, one per server)"]
  Plan -- "approve: checks, recheck" --> Lock["remote lock unit"]
  Lock --> Eng["Engine: ApprovedPlan only"]
  Eng -- "sudo -n systemd-run" --> Unit["transient unit (apt-get)"]
  Eng --> Ver["verify"]
  Eng --> DB[("SQLite operations")]
```

Source: `crates/ossiframe-desktop/src/provisioning/`, `remote_lock.rs`, `activity.rs`, `modules/app-deploy/src/commands.rs`.

- **Plan and approval.** A deterministic plan is held in memory with its SHA-256 digest. A newer plan for the same server replaces it, and approval consumes it. Approval checks the plan id, expiry, digest, server identity (host, port, user, pinned host key), the connection, and that no operation is active or `UnknownOutcome`. The module then rechecks for drift. Only the plan store can produce an `ApprovedPlan`.
- **Steps.** Long steps run as transient systemd units under `sudo -n`, independent of the SSH session. The engine stores the unit name first and polls `systemctl show`.
- **States.** `Pending`, `Running`, `Verifying`, `Succeeded`, `Failed`, `Cancelled`, `UnknownOutcome`. A disconnect, deadline, identity mismatch or crash gives `UnknownOutcome`. Nothing is retried, and the remote process is not stopped. Cancel is honoured between steps. Settling an `UnknownOutcome` (`provision_reconcile`, `provision_mark_resolved`): [user guide](user-guide.md#unknown-outcome).
- **Remote lock.** The transient unit `ossiframe-provision-lock` is taken at approval and kept until a terminal state other than `UnknownOutcome`. systemd refuses a second unit with that name. The lock is cooperative ([limits](security.md#privilege-model)). A reboot clears it.
- **ServerActivity.** One in-process registry per app. Under one mutex, an operation claim fails while file writes run on that server, and a file write fails while a claim is held. At most one claim exists per server.
- **Verification.** A component is verified only when all its `essential` checks pass.
- **History.** Operations keep an identity snapshot, so history survives profile removal. A profile with an unresolved operation cannot be removed, re-pointed or have its host key replaced. At startup, in-flight rows become `UnknownOutcome`.

Evidence: [verification/](verification/). Open checks: [known-limitations.md](known-limitations.md).

## Storage

| Data                                                                                                             | Location                                                                   |
| ---------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| Profiles, pinned host keys, operations, events and steps, applications, releases, saved tunnels, installation id | SQLite in the OS app-data directory, one file per app                      |
| Passwords, key passphrases, AI provider keys                                                                     | OS keychain, service name per app ([credentials](security.md#credentials)) |
| Doctor reports                                                                                                   | Exported through a save dialog                                             |
| Hosted application data                                                                                          | The server only                                                            |

- Tables: `servers`, `host_keys`, `operations`, `operation_events`, `operation_steps`, `meta`, `apps`, `releases` (shared migrations, applied in every app), and `tunnel_configs` (its own migration list, applied only with the `tunnels` feature).
- Observed server state is the source of truth. Cached data shows its age. SQLite and keychain code lives only in `ossiframe-desktop`.

## Module UI composition

A module's `ui/` folder exports a `ModuleUi` (or several) and optional lifecycle hooks. The app lists the pages in `src/modules.ts` and passes them to `ServerWorkspace` from `@ossiframe/ui`. `linux-audit` replaces `linux-inventory`'s page so Doctor's Overview shows both. Duplicate page ids are an error. Fields and exports: [Module UI contract](developer-guide.md#module-ui-contract). Navigation: [design-system.md](design-system.md).

## Project generation

`tools/ossiframe-cli` resolves modules with the same registry code, renders `templates/starter/`, and writes a standalone project with a project record, `ossiframe.json`. Commands, flags and presets: [developer guide](developer-guide.md#cli-reference). ADR-0007 decides how generated projects reference Core.

## Runtime independence

A server is a set of observed facts and installed capabilities, not a "PHP server". NGINX and the database are shared. Each application has its own Linux user, directory, `.env` and logs. Managed config files use an `ossiframe-` prefix. Other files are never overwritten.
