# Design Document: Documentation, Product Refinement and v0.1.0 Release Readiness (S14)
## Overview
Feature freeze is in effect. S14 makes the documentation true, complete and easy to use, records the remaining verification honestly, and prepares the first release. It adds no features, dependencies or architecture changes. Code changes are limited to visual defects found in the consistency review (CSS and text) and to outdated text in the starter template.
## Audit findings this spec addresses
A read-only audit of every document against the code found these problems:
- **Contradictory status:**
  - The README and roadmap say S05 "has not run" or is "not started", but `docs/verification/s05` records a live static-site deployment.
  - The roadmap says S06 is "not started", but CI runs and the release workflow exist.
  - The S04 verification file is still titled "draft".
  - S07 to S13 have no verification files, while the roadmap claims checks for some of them.
- **Outdated architecture and catalog:**
  - The architecture diagram is from S02, and the Deploy module list is wrong.
  - The `create` command is cited; the real command is `new`.
  - "No stdin" is claimed, but `CommandSpec` has `stdin`.
  - The `ReadOnly` executor rule is worded three ways.
  - The module catalog has wrong dependencies (`linux-logs`, `ai-assistant`) and too few `linux-inventory` operations.
  - `known-limitations.md` says the generator does not offer `app-deploy`, which S13 changed.
- **Unimplemented claims:**
  - Locally generated Ed25519 management keys, and a dedicated `ossiframe` management user: neither exists in code.
  - "Command-line applications", and separate NGINX, PHP, MySQL and Laravel modules.
  - "Later" items that are now built.
  - ADR-0006's in-place deploy script.
  - shadcn/ui in the stack.
- **Release text:** signing is described as always ad-hoc, but `release.yml` signs and notarizes with Developer ID when Apple secrets exist.
- **Starter template:** its README and steering say generated apps are read-only and must not add Tauri commands. That stopped being true with the opt-ins.
- **Duplication:** the module catalog, the verification status and the "Doctor has no X" guarantees each appear in four to five places, and some copies disagree.
- **Internal content in public docs:**
  - citations of `.kiro/specs` task numbers;
  - AI-agent sandbox notes in verification files;
  - the developer guide relying on an agent SKILL file;
  - `.kiro/` described as "hooks and skills".
- **Missing:**
  - `SECURITY.md`, `CONTRIBUTING.md` and `CHANGELOG.md`;
  - screenshots;
  - user guides (first run, Doctor, Deploy, opt-in tools, AI);
  - troubleshooting;
  - a CLI reference;
  - a custom-module tutorial;
  - a Core contract reference;
  - server prerequisites;
  - the release process.
## Decisions
| Decision | Choice | Why | Rejected |
|---|---|---|---|
| One owner per topic | `README.md`: what Ossiframe is, screenshots, quick start and links. `docs/architecture.md`: layers, crates, features and composition. `docs/developer-guide.md`: building, the CLI reference and module development. `docs/user-guide.md` (new): using Doctor and Deploy. `docs/security.md`: threat model and guarantees. `docs/known-limitations.md`: everything not supported or not verified. `docs/verification/`: evidence only. `docs/compatibility.md`: what was tested where. `docs/roadmap.md`: what each spec delivered and its status, with no evidence detail. ADRs: decisions only, marked "superseded" or "revised" where the code moved on, never rewritten as if always true | Removes the disagreements at their source | One large manual |
| Status vocabulary | Every status line uses one of: **Implemented**, **Verified live (date, server class)**, **Partly verified (link)** or **Not verified**. A claim of verification links to a `docs/verification/` record | Prevents overstated claims | Free text |
| Verification files for S07 to S13 | Create `docs/verification/s07` to `s13`. Each states what was checked (unit, CI, standalone or live) with evidence, and lists what remains. Nothing is backfilled without evidence; missing evidence is written as "not recorded" | Honest record | Silence |
| Internal content | Public docs cite other public docs and the code, not `.kiro/specs` task numbers. Agent process notes in verification files are trimmed to the evidence (command, result, date). `.kiro/` is described once, in `CONTRIBUTING.md`, as the project's development workflow files | Product-focused public docs | Deleting `.kiro/` (it is tracked by design) |
| Hackathon material | Kept out of `README.md` and `docs/`. If needed, it lives in `.kiro/notes/hackathon.md` (open question 1) | User request | Mixing into public docs |
| Screenshots | Real screenshots of the release builds of Doctor and Deploy, and of one generated app, connected to the user's servers. They cover light and dark for the main pages and show no mock data. Rules:<br>- The server is added under a hostname alias (an `/etc/hosts` entry on the Mac) so no IP address appears.<br>- No secrets, environment values or private hostnames: the user reviews every image before commit, and crops or retakes as needed.<br>- Mutating views come from the disposable Deploy server only; the Doctor server is read-only.<br>- Images are stored in `docs/assets/screenshots/`, resized with the macOS `sips` tool to at most 1600 px wide, about 300 KB each.<br>- Capture uses macOS `screencapture` of the app window, run by the user or by me with the user present | "Actual implementation evidence, not mock screenshots"; no new dependency | Playwright mock screenshots |
| Diagrams | Mermaid in Markdown (GitHub renders it; no tooling): crate layers and cargo features; module dependencies; which app composes which module and opt-in; the request path from IPC to executor to SSH. Each diagram lists its source (Cargo manifests, module manifests, `apps/*/src-tauri/src/lib.rs`, `apps/*/src/modules.ts`). The check is `cargo tree`, `ossiframe-cli list` and a read of those files, recorded in the S14 verification file | Accurate and maintainable | Image diagrams; a generator tool |
| CLI reference | `docs/developer-guide.md` gains a reference section produced from `ossiframe-cli <cmd> --help` for every command (copied, not paraphrased), plus the record (`ossiframe.json`) fields, the managed files, the conflict workflow and `recover` | Matches the binary | Hand-written flag tables that drift |
| Module tutorial | A step-by-step tutorial in the developer guide:<br>1. `new-module`;<br>2. edit the read-only operation;<br>3. add UI exports (`moduleUi`, `moduleUis`, `hooks`, `replaces`, `section`, `group`, `offline`);<br>4. build;<br>5. test against a server;<br>6. `remove`.<br>Also a short Core contract reference (`Module`, `OperationContext`, `CommandSpec` with stdin and privilege, `Registry`, `ReadOnly`). The starter's SKILL file stays for agents; public docs do not depend on it | Gap | Linking to `.kiro` files |
| User guide | `docs/user-guide.md`:<br>- install and first run (adding a server, key or password, host key trust, changed host key);<br>- Doctor (scan, findings, reports, read-only guarantee);<br>- Deploy (provisioning with plans and approval, `UnknownOutcome` recovery, applications, releases, rollback, deploy keys);<br>- opt-in tools (monitoring, logs, terminal, files, tunnels, with their safety notes);<br>- AI copilot (key, consent, what is sent);<br>- server prerequisites;<br>- troubleshooting | Gap | — |
| Starter template text | Correct `templates/starter/README.md` and its steering to describe the opt-ins, the record, and `add`/`remove`/`new-module`, without claiming read-only only. This is a template text change; the S12 rev-match rule means it reaches projects pinned to the release | Generated apps must not inherit false rules | — |
| Visual consistency review | A checklist run against the real release builds: typography scale, spacing, states (loading, empty, disconnected, error), light and dark, focus rings, truncation, sidebar grouping, and dialog wording. Applies to Doctor, Deploy and one generated app. Fix only defects (CSS classes, wording, missing Tailwind sources); no redesign. The generated provisioning navigation limitation stays documented | Product polish within the freeze | New components |
| `SECURITY.md` | Supported versions (v0.1.x), a private reporting channel (GitHub private vulnerability reporting, open question 2), scope, the response expectation without promises the project cannot keep, and a link to `docs/security.md` | Standard; promised by `security.md` | — |
| `CONTRIBUTING.md` | Prerequisites, build and test commands (the required checks), the module rules (structured commands, no secrets in logs, opt-ins), the spec-based workflow in `.kiro/`, commit and PR expectations, the code of conduct link if one is added (open question 3), and MIT licensing of contributions | Standard | — |
| `CHANGELOG.md` | Keep a Changelog format with a single `0.1.0` entry. It lists what is in the release by area, taken from the code and the specs, and says what is verified live and what is not, linking `known-limitations.md` | Honest first release | Per-commit log |
| Live verification plan | One checklist per pending area, run by the user on the disposable Deploy server. The Doctor server is used read-only only. Each item has expected results and is recorded in its `docs/verification/` file. Each item is classed **Blocker** (must pass for v0.1.0) or **Known limitation** (documented as not verified). Proposed blockers:<br>- S01: changed host key and replacement, password auth, encrypted key passphrase;<br>- S04: verify-only re-run and the `UnknownOutcome` reconcile path;<br>- S05: Laravel app with database, private repo with deploy key, rollback, removal;<br>- S06: Gatekeeper and keychain prompts on a downloaded build;<br>- S08: monitoring and logs readings against the server's own tools;<br>- S10: browsing, transfers and the `~/.ssh` refusal;<br>- S11: a tunnel to MySQL, disconnect cleanup, concurrent start and stop.<br>Everything else is a known limitation (open question 4) | Release on evidence, not hope | Releasing without live checks |
| Git-pinned S13 check | Repeat the S12 published-revision check for S13: from a clean clone at the published commit, `new --preset audit`, then `add app-deploy --enable-provisioning --enable-app-deploy`, then `remove`, then `new-module`, building after each step. Recorded in `docs/verification/s13` | Requested; S13 is published | — |
| Release checklist | `docs/release.md` (new, the release process):<br>1. versions agree (`tools/check-version.sh`);<br>2. CI green;<br>3. `CHANGELOG.md` and the release notes final;<br>4. manual release dry run;<br>5. download the dry-run artifacts and check SHA256, Gatekeeper behavior (ad-hoc versus Developer ID, depending on secrets), first launch and keychain prompts on a clean macOS user;<br>6. blockers verified;<br>7. tag `v0.1.0` only with explicit approval;<br>8. the draft release is reviewed and published by the user.<br>`docs/release-notes.md` becomes the v0.1.0 notes template with verified and not-verified status | Repeatable and reviewable | Ad hoc release |
| Compatibility | `docs/compatibility.md` lists each tested combination (macOS version, server OS and versions observed, app and spec), with links to the evidence, and states that other platforms are not claimed | Accuracy | — |
## Verification
- **Doc consistency:** each audit finding is closed with a file reference. A final grep finds no "not started" or "has not run" contradicting a verification file, no `create <name>`, no shadcn, no Ed25519 or management-user claims, and no `.kiro/specs` task citations in public docs.
- **Diagrams and module tables:** checked against `cargo tree -e features`, `ossiframe-cli list --json`, the module manifests, and the Doctor and Deploy composition files. The comparison is recorded in `docs/verification/s14-release-readiness.md`.
- **CLI reference:** equal to the current `--help` output.
- **Tutorial:** followed end to end on a fresh generated app.
- **Screenshots:** taken from release builds, reviewed by the user for sensitive data, and listed in the S14 verification file with date and build.
- **Checks:** the required checks still pass. The only code changes are visual-defect and template-text fixes.
- **Live checks:** run by the user, then recorded. S14 is done when every blocker passes, or the user explicitly moves an item to known limitations.
## Review decisions
- S14 is approved.
- Hackathon preparation stays outside the repository.
- Security reports use GitHub private vulnerability reporting, documented only once it is enabled on the repository.
- `CODE_OF_CONDUCT.md` uses Contributor Covenant 2.1.
- Screenshots are captured while the user operates the real applications.
- S07 AI and password authentication stay documented limitations unless verified live.
- Release blockers:
  - S01: changed host key and replacement; passphrase-protected key.
  - S04: verify-only re-run; `UnknownOutcome` reconcile.
  - S05: Laravel with a database; private repository with a deploy key; redeploy; rollback; removal.
  - S06: Gatekeeper and keychain prompts on a downloaded build.
  - S08: monitoring, logs and terminal.
  - S10: files.
  - S11: tunnels.
- Tasks 1 to 3 (including the Git-pinned S13 check) come first. The README gets screenshot placeholders, never mock images. Work stops before tasks that need the user's live servers.
