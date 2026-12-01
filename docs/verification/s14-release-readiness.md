# S14 Documentation and Release Readiness: verification

Status: **In progress.** This file records the documentation checks, the visual review and the release checklist status. Screenshots, the live blocker checks and the release dry run are not done yet.

## Diagrams in `docs/architecture.md`

Checked on 2026-11-29 against the code, not by eye.

Commands and files:

- `cargo metadata --no-deps --format-version 1` (features and Ossiframe dependencies of every workspace package).
- `cargo tree -p ossiframe-doctor -e features` and `cargo tree -p ossiframe-deploy -e features`.
- `cargo run -q -p ossiframe-cli -- list --json` (module ids, manifest dependencies, opt-in flags, presets).
- `apps/doctor/src-tauri/src/lib.rs` and `apps/deploy/src-tauri/src/lib.rs` (`.register` calls), `apps/*/src/modules.ts`, `crates/ossiframe-desktop/src/{dispatch,activity,store}.rs`, `crates/ossiframe-core/src/{executor,command}.rs`, `tools/ossiframe-cli/src/render.rs`, `templates/starter/src/modules.ts`, `packages/ui/src/module-ui.ts`.

| Diagram | Result |
|---|---|
| Crate features | Matches. `ossiframe-ssh`: `terminal`, `sftp`, `forward`. `ossiframe-desktop`: `tauri`; `provisioning` (with `tauri`); `terminal`, `files` and `tunnels` enable the matching `ossiframe-ssh` features. Module features match their manifests |
| Module dependencies | Matches `list --json`. `linux-audit`, `linux-logs`, `ai-assistant` and `ubuntu-provisioning` depend on `linux-inventory`; `app-deploy` on `ubuntu-provisioning`; the others have none |
| App composition | Matches. Doctor registers linux-inventory, linux-audit, linux-monitoring, linux-logs and ai-assistant, with only the desktop `tauri` feature. Deploy registers linux-inventory, linux-monitoring, linux-logs, ssh-terminal, ssh-filesystem, ssh-tunnel, ubuntu-provisioning and ai-assistant, and uses app-deploy through its commands |
| Request path | Matches `dispatch.rs` (`run_operation` and `poll_operation` wrap the connection in `ReadOnly`), `executor.rs` (`ReadOnly` refuses every privilege other than `User`) and the provisioning engine used by provisioning and app-deploy |

Note: `ssh-terminal`, `ssh-filesystem` and `ssh-tunnel` have a Cargo dependency on `ossiframe-mod-ai-assistant` for their unit tests. It is not a manifest dependency and is not drawn.

Not checked: the Mermaid rendering itself (not rendered locally), and the plan lifetime and remote lock unit name, which were carried over from the previous architecture page.

## Developer guide

- The CLI reference was copied from `ossiframe-cli <command> --help` for every command.
- The custom module tutorial was followed end to end from a local checkout.
- `cargo test -p ossiframe-cli`: 98 passed, 0 failed.

## Required checks after the documentation changes

Run on 2026-11-29 on the uncommitted S14 tree (based on `ff0b949`).

| Check | Result |
|---|---|
| `cargo test --workspace --all-features` | 803 passed, 0 failed |
| `cargo fmt --check` | Passed |
| `cargo clippy --workspace --all-targets -- -D warnings`, with and without `--all-features` | Passed |
| `pnpm typecheck`, `pnpm lint`, `pnpm build` | Passed |
| `cargo audit` | Passed (exit 0, 610 crates) |
| `shellcheck` | Not run: not installed locally. No script changed in S14; CI runs it |

Re-run after the visual fixes and the Windows workflow, and again after the branding and UI refinements: the same results each time (803 tests passed).

## Visual consistency review

Run on 2026-11-29. Release builds (`tauri build --bundles app`) of Doctor, Deploy and a generated app were built after the fixes below. The generated app used every UI module with all opt-in flags (`--ossiframe-local`).

How the pages were reviewed: the production frontend of each build (the same `dist` that the bundle embeds) was opened in Chrome with mocked IPC responses, at 1440 x 900 and at the minimum window size of 900 x 600, in light and dark themes. No server was contacted. The native windows were not captured, because this machine does not allow the shell to control app windows.

Pages: Doctor Overview, Diagnostics, Security, Reports, disconnected and welcome states; Deploy Applications, application detail, Provisioning Software and Operation, Monitoring, Logs, Files (read-only and read/write), Tunnels, Terminal, Assistant panel, Add server, welcome, collapsed sidebar and quick switcher; generated app Overview, Applications, Provisioning and welcome.

Defects fixed (CSS and text only):

| Defect | Fix |
|---|---|
| Status labels (icon and text) sat about 2 px above the rest of a table row | `Status` aligns to the middle of the line (`packages/ui/src/status.tsx`) |
| Generated apps showed a placeholder circle instead of page icons for every module except the audit pages | Each module page has a default icon, matching Doctor and Deploy (`modules/*/ui/index.ts`) |
| Host key fingerprints broke in the middle of the hash in the page header and the disconnected state | They wrap at the space first and break only if they still do not fit |
| Log lines broke in the middle of words | Lines wrap at word boundaries (`modules/linux-logs/ui/LogsPage.tsx`) |
| At the minimum window size, badges wrapped inside their border, and the "unusable name" badge squeezed the file name to one character per line | Badges do not wrap; in Files the badge moves under the name and sizes stay on one line |
| Domains and release ids in the Applications list broke mid-token | They stay whole |
| Reports and Services used the symbol "∪" ("loaded ∪ installed") | Plain words: "loaded or installed" (UI text and the HTML report label) |

Open, not changed (would need layout work):

- At 900 x 600 the Tunnels table was wider than the window, and Start, Stop and Delete needed a horizontal scroll. Fixed afterwards, see below.
- Generated apps list provisioning pages flat, so "Software" appeared both under Audit and as a provisioning page. Renamed afterwards, see below.

Branding at the time of this review: Doctor, Deploy and the starter template used the same placeholder icon. Replaced afterwards, see "Branding" below. Bundle names, identifiers, window titles and version 0.1.0 are correct in both `Info.plist` files.

## Branding

Run on 2026-11-29/30 with the supplied artwork (`ossiframe.png`, `doctor.png`, `deploy.png`, `starter.png`, each 1254 x 1254 RGB without transparency).

Normalization, without changing the artwork: the rounded-square body of each image was found by its difference from the corner background colour, cropped a few pixels inside its edge, scaled to 824 x 824 on a transparent 1024 x 1024 canvas (100 px margin, the macOS icon grid) and clipped with a rounded-rectangle mask. A check found no pixel of the old white or black background along the mask edge for Doctor and Deploy, and at most 38 near-black pixels at the corners of the dark starter and framework icons, which match the artwork's own dark edge.

Icons were generated with `tauri icon` (tauri-cli 2.12.6) and the files listed in `tauri.conf.json` were replaced: `32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png`, `icon.png` (512 px), `icon.icns` and `icon.ico`, in `apps/doctor`, `apps/deploy` and `templates/starter`. The README logo is `docs/assets/brand/ossiframe-256.png`.

Bundle check after `tauri build --bundles app,dmg`:

| Bundle | Result |
|---|---|
| `Ossiframe Doctor.app` | `Contents/Resources/icon.icns` is byte-identical to `apps/doctor/src-tauri/icons/icon.icns`; `CFBundleIconFile` is `icon.icns` |
| `Ossiframe Deploy.app` | Same check against the Deploy icon: identical |
| `Ossiframe Doctor_0.1.0_aarch64.dmg`, `Ossiframe Deploy_0.1.0_aarch64.dmg` | The app inside and the volume icon (`.VolumeIcon.icns`) are identical to each app's icon |
| Generated app (`Acme Ops.app`, all UI modules, `--ossiframe-local`) | `icon.icns` is identical to `templates/starter/src-tauri/icons/icon.icns`, so generated apps inherit the starter icon |

Not checked: how the icons look in the Dock, Finder and window switcher. That is part of the native-window check.

## UI refinements after the review

- Tunnels: the actions column holds Start or Stop and a "More actions" menu (Edit, Delete). The column stays pinned to the right edge when a narrow window scrolls the table. Checked at 900 x 600 and 1440 x 900 with mocked IPC responses.
- Generated apps: the provisioning page "Software" is titled "Stack Software" in navigation, so it differs from the audit "Software" page. Deploy keeps "Software" inside its Provisioning tabs.

## CI and Windows

- [CI #27](https://github.com/shojibur/Ossiframe/actions/runs/46275773111) on `38a619f`: passed.
- [CI #26](https://github.com/shojibur/Ossiframe/actions/runs/46268820329) on `69fc0f8` and [CI #23](https://github.com/shojibur/Ossiframe/actions/runs/46254322388) on `f1e40e4` failed at `cargo test`; the runs after each passed. The job logs need a signed-in GitHub account, so the failing test is not recorded here. Five local runs of `cargo test --workspace --all-features` passed. The two test helpers that wait for a background transfer or tunnel state had a 1 s and a 2 s limit; both now wait up to 10 s, a likely but unconfirmed cause on slower runners.
- [Windows build check #1](https://github.com/shojibur/Ossiframe/actions/runs/46275773099) on `38a619f`: Doctor and Deploy `cargo check` and `tauri build --no-bundle` passed on `windows-2025`. The informational `ossiframe-cli` test job failed (exit code 101); which tests failed is not recorded for the same reason. Windows stays experimental: compiling is not support, and the apps were never run on Windows.

## Deploy white screen in the release build

Found when the user opened the rebuilt Deploy release build: the window stayed white, while Doctor worked. Cause: `freezePrototype: true` in `tauri.conf.json` freezes `Object.prototype`, and xterm 6 assigns `toString` on an object once at module load. In strict mode that assignment throws, so the bundle stopped before React mounted. Doctor does not include xterm. The browser review above did not catch it, because the mocked pages ran without Tauri's frozen prototype.

Fix (`c4db40e`, by the user): a Vite transform in `apps/deploy/vite.config.ts` replaces that assignment with `Object.defineProperty` in xterm's module. `freezePrototype` stays on. The same transform was then added to `templates/starter/vite.config.ts`, so generated apps that include `ssh-terminal` do not hit the same problem.

## Release checklist status (2026-11-30)

Follows the checklist in [release.md](../release.md). Nothing is tagged or published.

| # | Step | Status |
|---|---|---|
| 1 | Versions agree | **Done.** `tools/check-version.sh` and `tools/check-version.sh v0.1.0`: version 0.1.0 is consistent |
| 2 | CI is green on the commit to release | **Done for `76c1975`**: [CI](https://github.com/shojibur/Ossiframe/actions/runs/46362623274) (macOS checks, standalone generated projects, dependency audit, shellcheck), [Windows build check](https://github.com/shojibur/Ossiframe/actions/runs/46362623096) and [Docs](https://github.com/shojibur/Ossiframe/actions/runs/46362623098) all passed. Re-check on the commit that is tagged |
| 3 | Changelog and notes are final | **Not done.** `docs/release-notes.md` is still a template. Its verified and not verified lists depend on step 7. `CHANGELOG.md` keeps S15 to S17 under "Unreleased"; move them into 0.1.0 when the notes are final |
| 4 | Release dry run | **Done** (2026-11-30). See "Release dry run" below |
| 5 | Verify the dry-run artifacts | **Done** (2026-11-30): all four files `OK`. Signature not checked with `codesign` yet |
| 6 | Clean macOS user test | **Not done; accepted as a known limitation if skipped.** The maintainer installed and ran the build under their own account, which is acceptable as a record of what ran but is not a clean user. The own account carries earlier approvals and keychain choices that can hide the first-launch experience. **Needs the maintainer to say what macOS showed on first launch.** The maintainer installed the downloaded Doctor build and ran it (see the screenshots below), but the Gatekeeper wording, the keychain prompts and whether it was a clean macOS user are not recorded. Result goes into the S06 record |
| 7 | Release blockers verified live | **Needs the maintainer.** Runbook below. Not run |
| 8 | Docs match the release | **After step 7.** Also: enable private vulnerability reporting in the repository settings |
| 9 | Tag `v0.1.0` | **Waits for explicit approval** |
| 10-11 | Review the draft, publish | After the tag |

Still open from the earlier review: the native windows of the release builds. Doctor and Deploy screenshots are done (except the Terminal); a generated-app screenshot is still to be captured.

## Release dry run

[Release workflow run](https://github.com/shojibur/Ossiframe/actions/runs/46367359582), started manually (`workflow_dispatch`) on `main`, commit `694d5ec`, 2026-11-30.

| Job | Result |
|---|---|
| Version check | success |
| CI: Checks (macOS Apple Silicon), Dependency audit, shellcheck | success |
| CI: Generated projects (standalone) | skipped (that job runs only on pushes) |
| Build (macOS Apple Silicon) | success. The log shows `Signing with identity "-"` (ad-hoc) and that notarization was skipped, as intended |
| Draft release | skipped (a dry run creates no release) |

Artifact `ossiframe-macos-aarch64` (about 40 MiB): `Ossiframe-Doctor_0.1.0_aarch64.dmg`, `Ossiframe-Doctor_0.1.0_aarch64.app.zip`, `Ossiframe-Deploy_0.1.0_aarch64.dmg`, `Ossiframe-Deploy_0.1.0_aarch64.app.zip` and `SHA256SUMS` (four entries).

The maintainer downloaded the artifact and ran `shasum -a 256 -c SHA256SUMS`: all four files printed `OK`. The hashes in the build log (for example the Doctor `.dmg`, `940cb2eb…`) are the ones in `SHA256SUMS`.

Not checked: the signature with `codesign -dv`, and opening any of the files. That is the next step (clean macOS user).

## Screenshots and Doctor evidence (2026-11-30)

The maintainer captured nine screenshots of Ossiframe Doctor connected to the disposable Ubuntu 24.04.5 Lightsail server (5:46 to 5:49 PM, +08): Overview (light and dark), Diagnostics, Network, Services (dark), Monitoring and its history charts, Logs and the Assistant in its setup state. The maintainer reports that the app was the release build: the `.dmg` downloaded from GitHub (the artifact of the release dry run on commit `694d5ec`) and installed. That statement is the only evidence of the build used; nothing in the images shows it.

They are in `docs/assets/screenshots/` and used in the README and on the Doctor page.

**Redaction.** The originals showed the server's public address, its SSH host key fingerprint, its private address and host name (the host name repeats on every journal line and appears in the System section), and a link-local IPv6 address in the Network table. They were replaced before anything entered the repository:

- the public address with `198.51.100.150` (a documentation address), the fingerprint with `SHA256:` and `x` characters, the host name with `example-host-1`, the private address with another private-range placeholder and the IPv6 address with `fe80::1`;
- loopback and wildcard addresses were left, because they are not private data;
- the sensitive text was found with macOS Vision OCR, drawn over in the same font, and each result was inspected by eye. The first attempts had visible flaws (a mis-sized address, a lost colon, a clipped border) that OCR could not see, and they were corrected;
- every final image was run through OCR again and no trace of the original values was found. OCR can miss text, so this is a check and not a proof. The original images are not in the repository.

**What the screenshots show.** They are evidence that these pages ran against a real server:

| Page | Observed in the screenshot |
|---|---|
| Overview and Diagnostics | An assessment finished with 12 assessed, 9 passed, 3 findings (UFW configuration low, pending security updates and reboot required informational) and 1 not applicable. This matches the earlier S03 record |
| Network and Services | 14 listening sockets with process names "not visible" to the SSH user, and 281 units |
| Monitoring | Health summary "Everything looks normal", CPU, load, memory (803 MiB of 1.9 GiB), swap (none), disk and network rates, interval 5 s, history charts filling (5, then 9 of 300 samples) |
| Logs | Journal source, 500 of 500 lines read |
| Assistant | Not set up. No provider request was made |

So Doctor's **Monitoring and journal Logs are Partly verified**. Not run: the process list, pause and interval changes, live tail, copy and export, file log sources, and the Terminal in Deploy. The Deploy and generated-app screenshots are still to be captured.

## Deploy screenshots and live evidence (2026-11-30)

The maintainer captured eleven screenshots of Ossiframe Deploy connected to the same disposable Ubuntu 24.04.5 Lightsail server (5:53 to 5:55 PM, +08, release build as above). Ten are in `docs/assets/screenshots/` and used in the README and on the Deploy page. The Terminal screenshot is withheld, because it shows the defect below.

**Redaction.** Same method as the Doctor screenshots (OCR to find the text, repainted from the pixels in a matching font, each result inspected, OCR run again on the published files with no trace of the originals found). These images needed more: the server address is also its display name (large title and sidebar), the Terminal showed the maintainer's own public address twice (`Last login ... from` and the `who` output) and the host name in every prompt, and the Add server dialog left a fragment of the fingerprint visible behind its edge. Replacements: `198.51.100.150` for the server, `192.0.2.10` and `192.0.2.11` for the client addresses, `example-host-1` for the host name, and `x` characters for the fingerprint. Visible flaws in early attempts (stretched sidebar text caused by a field border, a condensed fingerprint, stretched replacement digits) were fixed before publishing.

**What the screenshots show.**

| Page | Observed |
|---|---|
| Add server | The private key list shows `id_ed25519 (ed25519)` from `~/.ssh`: the key picker works in a release build (S15) |
| Applications and detail | One static site, active, release `20261128T113654Z`, repository and last operation succeeded: this is the earlier S05 deployment, not a new one |
| Provisioning, Software tab | The installed components read from the server: Git, NGINX, PHP 8.3 and PHP-FPM, Composer, MySQL with their versions, and Redis not installed. No plan was created |
| Monitoring | Live tiles, health summary "Everything looks normal", history filling (3 of 300 samples) |
| Files | A read-only listing of `/var` with size, modified time, permissions and owner |
| Tunnels | One tunnel to a server port, **Listening**, destination state "Not tested yet", 0 connections, 0 B transferred. No client connected through it |
| Terminal | A session ran `ls`, `pwd`, `who` and `man` and printed their output |
| Assistant | Not set up. No provider request was made |

So, for Deploy: read-only Files browsing, starting a tunnel, opening a terminal session and the Provisioning Software read are **Partly verified**. Not run: file transfers and write mode, a client through the tunnel, the terminal's resize, full screen, paste confirmation and close, creating a plan, and deploying.

**Defect found: the release build's Terminal has no monospace font and no colours.** In the Terminal screenshot the text is proportional (about 14.2 px per character on the prompts, 12.6 on the "Last login" line), which breaks column alignment.

Cause, reproduced in a browser with the real xterm 6.0.0 and the release content security policy (`style-src 'self'`, no `'unsafe-inline'`; only the development policy allows inline styles):

| | Monospace font | Widths of `iiiiiiiiii`, `WWWWWWWWWW`, `last login` (px) | ANSI red text | CSP violations |
|---|---|---|---|---|
| Without the policy | applied | 78.4, 78.4, 78.4 | `rgb(204, 0, 0)` | 0 |
| With the release policy | lost (fallback font) | 44.6, 151.1, 59.2 | `rgb(0, 0, 0)` | 8 |

xterm's DOM renderer adds `<style>` elements at run time for the font, the cell size and the colours, and the policy blocks them. Doctor is not affected (it has no terminal). Generated apps with `--enable-terminal` get the same policy and the same defect.

**Fix (2026-11-30, approved by the maintainer).** The release policy of Deploy, and of generated apps with `--enable-terminal`, adds one directive: `style-src-elem 'self' 'unsafe-inline'`. `style-src 'self'` and `script-src 'self'` stay, so inline style attributes and inline scripts remain blocked, and there is no `unsafe-eval`. Apps without the terminal and Doctor keep the strict policy. The generator adds the directive through the `terminal_csp` token. Tests: policy assertions in Deploy and Doctor, generator tests with and without the terminal, and valid JSON for the generated configuration. The narrower policy was reproduced working in a browser with the real xterm 6.0.0.

**Not yet verified in a release build.** Needs a new release dry run, installing the new Deploy build, and a check of the monospace font, ANSI colours, copy and paste, resize, full screen and close. The Terminal screenshot is added to the docs only after that check.

## Decisions (maintainer, 2026-11-30)

- v0.1.0 is **ad-hoc signed and not notarized**. The Developer ID path has never been run and is not used. The repository must have no `APPLE_CERTIFICATE` secret, because the workflow switches to the Developer ID path when that secret exists.
- The maintainer will run all four live check groups: host keys and credentials, provisioning recovery, application deployment, and monitoring, logs, terminal, files and tunnels. Anything not completed ships as Implemented and Not verified.
- First step: the release dry run.

## Live verification runbook

For the maintainer to run on a **disposable** Ubuntu 24.04 server (Doctor needs no sudo; Deploy needs passwordless sudo and changes the server). Never write IP addresses or host names into a record. For each item write the date, the server class, what happened, and Met, Failed or Not run. An item the maintainer accepts as not verified moves to "Known limitations" in [known-limitations.md](../known-limitations.md).

| Blocker | What to do | Result |
|---|---|---|
| Host keys and credentials | Connect and trust the fingerprint. Change the server's host key (keep a second SSH session open so you cannot lock yourself out), reconnect: the connection must be blocked, and replacing the pinned key must need the typed host name. Use a passphrase-protected key: prompt, wrong passphrase, saved passphrase, and the keychain prompt | Not run |
| Provisioning recovery | Run a verify-only re-run on an already provisioned server. Start a provisioning operation, drop the connection while it runs, reconnect: the state must be UnknownOutcome, nothing retried automatically, and Reconcile must resolve it | Not run |
| Application deployment | Deploy a Laravel app with a database. Deploy from a private repository with a deploy key. Redeploy, roll back, remove | Not run |
| Release build | On a clean macOS user, install the downloaded dry-run files as in [install.md](../install.md). Record the Gatekeeper steps and the keychain prompts | Not run |
| Monitoring, Logs, Terminal | Open each against the server: live metrics, journal and log reads with live tail and export, a terminal session with copy and paste | **Partly run:** Doctor's Monitoring and journal Logs ran (screenshots, 2026-11-30). Deploy's Terminal opened and ran commands, but see the defect above. Not run: live tail, export, the process list, pause and interval, the Terminal's resize, full screen and paste |
| Files | Browse, download, and in read and write mode upload, create a folder, rename and delete | **Partly run:** read-only browsing of `/var` (screenshot, 2026-11-30). Not run: download, upload, and every change |
| Tunnels | Start a tunnel to a service on the server (for example its web server on 127.0.0.1) and reach it from a local client | **Partly run:** a tunnel to a server port started and was listening (screenshot, 2026-11-30). Not run: a client connection through it |

## Not done yet

- The native windows of the release builds, checked while the maintainer operates them.
- A generated-app screenshot, and the Deploy Terminal screenshot once the Terminal defect is fixed.
- Live checks of the release blockers (runbook above).
- The downloaded-build check on a clean macOS user.

## Publication of v0.1.0 (2026-12-01)

- The tag `v0.1.0` points at `2af22d1`. Its Release workflow run was cancelled while the macOS job was queued (GitHub's macOS arm64 runners were short of capacity), and so was a second run on `main`.
- The release was created by hand on GitHub. Its description is `docs/release-notes.md`, and five files were attached from the `ossiframe-macos-aarch64` artifact of the successful dry run `46459981156` (commit `eeaf661`): the Doctor and Deploy `.dmg` and `.app.zip`, and `SHA256SUMS`.
- `eeaf661` and `2af22d1` differ only in `CHANGELOG.md` and `docs/release-notes.md`.
- The SHA-256 of each uploaded file, as GitHub reports it, equals the SHA-256 of the corresponding downloaded file.
- A stale local build of Deploy in `target/release/bundle/macos` was run by mistake while checking the release, and showed the old interface. After removing it, the `/Applications` copy of the release build was used. First launch showed the "Apple could not verify" prompt.
- Not done: a clean macOS user install, a record of the keychain prompts, and a download from the public release page in a logged-out session.
