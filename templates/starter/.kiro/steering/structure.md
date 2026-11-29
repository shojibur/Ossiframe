---
inclusion: always
---
# Structure

```text
src/                     React app: App.tsx, modules.ts (module pages), main.tsx
src/modules/<id>/        UI copied from a selected module (optional per module)
src-tauri/src/lib.rs     module registry and Tauri setup
src-tauri/build.rs       command list for the Tauri permission manifest
src-tauri/capabilities/  main.json, grants only the commands of the selected modules
ossiframe.json           project record: modules, opt-ins, pinned source
modules/<id>/            your own module crates (Rust)
packages/ui, client      vendored @ossiframe packages
.kiro/                   steering and skills for this app
```

- Do not edit `packages/` unless you intend to diverge from Ossiframe. Changes there are not synced anywhere.
- Add a catalog module with `ossiframe-cli add`, and your own with `ossiframe-cli new-module` (run from an Ossiframe checkout). They update `ossiframe.json`. Local modules are yours to edit. Use the `ossiframe-module` skill.
- A module crate depends on `ossiframe-core` only and is registered explicitly in `src-tauri/src/lib.rs`. Your own modules are reached through the shared `run_operation` command, or `poll_operation` for repeated reads. Do not add Tauri commands for them. Catalog modules with commands (opt-in or not) get theirs from the generator.
- Keep `capabilities/main.json` and the command list in `build.rs` in sync, and let the generator write them. The unit tests in `lib.rs` check this.
- Rust: kebab-case crate names, snake_case modules. Create a directory or crate only when it has real content.
