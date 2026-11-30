---
inclusion: fileMatch
fileMatchPattern: ["modules/**", "examples/custom-module/**", "templates/**", "tools/ossiframe-cli/**", "apps/*/src/modules.ts", "apps/*/src-tauri/src/lib.rs"]
---
# Modules and the generator

Applies on top of `engineering.md` and `structure.md`.

## Module contract
- A module is a crate `ossiframe-mod-<id>` that implements `Module` from `ossiframe-core`, with an optional `ui/` folder. Its manifest lists only real dependencies on other module ids; the registry rejects missing ones and cycles.
- Dependency direction: a module depends on Core and on the modules its manifest names, never on an app and never on Deploy-only code from a Doctor-safe module.
- The manifest is metadata, not a sandbox. Safety comes from the commands the module builds and from the IPC commands an app registers.
- Read-only modules register operations and run with the `ReadOnly` executor. Mutating or interactive capability (root through `sudo -n`, terminal, files, tunnels, app deployment) lives in opt-in modules behind a generator flag and a cargo feature.

## Composition
- Doctor registers only read-only modules. CI and the Doctor boundary hook enforce this with `tools/check-doctor-boundary.sh` and the drift tests.
- A new module page needs a unique page id; `buildNav` refuses duplicates. A module that replaces another page declares `replaces`.

## Generator
- `tools/ossiframe-cli` is the only way generated projects change. Keep the catalog (`list --json`), presets and opt-in flags consistent with the module manifests.
- The managed files and the project record (`ossiframe.json`, schema 2) are a contract with existing projects. Changing them needs an explicit spec update.
- Template changes reach projects pinned to a new revision only. Verify generated apps from a published revision, as in `docs/verification/s12` and `s13`.
