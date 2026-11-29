# Design Document: Developer Experience and Module Management (S12)
## Overview
S12 makes the repository-local generator (`tools/ossiframe-cli`) easier to use and lets a generated project change its modules later. Generated apps stay minimal by default, every opt-in flag stays explicit, and no security boundary changes.

| Item | Recommendation |
|---|---|
| Module discovery and dependency information | **Do.** `list` command, and `--dry-run` on every command |
| Application composition presets | **Do.** `--preset`, which only expands to a module list and never implies an opt-in flag |
| Interactive generator | **Do, small.** `new --interactive` with plain stdin prompts; no prompt library |
| Adding and removing modules | **Do.** `add` and `remove`, based on a project record. They refuse to overwrite files the developer changed |
| Custom module scaffolding | **Do.** `new-module` creates a local module crate and UI from the existing `ports` example and registers it through the same record |
| Standalone CLI distribution | **Defer** (reasons below) |
## What exists
- **Commands:** one `new` subcommand (clap). Validation is in `validate.rs`, the catalog and resolution in `plan.rs`, token rendering in `render.rs`, and atomic writing in `write.rs` (temporary sibling directory, then rename).
- **Catalog:** compiled in. Each entry reads its manifest (id, name, description, dependencies) from the module crate, and booleans mark the opt-ins (`privileged`, `terminal`, `files`, `tunnels`). The `check_*` functions enforce each flag.
- **Selection-dependent output:**
  - `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`;
  - `src/modules.ts`, `OSSIFRAME-LICENSE` and `README.md`;
  - the copied `src/modules/<id>/` UI folders and, for the example, `modules/ports/`.
- **No record:** a generated project does not record its inputs, so nothing can safely re-render it.
- **The generator is repository-local:** it reads templates, module UIs and `packages/` from the checkout it was built in.
## Decisions
| Decision | Choice | Why | Rejected |
|---|---|---|---|
| Project record | `new` writes `ossiframe.json`. It holds schema version 1; the generator version; name and identifier; the source (git rev, or local path in Local_Mode); explicit modules; local modules; opt-ins (provisioning, terminal, files, file write, tunnels); and the SHA-256 of every managed file and copied module folder as written. No secrets | Needed to re-render safely; small, reviewable, diffable | Parsing generated Rust; no record |
| Managed files | The selection-dependent files: `package.json`, `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`, `src/App.tsx`, `src/modules.ts` and `OSSIFRAME-LICENSE`, plus copied catalog module UI folders `src/modules/<id>/`. A command renders the old selection and the new selection into staging and touches only paths whose output differs. For each such path: if the project copy equals the old output it is replaced; if it equals the new output nothing is needed; otherwise it is a conflict. Developer edits to managed files whose output does not change are kept | Never clobber developer changes | Three-way merge; overwriting |
| Revision match | For a Git-pinned project, the CLI checkout must have no uncommitted changes (`git status --porcelain` empty) and its HEAD must equal the recorded rev; otherwise the command refuses. For a Local_Mode project, the recorded path must be this checkout. Changing the pin is out of scope | Generated code compiles against the pinned API | Rendering with newer templates |
| `list` | Prints each catalog module: id, name, description, dependencies, which flag it needs (if any), what it can do (root via sudo, shell, file access and writes, port forwarding, AI provider calls), Tauri command count, and whether it has a UI page. Also prints the presets. `--json` gives machine-readable output | Discovery from the single source of truth | A separate catalog file |
| `--dry-run` | On `new`, `add`, `remove` and `new-module`: prints the resolved modules (with added dependencies), the required flags, and the files that would be written or removed. Writes nothing | Shows dependency effects before acting | — |
| Presets | `--preset` expands to a module list only: `minimal` (none, the default), `monitor` (linux-monitoring), `observe` (linux-inventory, linux-monitoring, linux-logs), `audit` (observe plus linux-audit), `connect` (ssh-terminal, ssh-filesystem, ssh-tunnel), `operator` (observe plus connect). Presets never enable an opt-in flag: `connect` and `operator` still need `--enable-terminal`, `--enable-files` and `--enable-tunnels`, and the error names them. `--modules` adds to a preset | Composition without weakening opt-ins | Presets that turn flags on |
| Interactive `new` | `new --interactive` asks for the directory, name, identifier and preset or modules (with `list`-style descriptions). Each opt-in is asked separately, with what it allows and a typed `yes`. It then prints the equivalent non-interactive command and asks for confirmation. It refuses when stdin is not a terminal. Plain `std::io` lines; the prompt logic reads from an injected reader so it is unit-tested | Helps first use; no dependency; scriptable equivalent shown | `dialoguer` or `inquire` (new dependencies) |
| `add` and `remove` | `add <project> <module>... [--enable-*]` and `remove <project> <module>...`. Resolution and flag checks reuse `plan.rs`. Remove refuses a module that a remaining module depends on. Removing the last module that needs a flag clears that opt-in. A copied catalog UI folder is deleted only if its tree hash is unchanged, otherwise it is a conflict. Removing a local module (scaffolded, or the `ports` example) only unregisters it: its source and UI stay, and the command says where. File write for `ssh-filesystem` changes only through remove and add | Reuses the existing checks; no silent capability change | Editing Cargo or Rust files with ad-hoc patches |
| `new-module` | `new-module <project> --id <id> [--name <name>]` validates the id like `ModuleId` and refuses catalog ids and existing folders. It creates `modules/<id>/` (Cargo.toml, `src/lib.rs` with one read-only operation using a structured `CommandSpec`) and `src/modules/<id>/` (a UI page) from a small dedicated template in `templates/module/`, rendered with the existing token engine. The `ports` example is a 500-line socket parser, so it is a poor starting point. The module is added to `localModules`, which registers it. The new source is developer-owned from then on: it is never rendered again or recorded as managed. No opt-in or privilege is generated | One template, already maintained; registration without hand edits | A second template set; generating privileged code |
| Local modules in rendering | A local module renders as a path dependency `../modules/<id>`, a `.register(..)` line and, if it has a UI, a `modules.ts` import, exactly like the example module today. The renderer never copies or rewrites a local module after it exists | Smallest change | — |
| Standalone distribution | Deferred. The CLI depends on the checkout at runtime, and its catalog uses path dependencies. A standalone binary needs embedded templates (a build script or an `include_dir`-style dependency), a published Ossiframe release to pin, and signed release builds. That fits after the S06 `v0.1.0` release. Until then the docs show `cargo run -p ossiframe-cli -- …` from a checkout | Avoids shipping a binary whose templates drift from the pinned crates | `cargo install --git` (relies on a cached checkout path) |
| Dependencies | None new. `serde`, `serde_json` and `sha2` are already in `Cargo.lock` and are added to the CLI crate only | Steering | Prompt, diff or template crates |
| Existing projects | Projects generated before S12 have no `ossiframe.json`. `add`, `remove` and `new-module` refuse them with a message; regenerate or edit by hand | Pre-release; keeps the code small | An "adopt" heuristic |
## Updating a project safely
- **Lock.** A mutating command creates `.ossiframe.lock` exclusively (O_EXCL) and removes it at the end. If the lock exists, the command refuses: another CLI is running, or a run crashed. `recover` handles the second case.
- **Stage, then apply.**
  - Every new file and folder is written under `.ossiframe-staging/` first, with a journal of the steps (write, create folder, delete). A `READY` marker is added only after staging is complete.
  - Applying renames each staged entry into place. Deleted entries move into staging and are removed at the end.
  - `ossiframe.json` is written last, through a temporary file and a rename, and then staging and the lock are removed.
- **Step integrity.**
  - Every step records the destination's original hash (`from`) and the intended hash (`sha`).
  - A step whose destination already has `sha` is done. Otherwise the staged content must hash to `sha`, reached without symlinks, and the destination must still have `from`.
  - Anything else is a change made after staging: the step refuses, and nothing is overwritten or removed.
- **Recovery.** `recover <project>`:
  - with `READY` present, it finishes the journal, which is idempotent because each step checks whether it already happened, and then writes `ossiframe.json`;
  - without `READY`, it discards staging and the project is unchanged;
  - it then removes the lock.
  - Other commands refuse while staging exists.
- **Conflicts.**
  - A conflicted path gets a proposal `<file>.ossiframe-new`, created exclusively. If a proposal already exists the command refuses and lists it; it never overwrites one.
  - When conflicts exist, nothing else is written.
  - The developer merges by hand, deletes the proposal and reruns the same command with `--accept-merged <path>` for each merged file.
- **Accepting a merge.**
  - For security declaration files the CLI compares the declarations in the merged file with those of the new output:
    - `capabilities/main.json`: the complete JSON structure with keys sorted (identifier, windows, webviews, local, remote, platforms, permissions as a set); only `description` and `$schema` are ignored;
    - `build.rs`: the command list;
    - `src-tauri/src/lib.rs`: the `generate_handler!` command names, the `.register(..)` modules and the `.plugin(..)` calls;
    - `src-tauri/Cargo.toml`: the `ossiframe-*` and `tauri-plugin-*` dependency lines with their features.
  - The merge is accepted only if they are equal; otherwise the command refuses and prints what is missing and what is extra.
  - Other managed files are accepted as merged, and the command says so.
  - An accepted file's hash is recorded.
- **Record and path validation.**
  - `ossiframe.json` must be a regular file (not a symlink) with schema 1, a valid name and identifier, catalog module ids, valid local module ids, crate and type names, and a source that is a 40-hex rev or an absolute path.
  - Managed paths must come from the fixed list or be `src/modules/<catalog id>/`.
  - Every component of every path the CLI reads or writes must be inside the project and must not be a symlink. Tree hashes refuse symlinks.
## Security boundaries kept
- Opt-in flags, the per-module refusal messages and the capability rendering stay as they are. `add` needs the same flags as `new`, and presets never imply them.
- Generated Tauri capabilities and handlers are still produced only by the renderer from the catalog. The generated app's own drift tests keep checking them after every re-render.
- Doctor is unaffected: it is not a generated app.
- `new-module` generates a read-only operation without `sudo`, and no IPC beyond module operations.
- `ossiframe.json` contains no secrets, keys, host names or credentials.
## Verification
- **Unit tests:**
  - record round-trip;
  - refusal on a changed managed file, with `.ossiframe-new` written and nothing else changed;
  - refusal on rev mismatch;
  - `add` and `remove` re-render, with output equal to a fresh `new` for the same selection;
  - remove refused for a module another depends on;
  - removing the last opt-in module clears its flag, and its commands vanish from handler, `build.rs` and capability;
  - presets do not imply flags;
  - interactive prompts from a scripted reader, including the typed `yes`;
  - `new-module` id validation and registration;
  - `--dry-run` writes nothing.
- **End to end, outside the repository with `--ossiframe-local`:**
  - `new --preset observe`, then `add ssh-tunnel --enable-tunnels`, then `remove ssh-tunnel`, then `new-module acme-disk`. The project builds (pnpm typecheck, vite build, cargo check, the generated app's tests) after each step.
  - A hand edit to `src-tauri/src/lib.rs` makes the next `add` refuse.
- No live server checks: S12 changes no remote behavior.
## Review decisions
- S12 is approved.
- `ossiframe.json` stays at the project root.
- `operator` stays, and `monitor` and `connect` are added. Presets never enable opt-in flags.
- Standalone distribution is deferred.
- Corrections after source review: recovery verifies original and intended hashes, staged content and staging symlinks; the capability check compares the complete JSON structure.
- Safety details added at review:
  - the conflict workflow;
  - checked security declarations;
  - staging, the lock, recovery, and the record written last;
  - developer-owned local modules;
  - record and path validation, including symlinks;
  - a clean matching checkout;
  - proposals are never overwritten.
