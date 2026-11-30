# Implementation Plan

- [x] 1. Audit `.kiro/` and correct outdated statements in the always-included steering (S04 references, shadcn, validation status).
- [x] 2. Add conditional steering for Rust, frontend, modules and documentation, and the manual release-readiness workflow.
- [x] 3. Add the four hooks and their scripts; reuse the CI checks through `tools/check-doctor-boundary.sh`.
- [x] 4. Add the two read-only custom agents with their resources and permissions.
- [x] 5. Add `tools/check-kiro-config.sh`, fix the hook matchers it found (absolute-only), and run it in CI.
- [x] 6. Run each hook with synthetic events, including negative cases, and record the results.
- [x] 7. Run both agent definitions on real work, record the findings, and improve the definitions.
- [x] 8. Verify the `ossiframe-module` skill in a generated standalone app; fix the template defect it found and the two skill inaccuracies.
- [x] 9. Prototype the property-based testing proposal outside the repository and record the results.
- [x] 10. Update contributor documentation, the changelog and the roadmap.
- [ ] 11. Maintainer: in Kiro, confirm that a hook fires on an agent edit, that steering is included, and that both agents load (procedure in the verification record).
- [ ] 12. Maintainer: decide on the property-based testing proposal (Option A, Option B or neither). Implement only after approval.
- [ ] 13. Maintainer: decide on the Deploy registry finding (see the verification record).
