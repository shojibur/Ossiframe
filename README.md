# Ossiframe

Ossiframe is an open-source (MIT), local-first framework for building desktop apps that manage Linux servers over SSH. It gives you the parts every such app needs: SSH connections with host key pinning, credentials in the OS keychain, a typed remote execution layer, an operation model that handles unknown outcomes, compile-time modules and a shared UI.

It is a framework first. Two applications are built on it and show what it can do:

- **Ossiframe Doctor** discovers, audits and diagnoses servers. It is read-only and works on servers Deploy never touched.
- **Ossiframe Deploy** provisions Ubuntu servers and deploys applications after you approve a plan.

You can also generate your own app from the starter template, choose modules, and add your own modules without changing Core.

## Principles

- **Local-first.** No backend, account, subscription or AI provider is required. Apps you host keep running if Ossiframe is closed or uninstalled.
- **SSH and native tools.** Servers need only SSH and standard Ubuntu tools. Nothing is installed as an agent.
- **Typed, not shell strings.** The frontend calls intent-level commands. Rust builds each remote command from a program, arguments and a privilege.
- **Explicit opt-ins.** Root access, terminal, file transfer, tunnels and application deployment are off unless an app turns them on.
- **Read-only Doctor.** Doctor registers no mutating or privileged command. [Security](docs/security.md) lists the guarantees.

## Screenshots

<!-- screenshot: docs/assets/screenshots/doctor-overview.png — Doctor Overview page for a connected server, light theme (captured from a release build; pending) -->
<!-- screenshot: docs/assets/screenshots/doctor-diagnostics.png — Doctor Diagnostics page with audit findings, dark theme (captured from a release build; pending) -->
<!-- screenshot: docs/assets/screenshots/deploy-applications.png — Deploy Applications list, light theme (captured from a release build; pending) -->
<!-- screenshot: docs/assets/screenshots/deploy-provisioning-operation.png — Deploy provisioning operation with step list and verification, dark theme (captured from a release build; pending) -->
<!-- screenshot: docs/assets/screenshots/generated-app.png — an app generated from the starter template (captured from a release build; pending) -->

Screenshots will be added from release builds, in both the light and dark themes.

## Architecture

```mermaid
flowchart LR
  Apps["Apps: Doctor, Deploy, generated apps"] --> Modules["Modules"] --> Core["Core: ossiframe-core, ossiframe-ssh, ossiframe-desktop"]
```

Apps compose modules, and modules use Core. Core never depends on a module or an app, and Doctor and Deploy never depend on each other. A module is a trusted Rust crate that an app registers at compile time, with an optional UI folder. Details, diagrams and cargo features: [docs/architecture.md](docs/architecture.md).

## Modules

| Module                | What it does                                            | Opt-in flag (generated apps)            |
| --------------------- | ------------------------------------------------------- | --------------------------------------- |
| `linux-inventory`     | Read-only server facts, services, sockets, software     | none                                    |
| `linux-audit`         | Read-only audit checks and reports                      | none                                    |
| `linux-monitoring`    | Live CPU, memory, disk, network and processes           | none                                    |
| `linux-logs`          | Journal and log reads with live tail                    | none                                    |
| `ai-assistant`        | Optional bring-your-own-key assistant                   | none                                    |
| `ubuntu-provisioning` | Plan and install a base stack as root through `sudo -n` | `--enable-provisioning`                 |
| `app-deploy`          | Create, deploy, roll back and remove applications       | `--enable-app-deploy`                   |
| `ssh-terminal`        | Interactive terminal                                    | `--enable-terminal`                     |
| `ssh-filesystem`      | SFTP file browser and transfers                         | `--enable-files`, `--enable-file-write` |
| `ssh-tunnel`          | Local port forwarding                                   | `--enable-tunnels`                      |

The full catalog is in the [developer guide](docs/developer-guide.md).

## Quick start

### Use the apps

Download a release build and follow [docs/install.md](docs/install.md). Builds are for macOS on Apple Silicon. Then read the [user guide](docs/user-guide.md). Only connect to servers you are authorized to access. Deploy changes servers as root after you approve a plan, so use it only on servers you can rebuild.

### Build from source

Prerequisites: Rust (stable, through rustup), Node.js 24, pnpm 11, and the Xcode Command Line Tools.

```bash
pnpm install
pnpm doctor                                  # Doctor in development mode
pnpm --filter @ossiframe/deploy tauri dev    # Deploy in development mode
```

### Generate your own app

From a checkout of this repository:

```bash
cargo run -p ossiframe-cli -- new ~/acme-ops \
  --name "Acme Ops" --identifier dev.example.acme \
  --preset audit --ossiframe-local "$PWD"
```

`--ossiframe-local` points the new project at your checkout, for testing. Use `--rev <commit>` instead to build against a published revision. Run `cargo run -p ossiframe-cli -- list` to see modules and presets, and `new --help` for all flags. See the [developer guide](docs/developer-guide.md).

## Status

Ossiframe is in early development and no release is published yet. Doctor, generated apps, one provisioning run and one static-site deployment ran against real Ubuntu 24.04 servers. Other features are not verified live. Read [docs/known-limitations.md](docs/known-limitations.md) before relying on a feature, and see [docs/verification/](docs/verification/) for the recorded evidence and [docs/compatibility.md](docs/compatibility.md) for what was tested where.

## Project

- [Documentation index](docs/README.md)
- [Contributing](CONTRIBUTING.md), which also describes the repository's agent configuration in `.kiro/`
- [Security policy](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)
- [License](LICENSE) (MIT)
