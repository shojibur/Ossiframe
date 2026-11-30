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
- [x] 11. Read Kiro's own session log: all four hooks triggered, real event format captured, steering inclusion confirmed for `rust.md` and `frontend.md`, one agent run with permission rules enforced (it found the over-broad `*tauri*` rule).
- [x] 12. Fix what the Kiro evidence and review found: missing paths fail loudly, the Rust hook no longer skips app and generator crates, the Doctor hook matcher, the `*tauri*` deny rule, steering about tunnels and the CLI, and shellcheck-version-proof hook scripts.
- [x] 13. Verify the module template fix from the published revision `5f96a77`.
- [ ] 14. Maintainer, in Kiro: see a failing hook's feedback, include `modules.md` and `documentation.md`, run `#release-readiness`, and let both agents finish a review (procedure in the verification record).
- [ ] 15. Push the shellcheck-proof scripts and confirm the Ubuntu `shellcheck` job passes.
- [ ] 16. Maintainer: decide on the property-based testing proposal (Option A, Option B or neither). Implement only after approval.
- [ ] 17. Maintainer: decide on the Deploy registry finding (see the verification record).
