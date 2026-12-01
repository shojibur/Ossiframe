# Changelog

All notable changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

Nothing yet.

## [0.1.0] - 2026-12-01

First release. [Download](https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0).

### Added

- **Framework.** `ossiframe-core` (types, contracts, structured command executor), `ossiframe-ssh` (russh: host key pinning, key authentication, remote execution, terminal, SFTP and local forwarding), `ossiframe-desktop` (SQLite, OS keychain, typed IPC, sessions).
- **Modules.** `linux-inventory`, `linux-audit`, `linux-monitoring`, `linux-logs`, `ai-assistant`, `ubuntu-provisioning`, `app-deploy`, `ssh-terminal`, `ssh-filesystem`, `ssh-tunnel`, and the example module `ports`.
- **Ossiframe Doctor.** Read-only discovery and audit with JSON and HTML reports, Monitoring, Logs and an optional bring-your-own-key AI copilot.
- **Ossiframe Deploy.** Ubuntu 24.04 provisioning with plan and approval, application deployment (Laravel, PHP, static), Monitoring, Logs, Terminal, Files and Tunnels.
- **Generator.** `ossiframe-cli` (`new`, `list`, `add`, `remove`, `new-module`, `recover`), presets, the project record `ossiframe.json`, and opt-in flags for privileged and interactive modules. It runs from a checkout of this repository.
- **Design system.** Shared tokens, light and dark themes, and shared UI in `@ossiframe/ui`.
- **Branding.** App icons for Doctor and Deploy, and a starter icon that generated apps inherit.
- **Release workflow.** macOS Apple Silicon builds with `SHA256SUMS`, published as a draft GitHub release.
- AI copilot: Amazon Bedrock as a third provider (S19), with a Bedrock API key and an AWS region, through the Converse API. Consent is per region. Provider settings are now one table, so a new provider is one entry. AI settings also gain **Test connection** (one fixed question, no server data), suggested model ids, and the Bedrock region in the assistant header (command `ai_test_connection`). Implemented, not verified with a real key. See [S19](docs/verification/s19-bedrock.md).
- Deploy: a **Visit** button next to an application's address opens it in the default browser (the app builds the address from the stored domain; the page sends only an id), and **Delete this record** removes the local record of an application that was removed from its server. Two new commands, `app_open_site` and `app_forget`.
- Deploy: HTTPS for applications (S18). **Enable HTTPS** on the Settings tab gets a Let's Encrypt certificate with Certbot (HTTP-01), writes the HTTPS site and a redirect from HTTP, and checks that HTTPS answers with a valid certificate and that renewal works. **Disable HTTPS** serves HTTP again. Removing an application deletes its certificate. Certbot is an optional provisioning component and is installed from the Ubuntu archive in the HTTPS plan when it is missing. Three new commands (`app_enable_https_plan`, `app_disable_https_plan`, `app_https_status`), generated for apps with `--enable-app-deploy`. Implemented, not yet verified on a real server. See [S18](docs/verification/s18-https-certificates.md).
- Docs: "What can you build with Ossiframe?" on the Modules page: eight application recipes built from existing modules, each with its verification status and a generator command you can copy, validated by `tools/check-recipes.sh` against `ossiframe-cli` with `--dry-run`, "What Ossiframe already does for you" (the hard parts a developer does not have to build, each linked to its document), and "Extend with custom modules" with seven concepts and five smaller first-module ideas that need development. Recipes generate in a standalone (Git-pinned, default) or a local development mode, can be previewed with `--dry-run`, show the verification of their modules and of the recipe separately, and are validated in both modes. The homepage links to them. See [S17](docs/verification/s17-application-recipes.md).
- Kiro workflow: conditional steering, a manual release-readiness workflow, four local hooks, two read-only specialist agents, and `tools/check-kiro-config.sh` (also run in CI). The Doctor boundary checks moved from `ci.yml` into `tools/check-doctor-boundary.sh`. See [S16](docs/verification/s16-kiro-workflow.md).
- Server form key picker: one read-only shared command, `list_ssh_keys`, lists private key files in `~/.ssh` (names only). Overview tiles and usage bars, a plain-language health summary in Monitoring, token-drawn checkboxes and a framed terminal. See [S15](docs/verification/s15-ui-ux-refinement.md).

### Fixed

- Layout: the app shell took its height from `100vh` in nested wrappers, which could leave the page shorter than the window and show a second scrollbar from the document itself. Heights now come from a `100%` chain from `html` to the shell, and the document does not scroll, so only the page area scrolls. Checked at several window sizes in a browser; not yet confirmed in a release build of the macOS app.
- Generator: an app generated with provisioning and application deployment no longer has two unused imports (`provisioning::self` and `Arc`) in its `lib.rs`. Both variants build with no warnings.
- Text inputs no longer capitalize the first letter or auto-correct, so confirming a removal by typing the short name works.
- Terminal in release builds: the content security policy blocked the styles xterm adds at run time, so the text was not monospace and had no colours. Deploy and generated apps with `--enable-terminal` now allow inline `<style>` elements only (`style-src-elem`); Doctor and other apps are unchanged. Not yet confirmed in a new release build.
- `curve25519-dalek` 5.1.0 (RUSTSEC-2026-0620).
- Generated `Cargo.toml` files use forward-slash local paths on Windows.
- Docs: Windows and credential statements updated (the Windows generator tests now pass in CI; `keyring-core` with the macOS store only).
- Docs: start Doctor with `pnpm run doctor` (plain `pnpm doctor` is a built-in pnpm command); tables followed by a paragraph rendered the paragraph as a table row; a Contributing page and prerequisite hints were added to the site.
- Local module template: the private result type is named `OperationOutput`, so a module named `Uptime` (the example in the module skill) compiles.
- Stored timestamps have a fixed width, so operation history and app releases sort in true time order. Before, `ORDER BY created_at` could misorder rows created within the same second, which made `list_is_limited_to_50_newest_first` fail intermittently in CI.
- CI: pushes that change only docs, root Markdown, `.kiro/specs/` or `LICENSE` skip `ci.yml` and the Windows check (templates still trigger them); dependency audits moved to their own parallel Linux job; every CI job has a timeout.

### Verification

What ran on a real server is listed in [docs/compatibility.md](docs/compatibility.md), with records in [docs/verification/](docs/verification/). Everything else, including the AI copilot and password authentication, is listed in [docs/known-limitations.md](docs/known-limitations.md). This section is finalized before the tag.

[Unreleased]: https://github.com/shojibur/Ossiframe/commits/main
[0.1.0]: https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0
