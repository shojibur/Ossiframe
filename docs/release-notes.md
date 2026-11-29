Ossiframe v0.1.0 (template: fill in and review before tagging; see docs/release.md)
Ossiframe is an open-source framework for local-first desktop apps that manage Linux servers over SSH. This release includes its first two apps, **Ossiframe Doctor** and **Ossiframe Deploy**. Neither needs an account or an Ossiframe backend.
## Platform
macOS on Apple Silicon only. Servers: Ubuntu 24.04. Signing: <ad-hoc, not notarized | Developer ID signed and notarized>. An ad-hoc build asks for confirmation on first launch; see the install guide.
## What is included
- **Framework.** Core contracts and executor, the SSH layer, and the desktop layer (SQLite, keychain, typed IPC).
- **Ossiframe Doctor.** Read-only discovery and audit: assessment, Diagnostics, Security, Network, Services, Software, Reports (JSON and HTML), Monitoring, Logs, and an optional AI copilot.
- **Ossiframe Deploy.** Ubuntu provisioning with plan and approval, application deployment (Laravel, PHP, static), Monitoring, Logs, and the opt-in Terminal, Files and Tunnels tools.
- **Modules.** `linux-inventory`, `linux-audit`, `linux-monitoring`, `linux-logs`, `ai-assistant`, `ubuntu-provisioning`, `app-deploy`, `ssh-terminal`, `ssh-filesystem`, `ssh-tunnel`, and an example module.
- **Generator.** `ossiframe-cli` creates apps and modules from a checkout of the repository. It is not distributed as a binary.
## Verified and not verified
Only items with a record were run on a real server.
- **Verified live:** <list each item with a link to its record in docs/verification/>.
- **Partly verified:** <list each item with a link>.
- **Not verified:** <list each item>. These ship as implemented and are listed in the known limitations.
Fill these lists from [known-limitations.md](https://github.com/shojibur/Ossiframe/blob/main/docs/known-limitations.md) and [docs/verification](https://github.com/shojibur/Ossiframe/tree/main/docs/verification). Do not move an item to verified without a record.
## Install
See [docs/install.md](https://github.com/shojibur/Ossiframe/blob/main/docs/install.md). Check each download against `SHA256SUMS` before opening it:
```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
```
## Assets
- `Ossiframe-Doctor_<version>_aarch64.dmg` and `.app.zip`
- `Ossiframe-Deploy_<version>_aarch64.dmg` and `.app.zip`
- `SHA256SUMS`: SHA-256 checksums of every asset.
## Links
- [User guide](https://github.com/shojibur/Ossiframe/blob/main/docs/user-guide.md)
- [Known limitations](https://github.com/shojibur/Ossiframe/blob/main/docs/known-limitations.md)
- [Security](https://github.com/shojibur/Ossiframe/blob/main/docs/security.md)
- [Changelog](https://github.com/shojibur/Ossiframe/blob/main/CHANGELOG.md)
