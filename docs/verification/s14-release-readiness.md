# S14 Documentation and Release Readiness: verification

Status: **In progress.** This file records the documentation checks and the visual review. Screenshots, live blocker checks and the release dry run are not done yet.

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

## Not done yet

- The native windows of the release builds, checked while the user operates them.
- Screenshots: **pending**. The README keeps its placeholders until the user captures them from release builds connected to real servers.
- Live checks of the release blockers in `docs/known-limitations.md`.
- Release dry run and the downloaded-build check on a clean macOS user.
