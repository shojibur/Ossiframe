# Release process
How a maintainer releases Ossiframe Doctor and Ossiframe Deploy. The workflow is `.github/workflows/release.yml`. It builds macOS Apple Silicon apps and creates a **draft** GitHub release. A person publishes it. v0.1.0 is published (2026-12-01): see "If the macOS runner is unavailable" below for how its files were attached.
## How the workflow behaves
| Trigger                          | Result                                                                                                        |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| Manual run (`workflow_dispatch`) | Dry run. Runs the version check, CI and the build. Artifacts stay on the workflow run. No release is created. |
| Push of a `v*` tag               | Same checks and build, then a **draft** release with the artifacts and `docs/release-notes.md` as its notes.  |

Jobs: version check (`tools/check-version.sh`, which also checks the tag when run on a tag), CI (`ci.yml`), build (`tools/build-release.sh` on a `macos-26` runner), and the draft release. The build produces, per app, `Ossiframe-<App>_<version>_aarch64.dmg` and `.app.zip`, plus `SHA256SUMS`.
## Signing
The build is ad-hoc signed unless all Apple secrets exist in the repository.
| Secret                       | Used for                               |
| ---------------------------- | -------------------------------------- |
| `APPLE_CERTIFICATE`          | Developer ID certificate (base64)      |
| `APPLE_CERTIFICATE_PASSWORD` | Password of that certificate           |
| `APPLE_SIGNING_IDENTITY`     | Signing identity name                  |
| `APPLE_ID`                   | Apple account for notarization         |
| `APPLE_PASSWORD`             | App-specific password for notarization |
| `APPLE_TEAM_ID`              | Apple team                             |
- **Without secrets.** The workflow checks only whether `APPLE_CERTIFICATE` is set. If it is empty, the ad-hoc identity `-` from `tauri.conf.json` is used. The apps are not notarized, and macOS asks for confirmation on first launch ([install.md](install.md)).
- **With secrets.** The build step receives all six secrets and Tauri signs with the Developer ID identity and notarizes. This path has **not been run**.
- Say in the release notes which kind the release is.
## Checklist
Work through these in order. Do not tag before every item is done.
1. **Versions agree.** Run `tools/check-version.sh` (and `tools/check-version.sh v0.1.0` for the tag). The workspace `Cargo.toml`, both `tauri.conf.json` files and both app `package.json` files must show one version.
2. **CI is green** on the commit to release.
3. **Changelog and notes are final.** `CHANGELOG.md` and [release-notes.md](release-notes.md) are filled in. The notes match what was verified.
4. **Release dry run.** Start the Release workflow manually from GitHub Actions. All jobs must pass.
5. **Verify the dry-run artifacts.** Download the `ossiframe-macos-aarch64` artifact. Run `shasum -a 256 -c SHA256SUMS`. Every file must print `OK`. Optionally check the signature with `codesign -dv` on each app.
6. **Test on a clean macOS user.** Install from the downloaded files as in [install.md](install.md). Record the Gatekeeper steps and the keychain prompts, and add the result under `docs/verification/` (update the S06 record).
7. **Release blockers are verified.** Every item under "Release blockers for v0.1.0" in [known-limitations.md](known-limitations.md) has a record in `docs/verification/` that was made on a real server. Items that stay unverified move to "Known limitations for v0.1.0 unless verified", and the release notes say so.
8. **Docs match the release.** [compatibility.md](compatibility.md), [roadmap.md](roadmap.md) and the user guide agree with the verification records. Nothing is called verified without a link. Private vulnerability reporting is enabled in the repository settings, because `SECURITY.md` depends on it.
9. **Tag only with explicit approval.** The maintainer decides. Create and push the tag `v0.1.0` (the version from step 1, prefixed with `v`). Nothing in this repository tags or publishes on its own.
10. **Review the draft release.** Open the draft on GitHub. Check the assets (four app files and `SHA256SUMS`), the checksums, and the notes.
11. **Publish.** The maintainer publishes the draft. Then check that the public download verifies against `SHA256SUMS`.
## If the macOS runner is unavailable
GitHub's macOS Apple Silicon runners can be short of capacity. The jobs then sit queued, or fail with "The job was not acquired by Runner of type hosted even after multiple attempts". Use **Re-run failed jobs** on the same run first. Do not create a new tag for a runner failure.

If it does not recover, a release can be completed by hand from a build that already passed:
1. Take the `ossiframe-macos-aarch64` artifact of a successful run of the same code. Confirm what differs from the tagged commit (`git diff <built-commit> <tag>`): only documentation may differ.
2. Run `shasum -a 256 -c SHA256SUMS` on the downloaded files.
3. On the release page, paste `docs/release-notes.md` into the description, attach the five files, and publish.

Do not create the release by hand and then re-run the tag's Release workflow: its last job runs `gh release create`, which fails when the release already exists. This is how v0.1.0 was published: its tag run was cancelled while the macOS job was queued, and the files were attached from the artifact of run `46459981156` (commit `eeaf661`). The tag is at `2af22d1`, which differs only in the changelog and the release notes.

## After publishing
- Move shipped behaviour that was verified out of known-limitations, with its record.
