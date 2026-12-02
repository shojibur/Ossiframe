<p align="center">
  <img src="docs/assets/brand/ossiframe-256.png" alt="Ossiframe logo" width="128" height="128" />
</p>

<h1 align="center">Ossiframe</h1>

<p align="center"><strong>A local-first framework for desktop apps that manage Linux servers over SSH.</strong></p>

<p align="center">
  <a href="https://shojibur.github.io/Ossiframe/"><strong>Documentation</strong></a> ·
  <a href="https://shojibur.github.io/Ossiframe/modules#recipes"><strong>Explore App Recipes</strong></a> ·
  <a href="https://shojibur.github.io/Ossiframe/getting-started">Getting started</a> ·
  <a href="#download">Download</a>
</p>

Ossiframe (MIT) is a framework for desktop apps that manage Linux servers over SSH. Ubuntu 24.04 is the verified server platform ([Compatibility](docs/compatibility.md#server-distributions)). It provides SSH with host key pinning, credentials in the OS keychain, typed remote commands, an operation model that handles unknown outcomes, compile-time modules and a shared UI. There is no backend, account or subscription: profiles and history stay in local SQLite and secrets in the OS keychain.

- **Ossiframe Doctor** discovers, audits and diagnoses Linux servers. It is read-only, and verified on Ubuntu 24.04.
- **Ossiframe Deploy** provisions Ubuntu 24.04 servers and deploys applications after you approve a plan.
- **Your own app:** generate one from the starter template, pick modules and add your own without changing Core.

## Download

**[Ossiframe v0.1.0](https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0)** for macOS on Apple Silicon (M1 or later), managing Linux servers over SSH. There are no builds for Intel Macs, Windows or Linux desktops.

| App | Disk image | Zip |
| --- | --- | --- |
| Ossiframe Doctor | [`.dmg`](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/Ossiframe-Doctor_0.1.0_aarch64.dmg) | [`.app.zip`](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/Ossiframe-Doctor_0.1.0_aarch64.app.zip) |
| Ossiframe Deploy | [`.dmg`](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/Ossiframe-Deploy_0.1.0_aarch64.dmg) | [`.app.zip`](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/Ossiframe-Deploy_0.1.0_aarch64.app.zip) |

Check the files against [`SHA256SUMS`](https://github.com/shojibur/Ossiframe/releases/download/v0.1.0/SHA256SUMS) with `shasum -a 256 -c SHA256SUMS --ignore-missing`. The build is ad-hoc signed and not notarized, so macOS says "Apple could not verify…" on first launch; see the [install guide](docs/install.md). To build from source, see the [quick start](#developer-quick-start).

## Server platforms

| | Servers |
| --- | --- |
| **Verified** | Ubuntu 24.04 LTS |
| **Expected to work, untested** | Ubuntu 22.04 and 26.04 LTS, for Doctor, Monitoring, Logs, Terminal, Files and Tunnels |
| **Possibly compatible, untested** | Other Linux servers with OpenSSH and a recent systemd, with [module limits](docs/compatibility.md#server-distributions) |
| **Ubuntu 24.04 only** | Provisioning and Deploy, enforced by their preflight |

## Screenshots

Release builds against a disposable Ubuntu 24.04 server. Addresses and host keys are placeholders.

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

More on the [Doctor](https://shojibur.github.io/Ossiframe/doctor) and [Deploy](https://shojibur.github.io/Ossiframe/deploy) pages.

<!-- A generated-app screenshot: add it here when captured, in docs/assets/screenshots/. -->

## Developer quick start

Prerequisites: Rust stable (rustup), Node.js 24, pnpm 11, git and the Xcode Command Line Tools, on macOS Apple Silicon.

```bash
git clone https://github.com/shojibur/Ossiframe
cd Ossiframe
pnpm install

pnpm run doctor                              # run Doctor in development mode
pnpm --filter @ossiframe/deploy tauri dev    # run Deploy in development mode
```

Generate your own app, from the `Ossiframe` folder (the generator is not installed; it creates the app in a new folder, here `~/acme-ops`):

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

`--ossiframe-local` builds against your checkout; `--rev <commit>` pins a published revision. Full workflow: [Build your own app](https://shojibur.github.io/Ossiframe/build-your-app). [App Recipes](https://shojibur.github.io/Ossiframe/modules#recipes) has ready module combinations. Run the checks in [CONTRIBUTING.md](CONTRIBUTING.md) before a pull request.

You need a Linux server reachable over SSH with a key; Deploy needs Ubuntu 24.04 LTS. Doctor needs no sudo, so start there ([server prerequisites](docs/user-guide.md)).

Only connect to servers you are authorized to access. Deploy changes servers as root after you approve a plan; use it only on servers you can rebuild.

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

Commands that run as root, through passwordless `sudo -n`, come only from the opt-in `ubuntu-provisioning` and `app-deploy` modules and run only from plans you approve. Doctor includes neither.

## Architecture

```mermaid
flowchart LR
  subgraph PC["Your computer"]
    direction TB
    UI["<b>App UI</b><br/>React"]
    subgraph RS["Rust backend (Tauri)"]
      direction TB
      MOD["<b>Modules</b><br/>read-only and opt-in"]
      CORE["<b>Shared SDK</b><br/>typed commands, executor,<br/>SSH, operation engine"]
    end
    DB[("<b>SQLite</b><br/>profiles, host keys,<br/>operation history")]
    KC[("<b>OS keychain</b><br/>passwords, passphrases,<br/>AI keys")]
  end
  SRV["<b>Linux server</b><br/>over SSH, no agent"]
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

- **Apps compose modules.** Modules use the Shared SDK (`ossiframe-core`, `ossiframe-ssh`, `ossiframe-desktop`), which never depends on a module or an app. Doctor and Deploy never depend on each other.
- **Outside services.** The apps themselves contact only your servers over SSH and, if you set up the optional AI assistant, the provider you choose, with your key, when you ask and after you consent. Servers you manage contact package mirrors, your Git host and Let's Encrypt only for work you approve.
- **Typed, not shell strings.** The frontend calls intent-level commands; Rust builds each remote command from a program, arguments and a privilege. Servers need only SSH and standard Linux tools, and no agent is installed.
- **Explicit opt-ins.** Root access, the terminal, file transfer, tunnels and application deployment are off unless an app enables them. A generated app needs an `--enable-*` flag for each. Modules are trusted compiled code, so "read-only" describes the code in this repository, not a sandbox.

Layers, cargo features and the request path: [docs/architecture.md](docs/architecture.md). Guarantees: [Security](docs/security.md).

## Documentation

Published at **<https://shojibur.github.io/Ossiframe/>**; source in [docs/](docs/README.md).

| Topic | Document |
| --- | --- |
| Install the release builds | [docs/install.md](docs/install.md) |
| Use Doctor and Deploy | [docs/user-guide.md](docs/user-guide.md) |
| Build, CLI reference, write a module | [docs/developer-guide.md](docs/developer-guide.md) |
| Layers, crates and features | [docs/architecture.md](docs/architecture.md) |
| Threat model and guarantees | [docs/security.md](docs/security.md) |

## Status

v0.1.0 is early software. Verified on a real Ubuntu 24.04 server: Doctor's discovery and audit, generated apps and the provisioning preflight. One provisioning install and one static-site deployment ran, as did parts of Monitoring, Logs, Files, Tunnels and the Terminal. Implemented but not run on a real server: the AI assistant, HTTPS and Laravel deployment, among others. Windows is not supported; CI builds for Windows x64, but the apps have never run there.

See [Known limitations](docs/known-limitations.md), [Compatibility](docs/compatibility.md) and the evidence in [docs/verification/](docs/verification/).

## Project

- [Contributing](CONTRIBUTING.md), including the `.kiro/` agent configuration
- [Security policy](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)
- [License](LICENSE) (MIT)
