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
| Managed files | The selection-dependent files listed above. `add`, `remove` and `new-module` re-render them from the updated record. A file whose current hash differs from the recorded one is never overwritten. The command stops before writing anything, lists the changed files, and writes the proposed version next to each as `<file>.ossiframe-new` for a manual merge. Writes use the existing temporary-file-and-rename pattern, file by file, after all checks pass | Never clobber developer changes | Three-way merge; overwriting |
| Revision match | `add`, `remove` and `new-module` require the CLI checkout to be at the recorded rev (or the project to be in Local_Mode). Otherwise they refuse: the templates must match the pinned Ossiframe crates. Changing the pin is out of scope | Generated code compiles against the pinned API | Rendering with newer templates |
| `list` | Prints each catalog module: id, name, description, dependencies, which flag it needs (if any), what it can do (root via sudo, shell, file access and writes, port forwarding, AI provider calls), Tauri command count, and whether it has a UI page. Also prints the presets. `--json` gives machine-readable output | Discovery from the single source of truth | A separate catalog file |
| `--dry-run` | On `new`, `add`, `remove` and `new-module`: prints the resolved modules (with added dependencies), the required flags, and the files that would be written or removed. Writes nothing | Shows dependency effects before acting | — |
| Presets | `--preset` expands to a module list only: `minimal` (no modules, the default), `observe` (linux-inventory, linux-monitoring, linux-logs), `audit` (observe plus linux-audit), `operator` (observe plus ssh-terminal, ssh-filesystem, ssh-tunnel). Opt-in modules in a preset still need their flags; the error names the missing flags. `--modules` adds to a preset | Composition without weakening opt-ins | Presets that turn flags on |
| Interactive `new` | `new --interactive` asks for the directory, name, identifier and preset or modules (with `list`-style descriptions). Each opt-in is asked separately, with what it allows and a typed `yes`. It then prints the equivalent non-interactive command and asks for confirmation. It refuses when stdin is not a terminal. Plain `std::io` lines; the prompt logic reads from an injected reader so it is unit-tested | Helps first use; no dependency; scriptable equivalent shown | `dialoguer` or `inquire` (new dependencies) |
| `add` and `remove` | `add <project> <module>... [--enable-*]` and `remove <project> <module>...`. Resolution and flag checks reuse `plan.rs`. Remove refuses a module that a remaining module depends on. Removing the last module that needs a flag clears that opt-in. A copied UI folder is deleted only if its tree hash is unchanged; otherwise the command refuses. File write for `ssh-filesystem` changes only through remove and add | Reuses the existing checks; no silent capability change | Editing Cargo or Rust files with ad-hoc patches |
| `new-module` | `new-module <project> --id <id> --name <name>` validates the id like `ModuleId`, refuses catalog ids and existing folders, and creates `modules/<id>/` (Cargo.toml, `src/lib.rs` with one read-only operation using a structured `CommandSpec`, and a `ui/` page) from `examples/custom-module` with names substituted. It adds the id to `localModules` and re-renders the managed files, so the module is registered. No opt-in or privilege is generated; privileged commands need the developer's own code and review | One template, already maintained; registration without hand edits | A second template set; generating privileged code |
| Local modules in rendering | The renderer's existing example-module path is generalized from "the ports example" to "every local module in the record" | Smallest change | — |
| Standalone distribution | Deferred. The CLI depends on the checkout at runtime, and its catalog uses path dependencies. A standalone binary needs embedded templates (a build script or an `include_dir`-style dependency), a published Ossiframe release to pin, and signed release builds. That fits after the S06 `v0.1.0` release. Until then the docs show `cargo run -p ossiframe-cli -- …` from a checkout | Avoids shipping a binary whose templates drift from the pinned crates | `cargo install --git` (relies on a cached checkout path) |
| Dependencies | None new. `serde`, `serde_json` and `sha2` are already in `Cargo.lock` and are added to the CLI crate only | Steering | Prompt, diff or template crates |
| Existing projects | Projects generated before S12 have no `ossiframe.json`. `add`, `remove` and `new-module` refuse them with a message; regenerate or edit by hand | Pre-release; keeps the code small | An "adopt" heuristic |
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
## Open questions for review
1. Is `ossiframe.json` at the project root the right name and place (alternative: `.ossiframe/project.json`)?
2. Are the presets right, or should `operator` be dropped so presets contain no opt-in modules?
3. Is deferring standalone distribution until after the `v0.1.0` release acceptable?
