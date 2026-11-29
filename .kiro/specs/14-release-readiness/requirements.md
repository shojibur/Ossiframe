# Requirements Document
## Introduction
S14 prepares v0.1.0 under the feature freeze: true and complete documentation, real screenshots, a visual consistency review, recorded verification, and a release process. These requirements are derived from `design.md`.
## Requirements
### Requirement 1: Accurate documentation
1. Every finding of the documentation audit SHALL be fixed or removed, and no public document SHALL claim behavior, verification or platforms the code and evidence do not support.
2. Each topic SHALL have one owning document; other documents SHALL link to it instead of repeating it.
3. Status SHALL use the fixed vocabulary (Implemented, Verified live, Partly verified, Not verified), and every verification claim SHALL link to a `docs/verification/` record.
4. ADRs that the code has moved past SHALL be marked revised or superseded, not rewritten.
5. Public documents SHALL NOT depend on `.kiro/` spec numbering or agent files, and hackathon material SHALL NOT appear in `README.md` or `docs/`.
### Requirement 2: README, diagrams and screenshots
1. `README.md` SHALL describe the product, show real screenshots of Doctor, Deploy and a generated app, summarize the architecture, give a quick start, and link to the owning documents.
2. Architecture and module composition diagrams SHALL be Mermaid, SHALL name their sources, and SHALL match the manifests and composition files.
3. Screenshots SHALL come from release builds connected to the user's servers. They SHALL show no IP addresses, secrets or private hostnames, SHALL be reviewed by the user, and SHALL be stored resized in `docs/assets/screenshots/`.
### Requirement 3: Developer and user documentation
1. The developer guide SHALL include onboarding (prerequisites, build, run, checks), a CLI reference equal to `--help`, the project record and update workflow, a custom module tutorial, and a Core contract reference.
2. A user guide SHALL cover first run, Doctor, Deploy, the opt-in tools, the AI copilot, server prerequisites and troubleshooting.
3. The starter template's README and steering SHALL describe the opt-ins and the generator commands correctly.
### Requirement 4: Project files
1. `SECURITY.md`, `CONTRIBUTING.md` and `CHANGELOG.md` (with a `0.1.0` entry stating verified and not-verified areas) SHALL exist.
### Requirement 5: Visual consistency
1. Doctor, Deploy and a generated app SHALL be reviewed against a checklist in both themes, and defects SHALL be fixed without redesign or new components.
### Requirement 6: Verification and release
1. `docs/verification/` SHALL have a record for every spec S01–S14; missing evidence SHALL be stated as not recorded.
2. The S13 Git-pinned standalone check SHALL be run from the published revision and recorded.
3. A live verification checklist SHALL class each pending item as Blocker or Known limitation; blockers SHALL be run by the user on the disposable Deploy server and recorded before release.
4. `docs/release.md` SHALL define the release checklist, and `v0.1.0` SHALL be tagged only with explicit approval.
5. The required checks SHALL still pass, and no feature, dependency or architecture change SHALL be made.
