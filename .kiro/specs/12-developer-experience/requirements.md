# Requirements Document
## Introduction
S12 improves the repository-local generator: module discovery, presets, an interactive mode, adding and removing modules in generated projects, and custom module scaffolding. Standalone distribution is deferred. These requirements are derived from `design.md`.
## Glossary
- **Project record**: `ossiframe.json` in a generated project.
- **Managed file**: a generated file whose content depends on the module selection, with its hash recorded in the Project record.
- **Opt-in flag**: `--enable-provisioning`, `--enable-terminal`, `--enable-files`, `--enable-file-write` or `--enable-tunnels`.
## Requirements
### Requirement 1: Minimal by default
1. `new` without modules or a preset SHALL still generate an app with no modules.
2. No command SHALL enable an Opt-in flag implicitly.
### Requirement 2: Discovery
1. `list` SHALL show every catalog module with its id, name, description, dependencies, required Opt-in flag, capabilities, command count and UI page, and the presets; `--json` SHALL give the same data as JSON.
2. `--dry-run` on `new`, `add`, `remove` and `new-module` SHALL show the resolved modules, the required flags and the files to be written or removed, and SHALL write nothing.
### Requirement 3: Presets and interactive generation
1. `--preset` SHALL expand to a fixed module list (`minimal`, `monitor`, `observe`, `audit`, `connect`, `operator`) combined with `--modules`, and SHALL NOT enable any Opt-in flag; the modules it includes SHALL still require their flags.
2. `new --interactive` SHALL prompt for every input, ask for each Opt-in flag separately with a typed `yes`, print the equivalent non-interactive command, and ask for confirmation before writing. It SHALL refuse when stdin is not a terminal.
3. No new dependency SHALL be added for prompts.
### Requirement 4: Project record
1. `new` SHALL write a Project record with the inputs, the source, the opt-ins and the hashes of Managed files and copied module folders. It SHALL contain no secrets.
2. `add`, `remove` and `new-module` SHALL refuse projects without a valid record. For Git-pinned projects they SHALL require a CLI checkout without uncommitted changes whose HEAD equals the recorded rev; for Local_Mode projects, the recorded path SHALL be this checkout.
3. Records SHALL be validated (schema, names, ids, source, managed paths), and every path read or written SHALL stay inside the project with no symlink component.
### Requirement 5: Adding and removing modules
1. `add` SHALL resolve dependencies and enforce Opt-in flags as `new` does.
2. `remove` SHALL refuse to remove a module that a remaining module depends on, and SHALL clear an Opt-in flag when no remaining module needs it.
3. After `add` or `remove`, the Managed files SHALL equal those of a fresh `new` with the same selection.
4. A Managed file or module folder whose output changes and whose project copy is neither the old nor the new output SHALL NOT be overwritten or deleted. The command SHALL write nothing else, list the conflicts, and write proposals as `<file>.ossiframe-new`, refusing if a proposal already exists.
5. After a manual merge, `--accept-merged <path>` SHALL accept a merged file only if its security declarations (capability permissions, build command list, handler commands, module registrations and plugins, Ossiframe and plugin dependencies) equal those of the new output.
6. Mutating commands SHALL take an exclusive project lock, stage all changes with a journal before applying them, write `ossiframe.json` last, and `recover` SHALL finish or discard an interrupted update.
### Requirement 6: Custom module scaffolding
1. `new-module` SHALL create a local module crate with one read-only operation and a UI page from a dedicated template, and SHALL register it through the Project record.
3. Local module source and UI SHALL be developer-owned: never rendered again after creation, and kept when the module is removed (removal only unregisters it).
2. It SHALL validate the id, refuse catalog ids and existing folders, and generate no privileged command or Opt-in.
### Requirement 7: Distribution
1. Standalone CLI distribution SHALL be deferred, and the docs SHALL show how to run the CLI from a checkout.
### Requirement 8: Verification
1. Unit tests SHALL cover the record, the refusals, re-render equality, dependency and flag handling, presets, interactive prompts, scaffolding and dry runs.
2. An end-to-end sequence (`new` with a preset, `add`, `remove`, `new-module`) SHALL build after each step outside the repository, and a hand-edited Managed file SHALL make the next `add` refuse.
