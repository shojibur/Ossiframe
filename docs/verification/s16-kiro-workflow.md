# S16 Kiro development workflow: verification

Status: **Implemented; partly verified.** Everything that can be checked without Kiro was run on macOS Apple Silicon on 2026-11-30. Nothing here was run inside Kiro itself, so whether Kiro triggers the hooks, includes the steering and loads the agents is **Not verified** (procedure at the end).

## Configuration against the Kiro documentation

Read from kiro.dev/docs (hooks, steering, custom agents, skills, specs/correctness) on 2026-11-30.

| Item | Documented | Used here |
| ---- | ---------- | --------- |
| Hook files | `.kiro/hooks/<name>.json`, `version: "v1"`, `hooks[]` with `name`, `trigger`, `matcher` (regex on the file path), `action.type` `command`, `timeout` in seconds | same |
| Hook trigger | PascalCase; the docs example is `PostFileSave` | `PostFileSave`. The documentation table says "File Save" and gives no identifier, so the exact name is **Not verified** |
| Hook input | JSON on STDIN; the docs do not name the field that holds the saved path | `lib.sh` accepts `file_path`, `filePath`, `path`, `file`, logs the keys received, and does nothing if there is no path |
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
| Rust hook on a documentation file, with no path in the event, with malformed JSON | exit 0, no action |
| Rust hook on an unformatted file | exit 1, summary on STDERR |

No hook changed a tracked file, and `shellcheck` is clean on every hook script. A scan of the hook scripts found no `ssh`, `curl`, `git commit`, `git push`, publish or deploy command; the validator keeps checking this. Hooks run cargo with `CARGO_NET_OFFLINE=true`.

## Steering

The validator checks the front matter, the manual workflow, every `#[[file:...]]` reference, and that each glob selects the files it is meant for and not others (patterns are translated by the validator, not by Kiro). Facts in the new files were checked against the repository: edition 2024, `safari16`, the 13 px base size, record schema 2. The four always-included files keep the architecture and security rules. **Not verified:** inclusion inside Kiro.

## Specialist agents

Kiro was not available here, so each definition was run by a Claude Code subagent that read the agent file and its resources and obeyed its rules and shell allow list. This tests what the agents ask for and what they find, not that Kiro loads them.

- **Security Reviewer**, on the uncommitted changes: no blocking findings. It compared `tools/check-doctor-boundary.sh` with the four CI steps it replaced (same seven patterns and messages, same failure behaviour, slightly stricter because it reports every match), found no network or write command in the hooks, and confirmed that Doctor's handler, `build.rs` and capability lists match. Three Low findings, all acted on: `docs/security.md` still named the four old CI jobs (fixed), hooks could reach the network through cargo (now offline), and the "no server access" claim was only a comment (the validator now checks it).
- **Module Architect**, on the module composition: no dependency-direction violation, no duplicate page id, Doctor registers only read-only modules. Findings for the maintainer (not changed, they concern application behavior):
  1. `apps/deploy/src-tauri/src/lib.rs` never registers `AppDeploy`, although the crate is a dependency and generated apps register it. **Verified by reading.** It is not known whether this is intended.
  2. `apps/deploy/src/modules.ts` `onConnected` calls the hooks of some modules only. Not confirmed whether the others need it.
  3. `examples/custom-module` is named `ossiframe-mod-ports-example`, exports no `hooks` and shows no `tauri` commands.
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

Also corrected in the skill: manual step 4 named the crate `ossiframe-mod-<id>`, but the generator names local crates after the id. **Not verified:** the fix in a standalone app, which needs the change published and a new revision. The skill's step 3 (a fake `Executor` test) and a run against a real server were not performed.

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

- A hook firing in Kiro, and the exact trigger name and path field Kiro uses.
- Steering inclusion, the manual `#release-readiness` workflow, and both agents loading in Kiro.
- The new CI step and the Doctor boundary script in GitHub Actions.
- The template fix in a standalone app from a published revision.

To verify in Kiro: open the project, ask the agent to edit a Rust file and then a documentation file, and read `target/kiro-hooks/*.log` (the first lines list the event keys Kiro sent); open a Rust file and a documentation file and check the steering list; type `#release-readiness` in chat; start each agent and ask it for a review. Record what happens here.
