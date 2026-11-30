# Design Document

## Files

| Path | Purpose |
| ---- | ------- |
| `.kiro/steering/{product,engineering,tech,structure}.md` | `inclusion: always`: architecture, security, stack, layout |
| `.kiro/steering/{rust,frontend,modules,documentation}.md` | `inclusion: fileMatch`, only for the matching files |
| `.kiro/steering/release-readiness.md` | `inclusion: manual`, run with `#release-readiness`; embeds `docs/release.md` |
| `.kiro/hooks/*.json` | four hooks, `version: v1`, trigger `PostFileSave`, action `command` |
| `.kiro/hooks/scripts/*.sh` | the hook commands and `lib.sh` (shared helpers) |
| `.kiro/agents/*.md` | two custom agents (Markdown with YAML front matter) |
| `tools/check-doctor-boundary.sh` | the Doctor dependency guard, shared by CI and the hook |
| `tools/check-kiro-config.sh` | validates all of the above without Kiro; runs in CI |

## Hooks

| Hook | Matches | Runs | Cost |
| ---- | ------- | ---- | ---- |
| Rust formatting and targeted tests | `*.rs` | `rustfmt --check` on that file, `cargo test -p <owning crate>` for every crate, apps and generator included (a repeat of another hook's tests costs seconds; a skipped test costs a missed regression) | seconds to a minute |
| Doctor security boundary | app `capabilities/`, `build.rs`, `lib.rs`, `tauri.conf.json`, the command lists the drift tests compare (`tauri_support.rs`, `ipc.rs`, `provisioning/commands.rs`, `modules/*/src/commands.rs`), `dispatch.rs`, `activity.rs`, `executor.rs`, any `Cargo.toml` | JSON validity, `tools/check-doctor-boundary.sh`, Doctor and Deploy drift tests | about 15 s |
| Module composition and generator | module manifests and UI entry, app `modules.ts`, templates, generator | `ossiframe-cli list --json` checks, generator tests, `pnpm typecheck` of the app whose page list changed | about 10 s |
| Documentation | `docs/**`, root Markdown | IP address, home path and `#region` checks, then `pnpm docs:build` (skipped for 2 minutes after a success) | about 20 s, then 0 s |

Matchers start with `(^|/)`, so they work for absolute and workspace-relative paths. Kiro's event is JSON on STDIN with `session_id`, `hook_event_name` (`PostFileSave`), `cwd` and `file_path` (absolute), captured by a probe hook in a real Kiro session. `lib.sh` also accepts `filePath`, `path` and `file`, and logs the keys it received.

A missing path never counts as success. The Rust hook falls back to the Rust files git reports as changed and fails (exit 1) if there are none. The other three hooks do not depend on the path, so they run their full check and report that no path arrived. Kiro runs file hooks only for the agent's own edits, not for saves in the editor.

## Agents

Both are read-only: `tools: [read, shell]`, `excludedTools: [write, web]`, shell allow list of git inspection, `grep`, `cargo tree` and `cargo metadata`, and deny rules for git writes, deletion, `ssh`, `curl`, package managers, builds and the apps. Deny patterns are anchored (`tauri *`, never `*tauri*`): an unanchored pattern blocked the reviewer from reading `src-tauri` in a real Kiro run. Kiro does not load steering into a custom agent on its own, so each lists the steering files and documents it needs under `resources`.

## Validation

`tools/check-kiro-config.sh` checks hook schema, executable commands, matchers against sample paths in both path forms, forbidden commands in hook scripts, steering front matter and globs, agent restrictions and resource limits, and skill names. It checks the configuration against the documentation; it cannot show that Kiro triggers a hook.

## Property-based testing proposal (needs approval)

Current policy (`engineering.md` Quality, specs 01, 02 and 04): small plain unit tests only, no property-testing framework. This proposal changes nothing until the maintainer approves it.

### Properties

Written as Kiro Correctness would extract them from EARS requirements ("For any ... the system SHALL ...").

- **P1 Quoting round trip.** For any valid program and any argument list without NUL, a POSIX shell given `CommandSpec::to_command_line()` passes exactly those words as argv. Source: `ossiframe-core/src/command.rs`. Today: one fixed hostile set (`hostile_arguments_survive_a_real_shell`).
- **P2 NUL and leading dash.** For any argument containing NUL, or any program starting with `-`, construction fails.
- **P3 Privilege prefix.** For any command, `User` lines have no `sudo`, `Root` lines start with the fixed `sudo -n --`, `RunAs` lines with `sudo -n -u <user> --`.
- **P4 Dependency resolution.** For any set of manifests without duplicates, missing dependencies or cycles, `Registry::resolve` returns every module once, after all its dependencies, and the result does not depend on registration order. For any set with a missing dependency or a cycle, it fails with that error.
- **P5 Selection.** For any acyclic set and any requested ids, `resolve_selection` returns exactly the requested modules plus their transitive dependencies. The generator's `plan` resolution should satisfy the same property.

### Options

| Option | Dependency | Policy change |
| ------ | ---------- | ------------- |
| **A. Seeded loops** (recommended): a small SplitMix64 generator and an independent oracle in the existing test modules, fixed seeds, a few thousand cases | none | one sentence in `engineering.md`: seeded randomized tests are allowed for quoting and dependency resolution, still no framework |
| **B. `proptest` as a dev-dependency**: shrinking, regression files | one dev-dependency, reviewed per `tech.md` | lift "no property-testing framework" for those two areas |

### Kiro Correctness workflow

1. Add the properties above to the requirements of a spec as EARS statements. Kiro extracts them into the design phase (per the Kiro docs, in the IDE only).
2. Implement the tests by hand (Option A) or let Kiro generate them (Option B).
3. Run them locally with `cargo test -p ossiframe-core`; they are optional in Kiro and run only when chosen.
4. A failing property is a finding: decide whether to fix the code, the test or the requirement, and record a counterexample as a plain unit test.

### Prototype

A scratch crate outside the repository (std only, fixed seeds, real `ossiframe-core`) checked P1, P2, P4 and P5 (results in the verification record). It also checked that P1 fails when the quoting is broken on purpose.
