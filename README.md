<p align="center">
  <img src="docs/assets/brand/ossiframe-256.png" alt="Ossiframe logo" width="128" height="128" />
</p>

<h1 align="center">Ossiframe</h1>

<p align="center"><strong>One foundation. Endless infrastructure tools.</strong></p>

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

<!-- screenshot: docs/assets/screenshots/doctor-overview-light.png — Doctor Overview with a finished assessment (captured from a release build; pending) -->
<!-- screenshot: docs/assets/screenshots/doctor-diagnostics-dark.png — Doctor Diagnostics with a selected finding (captured from a release build; pending) -->
<!-- screenshot: docs/assets/screenshots/deploy-applications-light.png — Deploy Applications list (captured from a release build; pending) -->
<!-- screenshot: docs/assets/screenshots/deploy-provisioning-operation-dark.png — Deploy provisioning operation with steps and verification (captured from a release build; pending) -->
<!-- screenshot: docs/assets/screenshots/generated-app-overview-light.png — an app generated from the starter template (captured from a release build; pending) -->

Screenshots will be added from release builds connected to real servers.

## Architecture

```mermaid
flowchart TB
  subgraph Apps["Applications"]
    direction LR
    Doctor["Ossiframe Doctor<br/>read-only"]
    Deploy["Ossiframe Deploy"]
    Custom["Your app<br/>from the starter template"]
  end

  subgraph Modules["Modules (compile-time, registered explicitly)"]
    direction LR
    inv["linux-inventory"]
    audit["linux-audit"]
    mon["linux-monitoring"]
    logs["linux-logs"]
    ai["ai-assistant"]
    prov["ubuntu-provisioning"]
    app["app-deploy"]
    term["ssh-terminal"]
    fs["ssh-filesystem"]
    tun["ssh-tunnel"]
  end

  subgraph SDK["Shared SDK"]
    direction LR
    core["ossiframe-core<br/>contracts, executor"]
    ssh["ossiframe-ssh<br/>russh, host keys"]
    desktop["ossiframe-desktop<br/>SQLite, keychain, IPC"]
    ui["@ossiframe/ui and @ossiframe/client"]
  end

  Doctor --> inv & audit & mon & logs & ai
  Deploy --> inv & mon & logs & ai & prov & app & term & fs & tun
  Custom -. "any selection" .-> Modules
  Modules --> SDK
```

Source: `apps/*/src-tauri/src/lib.rs`, `apps/*/src/modules.ts` and `cargo run -p ossiframe-cli -- list`.

Apps compose modules, and modules use the shared SDK. The SDK never depends on a module or an app, and Doctor and Deploy never depend on each other. Details, cargo features and the request path: [docs/architecture.md](docs/architecture.md).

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

## Developer quick start

Prerequisites: Rust stable (through rustup), Node.js 24, pnpm 11, git, and the Xcode Command Line Tools. macOS on Apple Silicon is the primary platform.

```bash
git clone https://github.com/shojibur/Ossiframe
cd Ossiframe
pnpm install

pnpm run doctor                              # run Doctor in development mode
pnpm --filter @ossiframe/deploy tauri dev    # run Deploy in development mode
```

Generate your own app from the checkout:

```bash
cargo run -p ossiframe-cli -- list           # modules, presets and opt-in flags

cargo run -p ossiframe-cli -- new ~/acme-ops \
  --name "Acme Ops" --identifier dev.example.acme \
  --preset audit --ossiframe-local "$PWD"

cd ~/acme-ops && pnpm install && pnpm tauri dev

# add a module of your own to the generated app
cargo run -p ossiframe-cli -- new-module ~/acme-ops --id uptime --name "Uptime"
```

`--ossiframe-local` points the new project at your checkout, for local testing. Use `--rev <commit>` to build against a published revision instead. Before you open a pull request, run the required checks listed in [CONTRIBUTING.md](CONTRIBUTING.md).

To use the apps you need an Ubuntu 24.04 LTS server that you can reach over SSH with a key. Doctor needs no sudo, so start with it. See [Install](docs/install.md) and the [user guide](docs/user-guide.md) for the server prerequisites.

Only connect to servers you are authorized to access. Deploy changes servers as root after you approve a plan, so use it only on servers you can rebuild.

## Documentation

The documentation is published at **<https://shojibur.github.io/Ossiframe/>**. The same pages are in [docs/](docs/README.md).

| Topic                                 | Document                                               |
| ------------------------------------- | ------------------------------------------------------ |
| Install the release builds            | [docs/install.md](docs/install.md)                     |
| Use Doctor and Deploy                 | [docs/user-guide.md](docs/user-guide.md)               |
| Build, CLI reference, write a module  | [docs/developer-guide.md](docs/developer-guide.md)     |
| Layers, crates and features           | [docs/architecture.md](docs/architecture.md)           |
| Threat model and guarantees           | [docs/security.md](docs/security.md)                   |
| What is not supported or not verified | [docs/known-limitations.md](docs/known-limitations.md) |
| What was tested where                 | [docs/compatibility.md](docs/compatibility.md)         |
| All documents                         | [docs/README.md](docs/README.md)                       |

## Status

Ossiframe is in early development and no release is published yet. Doctor, generated apps, one provisioning run and one static-site deployment ran against real Ubuntu 24.04 servers. Other features are not verified live. Release builds are for macOS on Apple Silicon; a Windows build check exists in CI, but Windows is not supported. See [docs/known-limitations.md](docs/known-limitations.md) and the evidence in [docs/verification/](docs/verification/).

## Project

- [Contributing](CONTRIBUTING.md), which also describes the repository's agent configuration in `.kiro/`
- [Security policy](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)
- [License](LICENSE) (MIT)
