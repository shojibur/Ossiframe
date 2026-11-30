---
inclusion: manual
---
# Release readiness workflow

Run with `#release-readiness`. It prepares a release; it never tags, publishes, pushes or commits without the maintainer's explicit approval.

The release process and checklist are owned by `docs/release.md`; follow it in order:
#[[file:docs/release.md]]

## Steps
1. **Versions.** Run `tools/check-version.sh` and report any mismatch.
2. **Checks.** Run the required checks from `engineering.md` (fmt, clippy with and without all features, tests, `pnpm typecheck`, `pnpm lint`, `pnpm build`, `shellcheck`), plus `cargo audit` and `pnpm docs:build`. Record exact results.
3. **Boundaries.** Run `tools/check-doctor-boundary.sh`, then ask the Ossiframe Security Reviewer agent to review the changes since the last release tag (or since the first commit if there is none).
4. **Blockers.** Read "Release blockers for v0.1.0" in `docs/known-limitations.md`. For each item, report whether `docs/verification/` holds a live record. Do not run live checks yourself; list what the maintainer must run on a disposable server.
5. **Docs.** Check that `CHANGELOG.md`, `docs/release-notes.md`, `docs/compatibility.md` and `docs/roadmap.md` agree with the verification records. Nothing is called verified without a link.
6. **Report and stop.** Give a short go/no-go list with evidence. Stop for approval before the release dry run, the tag or anything that publishes.
