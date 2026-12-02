# Changelog

Notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Fixed

- Audit: the reboot-required check reports "not applicable" instead of a pass on servers without dpkg, where the Debian marker file is never written.
- The assistant's prompt and the logs permission hint no longer describe Ossiframe as Ubuntu-only.

### Changed

- Documentation separates verified (Ubuntu 24.04), expected-to-work-but-untested (Ubuntu 22.04 and 26.04 for the non-provisioning modules), possibly compatible and Ubuntu-24.04-only (Provisioning and Deploy) server platforms, with per-module requirements.

## [0.1.0] - 2026-12-01

First release. [Download](https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0).

### Added

- **Framework.** `ossiframe-core`, `ossiframe-ssh` (russh: host key pinning, key authentication, execution, terminal, SFTP, local forwarding) and `ossiframe-desktop` (SQLite, OS keychain, typed IPC). See [architecture.md](docs/architecture.md).
- **Modules.** `linux-inventory`, `linux-audit`, `linux-monitoring`, `linux-logs`, `ai-assistant`, `ubuntu-provisioning`, `app-deploy`, `ssh-terminal`, `ssh-filesystem`, `ssh-tunnel` and the example `ports`. See [modules.md](docs/modules.md).
- **Ossiframe Doctor.** Read-only discovery and audit with JSON and HTML reports, Monitoring, Logs and the optional AI assistant.
- **Ossiframe Deploy.** Ubuntu 24.04 provisioning with plan and approval, application deployment (Laravel, PHP, static), Monitoring, Logs, Terminal, Files and Tunnels.
- **Generator.** `ossiframe-cli` (`new`, `list`, `add`, `remove`, `new-module`, `recover`), presets, `ossiframe.json` and opt-in flags. Runs from a checkout. See the [CLI reference](docs/developer-guide.md#cli-reference).
- **Design system.** Shared tokens, light and dark themes, `@ossiframe/ui`.
- **Branding.** Doctor and Deploy icons, and a starter icon generated apps inherit.
- **Release workflow.** macOS Apple Silicon builds with `SHA256SUMS`, published as a draft GitHub release.
- AI assistant: Amazon Bedrock as a third provider, with per-region consent and **Test connection** (`ai_test_connection`). Not verified with a real key ([S19](docs/verification/s19-bedrock.md)).
- Deploy: **Visit** and **Delete this record** for applications (`app_open_site`, `app_forget`).
- Deploy: **Enable HTTPS** and **Disable HTTPS** with Let's Encrypt through Certbot (`app_enable_https_plan`, `app_disable_https_plan`, `app_https_status`). Not verified on a real server ([S18](docs/verification/s18-https-certificates.md)).
- Docs: recipe gallery, "What Ossiframe already does for you" and custom module ideas on the Modules page, checked by `tools/check-recipes.sh` ([S17](docs/verification/s17-application-recipes.md)).
- Kiro workflow: steering, hooks, two read-only agents and `tools/check-kiro-config.sh`. Doctor boundary checks moved to `tools/check-doctor-boundary.sh` ([S16](docs/verification/s16-kiro-workflow.md)).
- Server form key picker (`list_ssh_keys`, names only), Overview tiles, Monitoring health summary, framed terminal ([S15](docs/verification/s15-ui-ux-refinement.md)).

### Fixed

- Layout: a second scrollbar could appear; only the page area scrolls now. Not yet confirmed in a macOS release build.
- Generator: removed two unused imports from `lib.rs` of apps with provisioning and application deployment.
- Text inputs no longer capitalize or auto-correct, so typed removal confirmations work.
- Terminal in release builds: the content security policy blocked xterm styles. Apps with `--enable-terminal` now allow inline `<style>` elements (`style-src-elem`). Not yet confirmed in a release build.
- `curve25519-dalek` 5.1.0 (RUSTSEC-2026-0620).
- Generated `Cargo.toml` files use forward-slash local paths on Windows.
- Docs: Windows and credential statements; start Doctor with `pnpm run doctor`; Contributing page.
- Local module template: the result type is named `OperationOutput`, so a module named `Uptime` compiles.
- Stored timestamps have a fixed width, so history and releases sort in true order (fixed an intermittent CI failure).
- CI: docs-only pushes skip `ci.yml` and the Windows check; audits run in a parallel job; every job has a timeout.

### Verification

Verified items: [docs/compatibility.md](docs/compatibility.md) and [docs/verification/](docs/verification/). Everything else: [docs/known-limitations.md](docs/known-limitations.md).

[Unreleased]: https://github.com/shojibur/Ossiframe/commits/main
[0.1.0]: https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0
