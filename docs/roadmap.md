# Roadmap

Fourteen specifications, implemented one at a time. Status uses the terms in [known-limitations.md](known-limitations.md): a claim of verification links to its record in `docs/verification/`. The open items for v0.1.0 are listed under "Release blockers" there.

| Spec | Delivers | Depends on | Status |
| --- | --- | --- | --- |
| S01 Skeleton Foundation | Monorepo, Core, SSH auth, host key pinning, keychain, server metadata, basic remote execution, real server information in a minimal desktop app | none | Partly verified ([record](verification/s01-skeleton-foundation.md)). Changed host key and passphrase-protected keys are not verified |
| S02 Modules and Project Generator | Public module interfaces, explicit registration, starter template, module selection, generator, standalone builds, custom module example | S01 | Verified live (2026-11-25, 512 MB Ubuntu 24.04 VPS; [record](verification/s02-modules-and-generator.md)) |
| S03 Ossiframe Doctor | Independent app, read-only discovery, inventory, security checks, service diagnostics, evidence-based findings, report export | S02 | Verified live (2026-11-25, 512 MB Ubuntu 24.04 VPS; [record](verification/s03-ossiframe-doctor.md)), with the notes listed there |
| S04 Infrastructure Provisioning | Fresh Ubuntu preflight, package installation, NGINX, PHP, Composer, MySQL, verification and recovery | S02 | Partly verified ([record](verification/s04-infrastructure-provisioning.md)). One install passed; recovery is not verified |
| S05 Ossiframe Deploy | Independent app, Laravel, generic PHP and static sites, Git deployment, isolation, environment, database, releases and rollback, health checks | S04 | Partly verified ([record](verification/s05-application-deployment.md)). One static site deployed |
| S06 Distribution and Verification | Independent desktop builds, generated project verification, GitHub Actions release, installers, developer docs, known limitations | S03, S05 | Partly verified ([record](verification/s06-distribution-and-verification.md)). CI and the local release build passed; no release dry run |
| S07 AI Copilot (optional) | Bring-your-own-key copilot (Anthropic, OpenAI): server analysis, finding explanations, failed operation and app diagnosis, chat. User-triggered only, read-only tools, consent and data minimization | S03, S05 | Implemented. Not verified live ([record](verification/s07-ai-assistant.md)) |
| S08 Shared Infrastructure Tools | Optional modules: `linux-monitoring` (live metrics, in-memory history), `linux-logs` (journal and service logs, tail, export, optional AI analysis), `ssh-terminal` (opt-in PTY terminal, Deploy and generated apps only, never Doctor) | S07 | Implemented. Not verified live ([record](verification/s08-shared-infrastructure-tools.md)) |
| S09 Design System and Product Experience | Shared tokens and light/dark themes, compact primitives and states, grouped sidebar shell with server selector and quick switcher, shared operation and approval views, refreshed monitoring, logs, terminal and assistant views; Doctor, Deploy and the starter recomposed. Frontend only | S08 | Implemented ([record](verification/s09-design-system.md)) |
| S10 SSH Filesystem and SFTP | Optional `ssh-filesystem` module: SFTP browsing, metadata, hidden files, current-directory search, bounded text preview, upload and download with progress and cancellation, new folder, rename, move, confirmed delete, explicit read-only and read/write modes. Deploy and opt-in generated apps; never Doctor | S09 | Implemented. Not verified live ([record](verification/s10-ssh-filesystem.md)) |
| S11 SSH Tunneling | Optional `ssh-tunnel` module: local TCP forwarding on the existing connection, loopback-only listeners, saved tunnels with presets, start and stop, status and traffic counters, port conflict detection, disconnect cleanup. Deploy and opt-in generated apps; never Doctor. No reverse, SOCKS, public listeners or reconnection | S10 | Implemented. Not verified live ([record](verification/s11-ssh-tunnel.md)) |
| S12 Developer Experience and Module Management | Generator `list` and `--dry-run`, presets (module lists only, opt-ins still explicit), `new --interactive`, a project record (`ossiframe.json`), `add`/`remove` modules without overwriting developer changes, `new-module` scaffolding. Standalone CLI distribution deferred | S11 | Implemented. Generator checked from a published revision ([record](verification/s12-developer-experience.md)) |
| S13 Reusable Application Deployment and Audit UI | Doctor's audit pages and report export move into `linux-audit`; Deploy's `app_*` commands move into `app-deploy` (opt-in `--enable-app-deploy` plus `--enable-provisioning`). Doctor, Deploy and generated apps compose the same modules; behavior unchanged | S12 | Implemented. Generator checked from a published revision ([record](verification/s13-reusable-deploy-audit-ui.md)) |
| S14 Documentation, Product Refinement and v0.1.0 Release Readiness | Documentation corrections, real screenshots, diagrams, user and developer guides, CLI reference, module tutorial, SECURITY/CONTRIBUTING/CHANGELOG, visual consistency review, verification records, live blocker checks and the release checklist. Feature freeze | S13 | In progress |

Doctor comes before provisioning because it is read-only: it exercises the module system and executor without needing mutation, locking or recovery.

Module contracts from S02 are treated as stable while S03 and S04 are built. Changes to them go through an explicit spec update.

Capabilities beyond the first release are listed in [product/requirements.md](product/requirements.md).

## Future (not yet specified)
- **Standalone CLI distribution.** A generator binary with embedded templates, pinned to a published release. After the `v0.1.0` release.

## Known risks

| Risk                                                                         | Mitigation                                                                                                                                                                      |
| ---------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| russh streaming, cancellation or disconnect handling is harder than expected | Exercised since S01; report and revisit ADR-0003 if it fails                                                                                                                 |
| Keychain prompts on unsigned macOS development builds                        | Not verified. A release blocker in [known-limitations.md](known-limitations.md) |
| Two Tauri apps sharing crates and packages in one workspace                  | Shared crates and packages; Doctor and Deploy build from one workspace                                                                                            |
| Generated projects accidentally depend on monorepo paths                     | CI builds generated projects outside the repository from a published revision                                                                                                                 |
| Fresh VPS dpkg lock held by unattended-upgrades                              | Lock detection with bounded wait in S04                                                                                                                                         |
| Unsigned macOS builds blocked by Gatekeeper                                  | [install.md](install.md) covers first launch; signing and notarization are optional in the release workflow                                                                                                                         |
