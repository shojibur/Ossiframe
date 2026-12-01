Ossiframe v0.1.0 is the first release. Ossiframe is an open-source framework for local-first desktop apps that manage Linux servers over SSH. This release includes its first two apps, **Ossiframe Doctor** and **Ossiframe Deploy**. Neither needs an account or an Ossiframe backend. Your servers, keys and data stay on your computer. The optional AI assistant is the one exception: it sends data to the provider you choose, with your own key, only when you ask.

## Read this first

- **Apple Silicon Macs only.** Servers: Ubuntu 24.04.
- **Ad-hoc signed, not notarized.** macOS asks for confirmation the first time you open each app. See the install guide.
- **Early software.** Doctor's discovery and audit ran on a real server. Much of Deploy ran only in part, and some features have not run on a real server at all. The lists below say which. Try Deploy on disposable servers: it changes a server as root after you approve a plan.

## What is included

- **Ossiframe Doctor.** Read-only discovery and audit of a server: assessment, Diagnostics, Security, Network, Services and Software checks, reports (JSON and HTML), Monitoring, journal Logs, and an optional AI assistant with your own key (Anthropic, OpenAI or Amazon Bedrock).
- **Ossiframe Deploy.** Ubuntu provisioning with plan and approval, application deployment (Laravel, PHP and static sites), HTTPS with Let's Encrypt, Monitoring, Logs, and the opt-in Terminal, Files and Tunnels tools.
- **Framework and modules.** `ossiframe-core`, the SSH layer, the desktop layer, and the modules `linux-inventory`, `linux-audit`, `linux-monitoring`, `linux-logs`, `ai-assistant`, `ubuntu-provisioning`, `app-deploy`, `ssh-terminal`, `ssh-filesystem`, `ssh-tunnel` and an example module.
- **Generator.** `ossiframe-cli` creates your own app or module from a checkout of the repository. It is not distributed as a binary. The documentation site has a gallery of eight app recipes you can generate today.

## Verified and not verified

Only the items below with a link were run on a real server (disposable Ubuntu 24.04 servers). Everything else ships as implemented.

**Verified live**
- Doctor discovery and audit, read-only, as a normal user without sudo: [S03](https://github.com/shojibur/Ossiframe/blob/main/docs/verification/s03-ossiframe-doctor.md).
- Generated apps connect to a server and read its inventory: [S02](https://github.com/shojibur/Ossiframe/blob/main/docs/verification/s02-modules-and-generator.md).
- Provisioning preflight (read-only): [S04](https://github.com/shojibur/Ossiframe/blob/main/docs/verification/s04-infrastructure-provisioning.md).

**Partly verified**
- SSH connection, host key pinning and key authentication (a changed host key and a passphrase-protected key did not run): [S01](https://github.com/shojibur/Ossiframe/blob/main/docs/verification/s01-skeleton-foundation.md).
- Provisioning install through Deploy (one full install; recovery after a disconnect and a verify-only re-run did not run): [S04](https://github.com/shojibur/Ossiframe/blob/main/docs/verification/s04-infrastructure-provisioning.md).
- Application deployment (one static site created and deployed with its health checks; Laravel, private repositories, redeploy, rollback and removal did not run): [S05](https://github.com/shojibur/Ossiframe/blob/main/docs/verification/s05-application-deployment.md).
- Monitoring and journal Logs, read-only file browsing, starting a tunnel, and opening a Terminal session and typing: [S14](https://github.com/shojibur/Ossiframe/blob/main/docs/verification/s14-release-readiness.md). In the first release build, Terminal text had no monospace font or colours. The fix is included in v0.1.0. It was checked in the macOS web engine and has not yet been confirmed against a server.
- Release builds: built and checksummed, then installed and run on one Mac: [S14](https://github.com/shojibur/Ossiframe/blob/main/docs/verification/s14-release-readiness.md).

**Not verified** (implemented, never run on a real server or with a real key)
- The AI assistant with any provider: Anthropic, OpenAI and Amazon Bedrock. No request has been sent with a real key.
- HTTPS (Let's Encrypt through Certbot), including Enable and Disable HTTPS, renewal checks and Certbot installation.
- Laravel applications, private repositories with a deploy key, redeploy, rollback and application removal.
- Provisioning recovery (an interrupted install and Reconcile), and a changed host key and its replacement.
- File transfers and write mode, a client connecting through a tunnel, and Terminal resize, paste and full screen.
- Password authentication. It is implemented and has never been tested.
- Windows, which is not supported. A CI check builds the apps for Windows x64, but they have never been run there.

The full list is in [Known limitations](https://github.com/shojibur/Ossiframe/blob/main/docs/known-limitations.md).

## Install

See [docs/install.md](https://github.com/shojibur/Ossiframe/blob/main/docs/install.md). Check each download against `SHA256SUMS` before opening it:

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
```

Updates are a manual download: there is no auto-updater.

## Assets

- `Ossiframe-Doctor_0.1.0_aarch64.dmg` and `.app.zip`
- `Ossiframe-Deploy_0.1.0_aarch64.dmg` and `.app.zip`
- `SHA256SUMS`: SHA-256 checksums of every asset.

## Links

- [User guide](https://github.com/shojibur/Ossiframe/blob/main/docs/user-guide.md)
- [Known limitations](https://github.com/shojibur/Ossiframe/blob/main/docs/known-limitations.md)
- [Security](https://github.com/shojibur/Ossiframe/blob/main/docs/security.md)
- [Changelog](https://github.com/shojibur/Ossiframe/blob/main/CHANGELOG.md)
