# Roadmap

Nineteen specifications, implemented one at a time. Status terms are defined in [known-limitations.md](known-limitations.md), which also lists the open v0.1.0 release blockers.

| Spec                                                               | Delivers                                                         | Depends on | Status                                                                                                                               |
| ------------------------------------------------------------------ | ---------------------------------------------------------------- | ---------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| S01 Skeleton Foundation                                            | Core, SSH, host key pinning, keychain, minimal desktop app       | none       | Partly verified ([record](verification/s01-skeleton-foundation.md)). Changed host key and passphrase-protected keys not verified     |
| S02 Modules and Project Generator                                  | Module interfaces, starter template, generator                   | S01        | Verified live (2026-11-25, 512 MB Ubuntu 24.04 VPS; [record](verification/s02-modules-and-generator.md))                             |
| S03 Ossiframe Doctor                                               | Read-only discovery, audit and report export                     | S02        | Verified live (2026-11-25, 512 MB Ubuntu 24.04 VPS; [record](verification/s03-ossiframe-doctor.md)), with the notes listed there     |
| S04 Infrastructure Provisioning                                    | Ubuntu preflight and package installation                        | S02        | Partly verified ([record](verification/s04-infrastructure-provisioning.md)). One install passed; recovery not verified               |
| S05 Ossiframe Deploy                                               | Laravel, PHP and static deployment, releases, rollback           | S04        | Partly verified ([record](verification/s05-application-deployment.md)). One static site deployed                                     |
| S06 Distribution and Verification                                  | Desktop builds, release workflow, installers                     | S03, S05   | Partly verified ([record](verification/s06-distribution-and-verification.md)). CI and local release build passed; no release dry run |
| S07 AI Copilot (optional)                                          | Bring-your-own-key assistant                                     | S03, S05   | Implemented. Not verified live ([record](verification/s07-ai-assistant.md))                                                          |
| S08 Shared Infrastructure Tools                                    | `linux-monitoring`, `linux-logs`, `ssh-terminal`                 | S07        | Implemented. Not verified live ([record](verification/s08-shared-infrastructure-tools.md))                                           |
| S09 Design System and Product Experience                           | Shared tokens, themes and shell                                  | S08        | Implemented ([record](verification/s09-design-system.md))                                                                            |
| S10 SSH Filesystem and SFTP                                        | `ssh-filesystem` module                                          | S09        | Implemented. Not verified live ([record](verification/s10-ssh-filesystem.md))                                                        |
| S11 SSH Tunneling                                                  | `ssh-tunnel` module                                              | S10        | Implemented. Not verified live ([record](verification/s11-ssh-tunnel.md))                                                            |
| S12 Developer Experience and Module Management                     | Generator presets, project record, `add`, `remove`, `new-module` | S11        | Implemented. Generator checked from a published revision ([record](verification/s12-developer-experience.md))                        |
| S13 Reusable Application Deployment and Audit UI                   | `linux-audit` and `app-deploy` modules                           | S12        | Implemented. Generator checked from a published revision ([record](verification/s13-reusable-deploy-audit-ui.md))                    |
| S14 Documentation, Product Refinement and v0.1.0 Release Readiness | Documentation, screenshots, release checklist                    | S13        | In progress                                                                                                                          |
| S15 UI and UX Refinement                                           | Key picker, richer Overview, Monitoring page                     | S14        | Implemented; partly verified ([record](verification/s15-ui-ux-refinement.md))                                                        |
| S16 Kiro Development Workflow                                      | Steering, hooks and read-only agents                             | S15        | Implemented; partly verified ([record](verification/s16-kiro-workflow.md))                                                           |
| S17 Application Recipes                                            | Recipe gallery on the Modules page                               | S16        | Implemented; generation validated, no generated app run ([record](verification/s17-application-recipes.md))                          |
| S18 HTTPS and Certificates                                         | Opt-in Let's Encrypt HTTPS for Deploy applications               | S17        | Implemented; not verified on a real server ([record](verification/s18-https-certificates.md))                                        |
| S19 Amazon Bedrock Provider                                        | Bedrock as a third AI provider                                   | S18        | Implemented; not verified with a real key ([record](verification/s19-bedrock.md))                                                    |

Doctor comes before provisioning because it is read-only. Module contracts from S02 stay stable while S03 and S04 are built; changes need an explicit spec update. Later capabilities: [product/requirements.md](product/requirements.md).

## Future (not yet specified)
- **Standalone CLI distribution.** A generator binary with embedded templates, pinned to a published release, after `v0.1.0`.

## Known risks

| Risk                                                                         | Mitigation                                                                                                  |
| ---------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| russh streaming, cancellation or disconnect handling is harder than expected | Exercised since S01; report and revisit ADR-0003 if it fails                                                |
| Keychain prompts on unsigned macOS development builds                        | Not verified. A release blocker in [known-limitations.md](known-limitations.md)                             |
| Two Tauri apps sharing crates and packages in one workspace                  | Doctor and Deploy build from one workspace                                                                  |
| Generated projects accidentally depend on monorepo paths                     | CI builds generated projects outside the repository from a published revision                               |
| Fresh VPS dpkg lock held by unattended-upgrades                              | Lock detection with bounded wait in S04                                                                     |
| Unsigned macOS builds blocked by Gatekeeper                                  | [install.md](install.md) covers first launch; signing and notarization are optional in the release workflow |
