# Architecture

Ossiframe has three layers. Apps compose modules, and modules use Core. Dependencies point one way: App → Modules → Core.

- Decisions behind this page: [decisions/](decisions/README.md).
- Trust boundaries and guarantees: [security.md](security.md).
- Building, checks, the CLI and module development: [developer-guide.md](developer-guide.md).

## System overview

The app runs entirely on your computer. Its Rust backend talks to a server over SSH, and to an AI provider only when you use the optional assistant.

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

- Solid arrows are used by every app. The dotted arrow exists only in apps that include `ai-assistant`, and only when you click.
- The UI never sends a program, a command line or a path. It calls typed commands, and Rust builds each remote command.
- Nothing is installed on the server. Secrets stay in the keychain and are never written to SQLite or logs.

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

Doctor registers five modules and Deploy registers eight. Deploy also uses `app-deploy` through its commands, and does not include `linux-audit`. Generated apps register the modules you select.

| Layer           | Contents                                                                                                                      |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| Core (skeleton) | Rust crates `ossiframe-core`, `ossiframe-ssh`, `ossiframe-desktop`; frontend packages `@ossiframe/ui` and `@ossiframe/client` |
| Modules         | `modules/*` crates (`ossiframe-mod-<name>`) with optional UI folders                                                          |
| Apps            | `apps/doctor`, `apps/deploy`, apps generated from `templates/starter`                                                         |

- Core never depends on a module or an app, and has no Laravel, PHP, NGINX or MySQL knowledge.
- Doctor and Deploy never depend on each other.
- A module is a trusted Rust crate that an app registers explicitly at compile time. There are no dynamic plugins. A module manifest (id, version, dependencies, capability text) is metadata, not a sandbox. The registry resolves dependencies and rejects missing ones and cycles.

## Crates and cargo features

| Crate               | Contents                                                                                                                                                |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ossiframe-core`    | Validated identifiers, errors, the `Executor` trait, `CommandSpec`, quoting, redaction, operation records and states, module manifests and the registry |
| `ossiframe-ssh`     | The only crate that uses russh: authentication, host key verification, sessions, command execution, and the optional PTY, SFTP and forwarding channels  |
| `ossiframe-desktop` | Tauri integration, SQLite storage, keychain access, IPC helpers, sessions, the operation engine and the opt-in terminal, files and tunnels support      |

Optional code is behind cargo features, so an app that does not enable a feature does not compile that code. Each module feature in the diagram turns on the desktop feature it needs.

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
- `ubuntu-provisioning` has no cargo feature. The `provision_*` commands live in `ossiframe-desktop` behind `provisioning`, and an app enables that feature itself.
- `linux-inventory`, `linux-monitoring` and the example module have no features and no IPC commands.
- The `write` feature adds the file write commands. Without it, the Files page is read-only.
- Doctor enables none of `provisioning`, `terminal`, `files` and `tunnels`. CI checks this (see [security.md](security.md)).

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

| Module                | What it provides                                                                                                                      | Opt-in flag in generated apps                        |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------- |
| `linux-inventory`     | 8 read-only operations: server-info, services, listening-sockets, software, service-status, service-logs, nginx-error-log, http-check | none                                                 |
| `linux-audit`         | 8 scan steps, reports (`audit_build_report`, `audit_save_report`)                                                                     | none                                                 |
| `linux-monitoring`    | Live CPU, memory, disk, network and process metrics                                                                                   | none                                                 |
| `linux-logs`          | Journal and log reads with live tail, `logs_save`                                                                                     | none                                                 |
| `ai-assistant`        | Optional bring-your-own-key assistant, 11 `ai_*` commands                                                                             | none                                                 |
| `ubuntu-provisioning` | Preflight, plan and install of a base stack; runs as root through `sudo -n`                                                           | `--enable-provisioning`                              |
| `app-deploy`          | 19 `app_*` commands: create, deploy, roll back, remove, HTTPS, environment, releases                                                                   | `--enable-app-deploy` (with `--enable-provisioning`) |
| `ssh-terminal`        | Interactive terminal, 6 `terminal_*` commands                                                                                         | `--enable-terminal`                                  |
| `ssh-filesystem`      | SFTP browsing and transfers, 8 read and 5 write `files_*` commands                                                                    | `--enable-files`, writes need `--enable-file-write`  |
| `ssh-tunnel`          | Local port forwarding on 127.0.0.1, 6 `tunnel_*` commands                                                                             | `--enable-tunnels`                                   |
| `ports` (example)     | Listening TCP sockets, in `examples/custom-module`                                                                                    | `--with-example-module`                              |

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

- **Doctor** registers five modules. It enables only `ossiframe-desktop/tauri` and has no mutating or privileged command. `linux-audit`'s Overview replaces the inventory page (see module UI below).
- **Deploy** registers eight modules. `app-deploy` is used through its commands and setup, not through `.register`. Its Cargo dependency has the `tauri` feature, which enables `ossiframe-desktop/provisioning`.
- **Generated apps** start from the starter template. The generator writes only the modules you select. `--preset` values (`minimal`, `monitor`, `observe`, `audit`, `connect`, `operator`) never enable an opt-in flag. With `--enable-provisioning` the generated app turns on the `provisioning` desktop feature, and the `ai-assistant` dependency gets `records`. Without it, no `provision_*` command or permission is generated.
- Each app has the same shape: a React frontend in `src/`, a Tauri backend in `src-tauri/` that lists its modules and commands, and its own SQLite file (`doctor.sqlite3`, `deploy.sqlite3`).

## Request path

The frontend calls typed, intent-level IPC commands. It never sends a program, argv or path. Rust code builds the `CommandSpec`.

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

- **Module operations** go through `run_operation`, which wraps the connection in `ReadOnly`. `ReadOnly` refuses every privilege other than `Privilege::User` (`Root` and `RunAs`) before the SSH executor is called. It is not a sandbox: it guards only code that is handed the wrapper.
- **Commands** are a program, argv, timeout, privilege and optional stdin (up to 1 MiB, never in argv or logs). Core quotes every word. `Privilege::Root` renders as `/usr/bin/sudo -n -- <program> ...` and `Privilege::RunAs` as `sudo -n -u <user>`, never `root`. `sudo -n` fails instead of prompting.
- **Results** are bounded and redacted. Command output is not streamed to the frontend. The terminal page is a separate PTY channel.
- **Separate channels** exist only in builds that enable them. The PTY channel is driven by the user's keystrokes, the SFTP channel sends typed requests for the user's actions on the Files page, and the direct-tcpip channel forwards local ports. All three live inside `ossiframe-ssh`. Modules, the operation engine and the assistant never use them.
- **Connections.** Only the Rust backend talks to servers. Host keys are pinned on first trust, and a changed key blocks the connection until the user re-trusts it. No agent runs on servers.

## Operation engine

Mutating work (provisioning and application deployment) runs through one engine in `ossiframe-desktop`. It needs the `provisioning` feature, so Doctor does not contain it. The engine is generic: it calls a `Provisioner` trait defined in Core, which `ubuntu-provisioning` implements. `app-deploy` uses the same engine. Core and desktop have no NGINX, PHP or MySQL knowledge.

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

- **Plan and approval.** A deterministic plan is held in memory with its SHA-256 digest. A newer plan for the same server replaces it, and approval consumes it. Approval checks the plan id, expiry, digest, server identity (host, port, user, pinned host key), the connection, and that no operation is active or `UnknownOutcome`. Then the module rechecks for drift. Only the plan store's approval path can produce an `ApprovedPlan`.
- **Steps.** Long steps run as transient systemd units under `sudo -n`, so they do not depend on the SSH session. The engine stores the unit name before launch and polls `systemctl show`.
- **States.** `Pending`, `Running`, `Verifying`, `Succeeded`, `Failed`, `Cancelled`, `UnknownOutcome`. A disconnect, deadline, identity mismatch or crash gives `UnknownOutcome`. Nothing is retried or relaunched, and nothing stops the remote process. Cancel is honoured between steps. Settling an `UnknownOutcome` uses read-only evidence (`provision_reconcile`) or an explicit user action (`provision_mark_resolved`) that is allowed only when fresh evidence shows nothing is running.
- **Remote lock.** The transient unit `ossiframe-provision-lock` is taken at approval and kept until a terminal state other than `UnknownOutcome`. systemd refuses a second unit with the same name. The lock is cooperative: it excludes other Ossiframe instances, not people or other tools. A reboot clears it.
- **ServerActivity.** One in-process registry per app, owned by `ServerService`. Under one mutex, an operation claim fails while file writes run on that server, and a file write fails while an operation claim is held. At most one operation claim exists per server. It covers this app instance only.
- **Verification.** Verification returns per-check results with an `essential` flag. A component counts as verified only when all its essential checks pass.
- **History.** Operations keep an identity snapshot, so history survives profile removal. A profile with an unresolved operation cannot be removed, re-pointed or have its host key replaced. On startup, in-flight rows become `UnknownOutcome`.

What ran on a real server is recorded in [verification/](verification/). Recovery paths are listed in [known-limitations.md](known-limitations.md).

## Storage

| Data                                                                                                                               | Location                                                                        |
| ---------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| Server profiles, pinned host keys, operations, events and steps, applications and releases, saved tunnels, a local installation id | SQLite in the OS app-data directory, one file per app                           |
| Passwords, key passphrases, AI provider keys                                                                                       | OS keychain, service name per app. Never in SQLite, logs, IPC responses or docs |
| Doctor reports                                                                                                                     | Exported by the user through a save dialog                                      |
| Hosted application data                                                                                                            | The server only                                                                 |

- Tables: `servers`, `host_keys`, `operations`, `operation_events`, `operation_steps`, `meta`, `apps`, `releases` (shared migrations, applied in every app), and `tunnel_configs` (its own migration list, applied only with the `tunnels` feature).
- Observed server state is the source of truth. Cached data shows its age, and Ossiframe never overwrites config files it does not manage.
- The Rust SQLite and keychain code lives only in `ossiframe-desktop`.

## Module UI composition

A module's `ui/` folder exports a `ModuleUi` (`moduleUi` for one page, `moduleUis` for several) and optional lifecycle `hooks` (`onStale`, `onConnected`, `onRemoved`). The app lists the pages in `src/modules.ts` and passes them to `ServerWorkspace` from `@ossiframe/ui`.

| Field                      | Effect                                                                                                                               |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `id`                       | Equals the Rust module id, or `<id>/<page>` for several pages                                                                        |
| `group`                    | Sidebar group heading                                                                                                                |
| `section`                  | Pages with the same section become one sidebar entry, with tabs                                                                      |
| `icon`                     | Sidebar icon. The app may override it                                                                                                |
| `offline`                  | The page works while disconnected (it shows stored data)                                                                             |
| `replaces` (module export) | Page ids of other modules that this module's pages replace. `linux-audit` replaces `linux-inventory` so Doctor's Overview shows both |

Duplicate page ids are a composition error: `buildNav` throws instead of picking one. The app decides grouping and icons, and the page components stay unchanged. See [design-system.md](design-system.md) for the navigation of each app.

## Project generation

`tools/ossiframe-cli` (`new`, `list`, `add`, `remove`, `new-module`, `recover`) resolves modules with the same registry code, renders `templates/starter/`, and writes a standalone project with a project record, `ossiframe.json`. It runs from a checkout with `cargo run -p ossiframe-cli -- new ...`. Flags, presets and the update workflow are in the [developer guide](developer-guide.md). How generated projects reference Core is decided in ADR-0007.

## Runtime independence

A server is a set of observed facts and installed capabilities, not a "PHP server". NGINX and the database are shared. Each application has its own Linux user, directory, `.env` and logs. Managed config files use an `ossiframe-` prefix. Other files are discovered and never overwritten.
