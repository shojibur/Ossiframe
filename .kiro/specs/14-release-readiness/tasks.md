# Implementation Plan: Documentation, Product Refinement and v0.1.0 Release Readiness (S14)
## Overview
Make the documents true first (they shape the rest), then add the missing documents, then the evidence work that needs the user (screenshots, live checks), then the release. Documentation and visual-defect fixes only.
## Tasks
- [x] 1. Correct existing documents
  - Fix each audit finding.
  - Set one owner per topic and replace duplicates with links.
  - Apply the status vocabulary.
  - Mark outdated ADRs revised or superseded.
  - Remove `.kiro` task citations and agent notes from public docs.
  - Correct the starter template README and steering.
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 3.3_
- [x] 2. Verification records
  - Add `docs/verification/s07` to `s13` with the evidence that exists (unit, CI, standalone) and "not recorded" elsewhere.
  - Finalize `s04` (no longer draft).
  - Run and record the S13 Git-pinned standalone check from the published revision.
  - _Requirements: 6.1, 6.2_
- [x] 3. New documents
  - Architecture diagrams (Mermaid, sources named, checked with `cargo tree` and `list --json`).
  - Developer guide: onboarding, CLI reference from `--help`, record workflow, module tutorial (followed end to end), Core contract reference.
  - `docs/user-guide.md`.
  - `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md`.
  - `docs/release.md`.
  - Updated compatibility and release notes.
  - _Requirements: 2.2, 3.1, 3.2, 4.1, 6.4_
- [ ] 4. Visual consistency review
  - Checklist on release builds of Doctor, Deploy and a generated app, light and dark.
  - Fix defects only; required checks after.
  - _Requirements: 5.1, 6.5_
- [ ] 5. Screenshots and README
  - STOP: capture real screenshots with the user (hostname alias, sensitive-data review), resize, and store.
  - Write the README with them.
  - _Requirements: 2.1, 2.3_
- [ ] 6. Live verification
  - STOP: the user runs the blocker checklist on the disposable Deploy server (Doctor server read-only).
  - Record the results.
  - Move any item the user accepts as not verified into known limitations.
  - _Requirements: 6.3_
- [ ] 7. Release readiness
  - Release dry run.
  - Downloaded-build checks on a clean macOS user.
  - Final `CHANGELOG.md` and release notes.
  - STOP for approval before tagging `v0.1.0`.
  - _Requirements: 6.4, 6.5_
## Notes
- Feature freeze: no features, dependencies or architecture changes.
- Never write server IP addresses into documents or screenshots.
- Do not commit, push, tag or publish without explicit approval.
