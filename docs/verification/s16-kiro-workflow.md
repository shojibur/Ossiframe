# S16 Kiro development workflow: verification

Status: **Implemented; partly verified in Kiro.** There are two kinds of evidence here, kept apart on purpose:

- **Kiro execution evidence**: records written by Kiro itself, read from its session log on the maintainer's machine (`~/.kiro/sessions`). The log comes from the Kiro session that built this workflow on 2026-11-30. It was not produced by the tests below.
- **Synthetic tests**: scripts run by hand (or by a Claude Code session) outside Kiro, on macOS Apple Silicon, on 2026-11-30. They show the scripts and rules are correct; they do not show that Kiro uses them.

## Kiro execution evidence

| Item | What Kiro recorded | Verdict |
| ---- | ------------------ | ------- |
| All four hooks trigger from agent edits | 14 `ContextualHookInvoked` records, all with status `completed`: documentation 3, Rust 4, Doctor boundary 2, module composition 2, and 3 for a temporary probe hook Kiro created and deleted | **Verified** |
| Real event format | A probe hook captured the STDIN JSON (206 bytes): `session_id`, `hook_event_name` = `PostFileSave`, `cwd`, `file_path` (an absolute path) | **Verified.** The trigger name and the field name `file_path` match the scripts. Matchers see absolute paths |
| Hook failure feedback | The probe was changed to print to STDERR and exit 1. The record for that run is still `completed`, and the log does not show what the agent was told | **Not verified** whether Kiro shows a failing hook to the agent |
| Conditional steering | Two `steering_inclusion` records: `frontend.md` and `rust.md` | **Partly verified.** No record exists for `modules.md` or `documentation.md` |
| `#release-readiness` | no invocation recorded (only the request text that mentions it) | **Not verified** |
| Specialist agents | `ossiframe-security-reviewer` ran once as a Kiro sub-agent, with its shell rules enforced: 3 commands were blocked as `Blocked by a permission rule (deny shell …)`, others ran. The run was cancelled before it produced a report. `ossiframe-module-architect` has no record | **Partly verified:** loading and permission enforcement for one agent. Its usefulness in Kiro is **not verified**, and the Module Architect was never run in Kiro |

What the real run found, and what changed because of it:

1. **The deny rule `*tauri*` blocked the reviewer from reading `src-tauri`.** All three blocked commands were reads of `apps/doctor/src-tauri/...`; the agent even tried `src-t[a]uri` to get around it. The rule matched any command containing the word. It is now `tauri *` and `cargo tauri*` in both agents, and `tools/check-kiro-config.sh` rejects any deny rule shaped like `*word*`.
2. The captured event confirmed the open questions in the first version of this record (trigger name, path field).

## Fixes from this review (synthetic tests, re-run after the changes)

| Finding | Change | Result |
| ------- | ------ | ------ |
| A hook with no path in the event reported success (`ok (no file)`) | `lib.sh` records `NO_PATH`. The Rust hook falls back to the Rust files git reports as changed and **fails with exit 1** if there are none. The other hooks do not depend on the path, so they run their full check, and the summary says no path was received | Fallback found and tested a changed file (rustfmt and the owning crate's tests ran). No path and no changed file: exit 1 |
| The Rust hook skipped the tests of `ossiframe-doctor`, `ossiframe-deploy` and `ossiframe-cli`, assuming other hooks cover them. Those hooks match only some files, so edits to other files in those crates ran nothing | The Rust hook now runs the owning crate's tests for every crate, and for a deleted file | `apps/doctor/src-tauri/src/lib.rs` and `tools/ossiframe-cli/src/plan.rs` both ran their crate's tests |
| The Doctor boundary hook missed files the drift tests depend on | Matcher extended: `tauri_support.rs`, `ipc.rs`, `provisioning/commands.rs`, every `modules/*/src/commands.rs`, any `Cargo.toml` | Validator samples in both path forms |
| Functions called through the `step` helper are reported as unreachable by older shellcheck versions (CI runs an older one than the local 0.11) | The three functions are now called directly (`step_result`), with no `disable=SC2329` comments | Clean on shellcheck 0.11. **Not verified** on the CI version: see CI below |
| Steering said the SSH exceptions were two (terminal, filesystem) and that Ossiframe builds "desktop and CLI applications" | `engineering.md` lists three (adds `ssh-tunnel`, ADR-0010); `product.md` says desktop applications and describes `ossiframe-cli` as the generator | Checked against ADR-0010 and the product docs |

## CI (GitHub Actions, commit `5f96a77`)

| Workflow / job | Result |
| -------------- | ------ |
| CI, Checks (macOS), including the new "Kiro configuration" and "Doctor dependency boundary" steps | success |
| CI, Generated projects (standalone) | success |
| CI, Dependency audit | success |
| CI, **shellcheck** (Ubuntu) | **failure.** The annotation shows only the exit code and the logs need a login. The likely cause is the unreachable-function reports described above; this is **not confirmed**. The change above removes that pattern but has not run in CI |
| Windows build check | success |
| Docs | success |

The commit before it (`96be7ec`) failed CI on the timestamp ordering test, fixed in `0404954`.

## Configuration against the Kiro documentation

Read from kiro.dev/docs (hooks, steering, custom agents, skills, specs/correctness) on 2026-11-30.

| Item | Documented | Used here |
| ---- | ---------- | --------- |
| Hook files | `.kiro/hooks/<name>.json`, `version: "v1"`, `hooks[]` with `name`, `trigger`, `matcher` (regex on the file path), `action.type` `command`, `timeout` in seconds | same |
| Hook trigger | PascalCase; the docs example is `PostFileSave` | `PostFileSave`. Confirmed by Kiro's own event (`hook_event_name`) |
| Hook input | JSON on STDIN; the docs do not name the field that holds the saved path | Kiro sends `file_path` (absolute). `lib.sh` also accepts `filePath`, `path` and `file`, and logs the keys it received |
| File hooks | run only for the agent's own edits, not for saves in the editor | documented in the design |
| Agents | `.kiro/agents/<name>.md` (Markdown with YAML front matter) or `.json`; `tools`, `excludedTools`, `includeMcpJson`, `includePowers`, `resources` (`file://`, 32 files, 100000 characters), `permissions.rules` | same. Resources: 12 files / 45229 characters and 9 files / 74914 characters |
| Steering | `inclusion: always \| fileMatch \| manual \| auto`, `fileMatchPattern` string or array, `#[[file:path]]`, manual files run as `#name` | same. Custom agents do not load steering on their own, so the agents list it as resources |
| Skills | `.kiro/skills/<name>/SKILL.md`, `name` equal to the folder, `description` at most 1024 characters | the starter skill follows it |

## Validator

`tools/check-kiro-config.sh` (new, runs in CI): ok for 4 hooks, 9 steering files, 2 agents and the starter skill. It found one real defect in the first draft: three hook matchers started with a literal `/`, so they matched only absolute paths and would never fire for workspace-relative ones. The matchers now start with `(^|/)`, and the validator tests every sample path in both forms.

## Hooks (run as scripts with synthetic `PostFileSave` events)

| Case | Result |
| ---- | ------ |
| Rust hook, `crates/ossiframe-desktop/src/store.rs` | exit 0, 12 s (rustfmt, then the crate's tests) |
| Doctor boundary hook, `apps/doctor/src-tauri/capabilities/main.json` | exit 0, 16 s (JSON, dependency guard, Doctor and Deploy drift tests) |
| Module composition hook, `apps/deploy/src/modules.ts` | exit 0, 6 s (catalog, generator tests, Deploy typecheck) |
| Documentation hook, `docs/index.md` | exit 0, 18 s (consistency checks, site build) |
| Documentation hook again within 2 minutes | exit 0, 0 s, build skipped |
| Rust hook on a documentation file | exit 0, no action (not a Rust file) |
| Rust hook with no path in the event or malformed JSON | **changed after the Kiro review:** it no longer reports success; see the fixes table above |
| Rust hook on an unformatted file | exit 1, summary on STDERR |

No hook changed a tracked file, and `shellcheck` is clean on every hook script. A scan of the hook scripts found no `ssh`, `curl`, `git commit`, `git push`, publish or deploy command; the validator keeps checking this. Hooks run cargo with `CARGO_NET_OFFLINE=true`.

## Steering

The validator checks the front matter, the manual workflow, every `#[[file:...]]` reference, and that each glob selects the files it is meant for and not others (patterns are translated by the validator, not by Kiro). Facts in the new files were checked against the repository: edition 2024, `safari16`, the 13 px base size, record schema 2. The four always-included files keep the architecture and security rules. Kiro's own log confirms inclusion for `frontend.md` and `rust.md` only (see above).

## Specialist agents

Kiro was not available here, so each definition was run by a Claude Code subagent that read the agent file and its resources and obeyed its rules and shell allow list. This tests what the agents ask for and what they find, not that Kiro loads them.

- **Security Reviewer**, on the uncommitted changes: no blocking findings. It compared `tools/check-doctor-boundary.sh` with the four CI steps it replaced (same seven patterns and messages, same failure behaviour, slightly stricter because it reports every match), found no network or write command in the hooks, and confirmed that Doctor's handler, `build.rs` and capability lists match. Three Low findings, all acted on: `docs/security.md` still named the four old CI jobs (fixed), hooks could reach the network through cargo (now offline), and the "no server access" claim was only a comment (the validator now checks it).
- **Module Architect**, on the module composition: no dependency-direction violation, no duplicate page id, Doctor registers only read-only modules. Findings for the maintainer (not changed, they concern application behavior):
  1. `apps/deploy/src-tauri/src/lib.rs` never registers `AppDeploy`, although the crate is a dependency and generated apps register it. **Verified by reading.** It is not known whether this is intended.
  2. `apps/deploy/src/modules.ts` `onConnected` calls the hooks of some modules only. Not confirmed whether the others need it.
  3. `examples/custom-module` is named `ossiframe-mod-ports-example`, exports no `hooks` and shows no `tauri` commands.
- In Kiro itself the Security Reviewer ran once and was cancelled before a report, and its `*tauri*` deny rule blocked it from `src-tauri` (fixed, see above). The Module Architect never ran in Kiro.
- Both reviewers said the definitions were unclear in places (the Architect may not run the CLI, "Doctor-safe" was undefined, the Security Reviewer had no checklist for CI and hook scripts). The definitions now say so.

## Starter skill `ossiframe-module`

Generated a standalone app pinned to the published revision `96be7ec0` and followed the skill.

| Step | Result |
| ---- | ------ |
| `ossiframe-cli new-module` in the dirty checkout | refused: uncommitted changes. Intended; the skill now says a clean checkout at the pinned revision is needed |
| `new-module --id uptime --name Uptime` from a clean checkout at the pinned revision | created and registered the module; **the generated crate did not compile** (`E0428: the name Uptime is defined multiple times`). The template defined a private `struct Uptime`, which collides with a module named like the example operation, the name the skill itself uses |
| The skill's own `Uptime` example, copied into the module | `cargo check` and `cargo clippy -- -D warnings` pass |
| Frontend of that app | `pnpm typecheck`, `pnpm lint`, `pnpm build` pass |
| After the fix (`templates/module/src/lib.rs`: private type renamed `OperationOutput`), a new app from the fixed templates in local mode | `cargo check`, `cargo test -p uptime` (1 passed), `cargo clippy -- -D warnings`, `pnpm typecheck`, `pnpm lint`, `pnpm build` all pass |
| Regression test `a_module_named_like_the_example_operation_still_compiles` | `ossiframe-cli`: 101 passed |

Also corrected in the skill: manual step 4 named the crate `ossiframe-mod-<id>`, but the generator names local crates after the id. Verified against the published revision `5f96a77` (the first revision containing the fix): a standalone app pinned to that commit, `new-module --id uptime --name Uptime` from a clean checkout of it, then `cargo check`, `cargo test -p uptime` (1 passed), `cargo clippy -- -D warnings`, `pnpm typecheck`, `pnpm lint` and `pnpm build` all pass; the generated module defines `OperationOutput` and no second `Uptime`. The skill's step 3 (a fake `Executor` test) and a run against a real server were not performed.

## Property-based testing proposal

Proposal only, in `.kiro/specs/16-kiro-workflow/design.md`; no repository code or dependency changed. A scratch crate outside the repository (std only, fixed seeds, the real `ossiframe-core`) gave:

| Property | Result |
| -------- | ------ |
| P1 quoting round trip through `/bin/sh`, 3000 random argument lists from a hostile alphabet (quotes, `$()`, backticks, newlines, Unicode, leading dashes) | 0 failures |
| Same harness with deliberately broken quoting | 1566 of 3000 failed, so the property detects the bug |
| P2 NUL in an argument is rejected | holds |
| P4 and P5, 20000 random graphs (14121 valid, 4047 cyclic, 1832 with a missing dependency) against an independent oracle: order valid, independent of registration order, correct error kind, selection equals requested plus transitive dependencies | 0 failures |

Limits: the shell was macOS `/bin/sh`, not every login shell a server may use. The generator's own resolution (`plan`) was not prototyped. Kiro's property-based testing is documented as optional and IDE-only, and the documentation names no library, so Option B would need that confirmed.

## Required checks (local, 2026-11-30)

`tools/check-version.sh`, `tools/check-kiro-config.sh`, `tools/check-doctor-boundary.sh`, `shellcheck` on every shell script, `cargo fmt --check`, clippy with and without all features (`-D warnings`), `pnpm typecheck`, `pnpm lint` and `pnpm docs:build` all pass. `cargo test --workspace --all-features`: 815 passed, 0 failed.

## Not verified

- How Kiro shows a failing hook (exit 1, STDERR) to the agent.
- Steering inclusion for `modules.md` and `documentation.md`, and the manual `#release-readiness` workflow.
- Both agents completing a review in Kiro (the Security Reviewer's only Kiro run was cancelled; the Module Architect never ran there). The reviews described above were run by Claude Code sessions following the definitions.
- Whether the hook and agent changes made in this review behave as intended inside Kiro; they were tested only as scripts and with the validator.
- The shellcheck job on CI with the new scripts.

To verify in Kiro: save a Rust file through the agent, a documentation file and a capability file, and read `target/kiro-hooks/*.log`; make a hook exit 1 on purpose and note what the agent is shown; open `modules/` and `docs/` files and check the steering list; type `#release-readiness`; run each agent on a real review and let it finish. Record what happens here.
