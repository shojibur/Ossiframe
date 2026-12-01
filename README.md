<p align="center">
  <img src="docs/assets/brand/ossiframe-256.png" alt="Ossiframe logo" width="128" height="128" />
</p>

<h1 align="center">Ossiframe</h1>

<p align="center"><strong>A local-first framework for desktop apps that manage Linux servers over SSH.</strong></p>

<p align="center">
  <a href="https://shojibur.github.io/Ossiframe/"><strong>Documentation</strong></a> ·
  <a href="https://shojibur.github.io/Ossiframe/modules#what-can-you-build-with-ossiframe"><strong>Explore App Recipes</strong></a> ·
  <a href="https://shojibur.github.io/Ossiframe/getting-started">Getting started</a> ·
  <a href="#download">Download</a>
</p>

Ossiframe is an open-source (MIT) framework for building desktop apps that manage Linux servers over SSH. It provides what such an app needs: SSH with host key pinning, credentials in the OS keychain, typed remote commands, an operation model that handles unknown outcomes, compile-time modules and a shared UI.

Two apps are built on it:

- **Ossiframe Doctor** discovers, audits and diagnoses servers. It is read-only and works on servers Deploy never touched.
- **Ossiframe Deploy** provisions Ubuntu servers and deploys applications after you approve a plan.

You can also generate your own app from the starter template, choose its modules, and add modules of your own without changing Core.

## Download

**[Ossiframe v0.1.0](https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0)** is the first release.

- **Platform:** macOS on Apple Silicon (M1 or later). There are no builds for Intel Macs, Windows or Linux desktops.
- **Servers:** Ubuntu 24.04 LTS, reached over SSH.
- **Files:** a `.dmg` and an `.app.zip` for Doctor and for Deploy, and `SHA256SUMS`. Check the download with `shasum -a 256 -c SHA256SUMS --ignore-missing`.
- **First launch:** the build is ad-hoc signed and not notarized, so macOS says "Apple could not verify…". The [install guide](docs/install.md) shows how to open it.

To build from source instead, see the [developer quick start](#developer-quick-start).

## Principles

- **Local-first.** There is no backend, account or subscription. Server profiles and history stay in a local SQLite file, and secrets in the OS keychain. The optional AI assistant is the only feature that contacts an outside service: it sends data to the provider you choose, with your own key, only when you click and after you consent. Apps you host keep running if Ossiframe is closed or uninstalled.
- **SSH and native tools.** Servers need only SSH and standard Ubuntu tools. Nothing is installed as an agent.
- **Typed, not shell strings.** The frontend calls intent-level commands. Rust builds each remote command from a program, arguments and a privilege.
- **Explicit opt-ins.** Root access, the terminal, file transfer, tunnels and application deployment are off unless an app turns them on. A generated app needs a `--enable-*` flag for each.
- **Read-only Doctor.** Doctor registers no mutating or privileged command. [Security](docs/security.md) lists the guarantees.

## Screenshots

Ossiframe Doctor and Ossiframe Deploy, release builds, against a disposable Ubuntu 24.04 server. The server address and host key in these images are placeholders.

<table>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/doctor-overview-light.png" alt="Doctor Overview with uptime, CPU, memory and disk tiles and an assessment with three findings"></td>
    <td width="50%"><img src="docs/assets/screenshots/doctor-diagnostics-light.png" alt="Doctor Diagnostics listing 13 checks with one finding selected, showing its explanation, recommendation and evidence"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/doctor-monitoring-light.png" alt="Doctor Monitoring with a health summary and live CPU, memory, disk and network tiles"></td>
    <td width="50%"><img src="docs/assets/screenshots/doctor-overview-dark.png" alt="Doctor Overview in the dark theme"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/deploy-application-detail-light.png" alt="Deploy application detail: a static site that is active, with its release, repository and last operation"></td>
    <td width="50%"><img src="docs/assets/screenshots/deploy-provisioning-light.png" alt="Deploy Provisioning: the installed components with their versions and a button to review an install plan"></td>
  </tr>
</table>

More screenshots are on the [Doctor](https://shojibur.github.io/Ossiframe/doctor) and [Deploy](https://shojibur.github.io/Ossiframe/deploy) pages.

<!-- A generated-app screenshot: add it here when captured, in docs/assets/screenshots/. -->

## Architecture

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

Apps compose modules, and modules use the shared SDK. The SDK never depends on a module or an app, and Doctor and Deploy never depend on each other. The layers, cargo features and the request path are in [docs/architecture.md](docs/architecture.md).

## Modules

| Module                | What it does                                            | Opt-in flag (generated apps)            |
| --------------------- | ------------------------------------------------------- | --------------------------------------- |
| `linux-inventory`     | Read-only server facts, services, sockets, software     | none                                    |
| `linux-audit`         | Read-only audit checks and reports                      | none                                    |
| `linux-monitoring`    | Live CPU, memory, disk, network and processes           | none                                    |
| `linux-logs`          | Journal and log reads with live tail                    | none                                    |
| `ai-assistant`        | Optional bring-your-own-key assistant                   | none                                    |
| `ubuntu-provisioning` | Plan and install a base stack as root through `sudo -n` | `--enable-provisioning`                 |
| `app-deploy`          | Create, deploy, roll back and remove applications       | `--enable-app-deploy` (needs `--enable-provisioning`) |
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

Generate your own app from the checkout. Run these commands from the `Ossiframe` folder:

```bash
cargo run -p ossiframe-cli -- list           # modules, presets and opt-in flags

cargo run -p ossiframe-cli -- new ~/acme-ops \
  --name "Acme Ops" --identifier dev.example.acme \
  --preset audit --ossiframe-local "$PWD"

# optional: add a module of your own to the generated app (still from the Ossiframe folder)
cargo run -p ossiframe-cli -- new-module ~/acme-ops --id uptime --name "Uptime"

# then launch the generated app from its own folder
cd ~/acme-ops && pnpm install && pnpm tauri dev
```

Not sure which modules to choose? [Explore App Recipes](https://shojibur.github.io/Ossiframe/modules#what-can-you-build-with-ossiframe) lists ready combinations with a command for each.

`--ossiframe-local` points the new project at your checkout, for local testing. Use `--rev <commit>` to build against a published revision instead. Before you open a pull request, run the required checks listed in [CONTRIBUTING.md](CONTRIBUTING.md).

To use the apps you need an Ubuntu 24.04 LTS server that you can reach over SSH with a key. Doctor needs no sudo, so start with it. See [Install](docs/install.md) and the [user guide](docs/user-guide.md) for the server prerequisites.

Only connect to servers you are authorized to access. Deploy changes servers as root after you approve a plan, so use it only on servers you can rebuild.

## Documentation

The documentation is published at **<https://shojibur.github.io/Ossiframe/>**. The same pages are in [docs/](docs/README.md).

| Topic                                 | Document                                               |
| ------------------------------------- | ------------------------------------------------------ |
| Install the release builds            | [docs/install.md](docs/install.md)                     |
| Use Doctor and Deploy                 | [docs/user-guide.md](docs/user-guide.md)               |
| Application recipes and custom modules | [Modules](https://shojibur.github.io/Ossiframe/modules#what-can-you-build-with-ossiframe) |
| Build, CLI reference, write a module  | [docs/developer-guide.md](docs/developer-guide.md)     |
| Layers, crates and features           | [docs/architecture.md](docs/architecture.md)           |
| Threat model and guarantees           | [docs/security.md](docs/security.md)                   |
| What is not supported or not verified | [docs/known-limitations.md](docs/known-limitations.md) |
| What was tested where                 | [docs/compatibility.md](docs/compatibility.md)         |
| All documents                         | [docs/README.md](docs/README.md)                       |

## Status

v0.1.0 is early software. On a real Ubuntu 24.04 server, Doctor's discovery and audit, generated apps and the provisioning preflight are verified. One provisioning install and one static-site deployment ran, and parts of Monitoring, Logs, Files, Tunnels and the Terminal ran too. The rest is implemented but has not run on a real server, including the AI assistant, HTTPS and Laravel deployment. Windows is not supported: CI builds the apps for Windows x64, but they have never been run there.

[Known limitations](docs/known-limitations.md) lists what is open, [Compatibility](docs/compatibility.md) lists what was tested where, and the evidence is in [docs/verification/](docs/verification/).

## Project

- [Contributing](CONTRIBUTING.md), which also describes the repository's agent configuration in `.kiro/`
- [Security policy](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)
- [License](LICENSE) (MIT)
