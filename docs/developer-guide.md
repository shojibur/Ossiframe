# Developer guide

How to build Ossiframe, generate your own app, add modules and write a module of your own, without changing Core. For layers and crates see [architecture.md](architecture.md). For the threat model see [security.md](security.md). For what is not supported or not verified see [known-limitations.md](known-limitations.md).

Status: **Verified live** (2026-11-25, one Ubuntu 24.04 server): generated read-only apps in standalone mode, see [verification/s02-modules-and-generator.md](verification/s02-modules-and-generator.md). The tutorial below was run locally and **Not verified** against a server. Everything else in this guide is **Implemented** unless its own section links another record.

## Contents

- [Onboarding](#onboarding)
- [Module catalog](#module-catalog)
- [CLI reference](#cli-reference)
- [Custom module tutorial](#custom-module-tutorial)
- [Module UI contract](#module-ui-contract)
- [Core contract reference](#core-contract-reference)
- [Local mode and standalone mode](#local-mode-and-standalone-mode)
- [Opt-in modules in generated apps](#opt-in-modules-in-generated-apps)
- [Continuous integration](#continuous-integration)
- [Documentation site](#documentation-site)

## Onboarding

### Prerequisites
<!-- #region prerequisites -->

- Rust stable with `rustfmt` and `clippy`. `rust-toolchain.toml` selects them through rustup.
- Node.js 24 (the version CI uses) and pnpm 11 (`packageManager` in the root `package.json`). Install Rust with [rustup](https://rustup.rs). After installing Node, run `corepack enable` and pnpm picks the right version by itself.
- Tauri 2 prerequisites for macOS: Xcode Command Line Tools. See the official Tauri 2 prerequisites page for other systems.
- git. The primary development platform is macOS Apple Silicon.
<!-- #endregion prerequisites -->

### Clone, install, run
<!-- #region clone-install-run -->

```sh
git clone https://github.com/shojibur/Ossiframe
cd Ossiframe
pnpm install
pnpm run doctor                              # Doctor in development mode
pnpm --filter @ossiframe/deploy tauri dev    # Deploy in development mode
```

The first run compiles the Rust workspace and can take several minutes. Later runs are fast. Only connect to servers you are authorized to access. During development use disposable servers.
<!-- #endregion clone-install-run -->

### Required checks
<!-- #region required-checks -->

Run these before you finish a change. CI runs the same commands.

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm typecheck
pnpm lint
pnpm build            # production frontend builds
shellcheck tools/*.sh # when you change scripts
```

Release bundles are built with `tools/build-release.sh`, see [release.md](release.md).
<!-- #endregion required-checks -->

### Disk space

Cargo never deletes old build output, so `target/` keeps growing (often 10 to 30 GB for a Tauri app). `tools/clean-build.sh` deletes it but keeps the built `.app` bundles. `tools/clean-build.sh --all` deletes everything. When you test several generated apps, point them at one shared build directory (`CARGO_TARGET_DIR=~/.cache/ossiframe-target`) so compiled dependencies are reused, and delete it when done.

## Module catalog
<!-- #region module-catalog -->

The table is checked against `cargo run -q -p ossiframe-cli -- list --json` and the module crates. Run `list` for the current data.

Unless stated otherwise, operations take no arguments (pass `null`; anything else is rejected) and run as the SSH user without `sudo` through the `ReadOnly` executor. "Commands" are Tauri commands the generated app lists in its handler, build manifest and capability file.

| Module                | Depends on            | Operations                                                                                                                           | Commands                                                                                 | UI                                                                                                                                                      | Opt-in flag                                       |
| --------------------- | --------------------- | ------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------- |
| `linux-inventory`     | none                  | Eight: `server-info`, `services`, `listening-sockets`, `software`, `service-status`, `service-logs`, `nginx-error-log`, `http-check` | 0                                                                                        | Inventory page                                                                                                                                          | none                                              |
| `linux-audit`         | `linux-inventory`     | Eight scan steps, in order: `resources`, `services`, `network`, `software`, `ssh`, `firewall`, `updates`, `certificates`             | 2: `audit_build_report`, `audit_save_report` (reports saved through a dialog Rust opens) | Combined Overview that replaces the inventory page and keeps its id `linux-inventory`, plus Diagnostics, Security, Network, Services, Software, Reports | none                                              |
| `linux-monitoring`    | none                  | `sample`, `processes`                                                                                                                | 0                                                                                        | Monitoring page                                                                                                                                         | none                                              |
| `linux-logs`          | `linux-inventory`     | `journal`, `file`                                                                                                                    | 1: `logs_save`                                                                           | Logs page                                                                                                                                               | none                                              |
| `ai-assistant`        | `linux-inventory`     | none                                                                                                                                 | 10 `ai_*`                                                                                | Assistant page and assistant buttons                                                                                                                      | none (bring your own key)                         |
| `ubuntu-provisioning` | `linux-inventory`     | none. Runs commands as root through `sudo -n` in plans you approve                                                                   | 10 `provision_*` (from `ossiframe-desktop`)                                              | Provisioning pages                                                                                                                                      | `--enable-provisioning`                           |
| `app-deploy`          | `ubuntu-provisioning` | none. Creates, deploys, rolls back and removes applications through approved plans                                                   | 14 `app_*` (feature `tauri`)                                                             | Applications page                                                                                                                                       | `--enable-app-deploy` and `--enable-provisioning` |
| `ssh-terminal`        | none                  | none                                                                                                                                 | 6 `terminal_*`                                                                           | Terminal page                                                                                                                                           | `--enable-terminal`                               |
| `ssh-filesystem`      | none                  | none                                                                                                                                 | 8 read `files_*`, plus 5 write `files_*` with `--enable-file-write`                      | Files page                                                                                                                                              | `--enable-files`                                  |
| `ssh-tunnel`          | none                  | none                                                                                                                                 | 6 `tunnel_*`                                                                             | Tunnels page                                                                                                                                            | `--enable-tunnels`                                |
| `ports` (example)     | none                  | `listening-tcp`                                                                                                                      | 0                                                                                        | Ports page                                                                                                                                              | none. Added with `--with-example-module`          |

Dependencies are added automatically and ordered before the module that needs them. Opt-in modules are never added by a preset. `ssh-terminal`, `ssh-filesystem` and `ssh-tunnel` are never part of Doctor. Verification status per module is in [compatibility.md](compatibility.md) and [known-limitations.md](known-limitations.md).
<!-- #endregion module-catalog -->

## CLI reference
<!-- #region cli-reference -->

The generator is `tools/ossiframe-cli`. It runs from a checkout: `cargo run -p ossiframe-cli -- <command>`. A standalone binary is not distributed yet. Invalid input stops with a one-line error and writes nothing. The help text below is the output of `cargo run -q -p ossiframe-cli -- <command> --help`.

### new

```text
Generate a new Ossiframe app in <DIR> (absent or empty directory)
Usage: ossiframe-cli new [OPTIONS] [DIR]
Arguments:
  [DIR]  Target directory. Must be absent or empty
Options:
      --name <NAME>                Product name, for example "Acme Ops"
      --identifier <IDENTIFIER>    Reverse-DNS app identifier, for example dev.example.acme
      --preset <PRESET>            A module preset (see `list`). It never enables an opt-in flag
      --modules <MODULES>          Optional modules to include (comma separated), added to the preset
      --with-example-module        Include the example `ports` module as a local module crate
      --rev <REV>                  Ossiframe commit to pin (40-hex). Defaults to the local HEAD
      --ossiframe-local <PATH>     Use plain `path` dependencies on a local Ossiframe checkout (testing only)
      --enable-provisioning        Allow modules that run commands as root on servers (`ubuntu-provisioning`)
      --enable-terminal            Allow modules that open an interactive shell on servers (`ssh-terminal`)
      --enable-files               Allow modules that browse and transfer files over SFTP (`ssh-filesystem`)
      --enable-tunnels             Allow modules that forward local TCP ports over SSH (`ssh-tunnel`)
      --enable-file-write          Also generate the file write commands (upload, new folder, rename, delete). Needs --enable-files
      --enable-app-deploy          Allow the application deployment module (`app-deploy`). Needs --enable-provisioning too
      --allow-ossiframe-namespace  Allow identifiers under dev.ossiframe.*
      --interactive                Ask for every input in the terminal
      --dry-run                    Show what would be generated; write nothing
  -h, --help                       Print help
```

The name is 1 to 64 characters, starts with a letter and uses `A-Z a-z 0-9 space _ -`. The identifier is reverse-DNS with lowercase segments. Each opt-in flag is valid only together with its module, and the module is refused without its flag. With `--interactive`, each opt-in needs a typed `yes`, and the CLI prints the equivalent command and asks for confirmation before writing.

### list

```text
List the modules and presets
Usage: ossiframe-cli list [OPTIONS]
Options:
      --json  Print JSON instead of text
  -h, --help  Print help
```

Shows each module with its dependencies, capability, opt-in flag, command count and UI, then the presets.

### add

```text
Add catalog modules to a generated project
Usage: ossiframe-cli add [OPTIONS] <PROJECT> <MODULES>...
Arguments:
  <PROJECT>     The generated project (the folder with ossiframe.json)
  <MODULES>...  Module ids
Options:
      --enable-provisioning   Allow modules that run commands as root on servers (`ubuntu-provisioning`)
      --enable-terminal       Allow modules that open an interactive shell on servers (`ssh-terminal`)
      --enable-files          Allow modules that browse and transfer files over SFTP (`ssh-filesystem`)
      --enable-tunnels        Allow modules that forward local TCP ports over SSH (`ssh-tunnel`)
      --enable-file-write     Also generate the file write commands (upload, new folder, rename, delete). Needs --enable-files
      --enable-app-deploy     Allow the application deployment module (`app-deploy`). Needs --enable-provisioning too
      --accept-merged <PATH>  A managed file you merged by hand after a conflict (repeatable)
      --dry-run               Show what would change; write nothing
  -h, --help                  Print help
```

Dependencies are resolved again and opt-in modules need their flag, as in `new`.

### remove

```text
Remove modules from a generated project (local modules are only unregistered)
Usage: ossiframe-cli remove [OPTIONS] <PROJECT> <MODULES>...
Arguments:
  <PROJECT>     The generated project (the folder with ossiframe.json)
  <MODULES>...  Module ids
Options:
      --enable-provisioning   Allow modules that run commands as root on servers (`ubuntu-provisioning`)
      --enable-terminal       Allow modules that open an interactive shell on servers (`ssh-terminal`)
      --enable-files          Allow modules that browse and transfer files over SFTP (`ssh-filesystem`)
      --enable-tunnels        Allow modules that forward local TCP ports over SSH (`ssh-tunnel`)
      --enable-file-write     Also generate the file write commands (upload, new folder, rename, delete). Needs --enable-files
      --enable-app-deploy     Allow the application deployment module (`app-deploy`). Needs --enable-provisioning too
      --accept-merged <PATH>  A managed file you merged by hand after a conflict (repeatable)
      --dry-run               Show what would change; write nothing
  -h, --help                  Print help
```

`remove` refuses a module another module needs, and clears an opt-in when no remaining module needs it. For a local module or the copied `ports` example it only unregisters the module and keeps its source.

### new-module

```text
Create a local module in a generated project and register it
Usage: ossiframe-cli new-module [OPTIONS] --id <ID> <PROJECT>
Arguments:
  <PROJECT>  
Options:
      --id <ID>      Module id, for example acme-disk
      --name <NAME>  Display name. Defaults to the id
      --dry-run      Show what would change; write nothing
  -h, --help         Print help
```

Creates `modules/<id>/` (a crate with one read-only operation) and `src/modules/<id>/` (a page), and registers both. See the [tutorial](#custom-module-tutorial).

### recover

```text
Finish or discard an interrupted add, remove or new-module
Usage: ossiframe-cli recover [OPTIONS] <PROJECT>
Arguments:
  <PROJECT>  
Options:
      --release-lock  Remove a leftover lock. Only when no ossiframe-cli runs on this project
  -h, --help          Print help
```

Finishes an interrupted run when its staging is complete, and discards it when it is not.

### Presets

`--preset <name>` selects a module list, and `--modules` adds to it. The default is `minimal`.

| Preset     | Modules                                             |
| ---------- | --------------------------------------------------- |
| `minimal`  | none                                                |
| `monitor`  | `linux-monitoring`                                  |
| `observe`  | `linux-inventory`, `linux-monitoring`, `linux-logs` |
| `audit`    | `observe` plus `linux-audit`                        |
| `connect`  | `ssh-terminal`, `ssh-filesystem`, `ssh-tunnel`      |
| `operator` | `observe` plus `connect`                            |

Presets never enable opt-in flags. `connect` and `operator` still need `--enable-terminal`, `--enable-files` and `--enable-tunnels`, and the error names the missing flags.

### The project record

`new` writes `ossiframe.json` at the project root. It holds the inputs, not secrets. `add`, `remove` and `new-module` read it to render the project again.

| Field                | Meaning                                                                                                                                         |
| -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `schema`             | `2` for new records. Schema 2 adds `optIns.appDeploy`. Schema 1 records are still read and stay schema 1 unless application deployment is added |
| `generator`          | Version of the CLI that wrote it                                                                                                                |
| `name`, `identifier` | The product inputs                                                                                                                              |
| `source`             | `{ "kind": "git", "rev": "<40-hex>" }` or `{ "kind": "local", "path": "<checkout>" }`                                                           |
| `modules`            | Explicitly selected catalog modules. Dependencies are resolved again                                                                            |
| `exampleModule`      | The `ports` example is registered. Its copied source is developer-owned                                                                         |
| `localModules`       | Local modules: `id`, `crate`, `type`, `ui`                                                                                                      |
| `optIns`             | `provisioning`, `terminal`, `files`, `fileWrite`, `tunnels`, and `appDeploy` (schema 2, omitted when false)                                     |
| `managed`            | SHA-256 of each managed file and module folder as last written or accepted by the CLI. Folders end with `/`                                     |

Projects generated before `ossiframe.json` existed are refused. The record is validated, and every path the CLI reads or writes must stay inside the project with no symlink component.

### Managed files

The managed files are `package.json`, `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`, `src/App.tsx`, `src/modules.ts`, `OSSIFRAME-LICENSE` and the copied `src/modules/<catalog module>/` folders. A change touches only the files whose generated output differs between the old and the new selection. Your edits to other files, and to managed files whose output does not change, are kept.

### Conflicts

A managed file that you changed and that the update also changes is a conflict. The CLI writes nothing except a proposal `<file>.ossiframe-new`, and never overwrites an existing proposal.

1. Merge the proposal into the file by hand, keeping your changes.
2. Delete the `.ossiframe-new` file.
3. Rerun the same command with `--accept-merged <file>` for each merged file.

For the security files (`src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`) a merge is accepted only if its declarations equal the proposal's:

- the complete capability structure (identifier, windows, webviews, local and remote access, platforms and permissions; only `description` is ignored);
- the build command list;
- the handler commands, module registrations and plugins;
- the Ossiframe and plugin dependencies.

Otherwise the CLI prints what is missing and what is extra, and changes nothing. A changed copied module folder cannot be merged: restore it from version control first.

### Staging, lock and recovery

- Each change takes an exclusive `.ossiframe.lock`, stages everything in `.ossiframe-staging/` with a journal, applies it, and writes `ossiframe.json` last.
- If a run is interrupted, `recover <project>` finishes it when staging is complete, or discards it when it is not.
- If the lock was left behind and no CLI is running, use `recover <project> --release-lock`.
- Each staged step records the destination's original hash and the intended hash. Applying or replaying a step checks that the staged content matches the intended hash and that staging has no symlinks.
- If you changed a destination after staging, the step refuses to overwrite or remove it. Move your change aside and run `recover` again, or delete `.ossiframe-staging/` and rerun the command.

### Pinned checkout

- A Git-pinned project needs the Ossiframe checkout to be clean (no uncommitted changes) and at the pinned commit. Otherwise the CLI refuses.
- A local-mode project must point at the checkout you run the CLI from.
- Changing the pin is not supported.

### Local modules and dry runs

Local modules (from `new-module`) and the copied `ports` example are developer-owned. The CLI never rewrites their source, and `remove` keeps it. `--dry-run` on `new`, `add`, `remove` and `new-module` shows the resolved modules and the files that would change, and writes nothing.
<!-- #endregion cli-reference -->

## Custom module tutorial
<!-- #region custom-module-tutorial -->

This tutorial was run end to end on a checkout of this repository. It builds `acme-disk`, a module with one read-only operation that reports the use of the root filesystem. You need the [prerequisites](#prerequisites) and a checkout. Below, `$OSSIFRAME` is the path of that checkout.

### 1. Generate an app
<!-- #region _1-generate-an-app -->

```sh
cd $OSSIFRAME
cargo run -q -p ossiframe-cli -- new /tmp/acme --name "Acme Ops" \
  --identifier dev.example.acme --preset observe --ossiframe-local $OSSIFRAME
```

`--ossiframe-local` uses path dependencies on your checkout. That is right for development, and wrong for sharing the app (see [Local mode and standalone mode](#local-mode-and-standalone-mode)).
<!-- #endregion _1-generate-an-app -->

### 2. Create the module

```sh
cargo run -q --manifest-path $OSSIFRAME/Cargo.toml -p ossiframe-cli -- \
  new-module /tmp/acme --id acme-disk --name "Acme Disk"
```

The CLI writes the module crate and page, and registers them:

| Path in the app                                                            | Content                                                         |
| -------------------------------------------------------------------------- | --------------------------------------------------------------- |
| `modules/acme-disk/Cargo.toml`, `modules/acme-disk/src/lib.rs`             | The Rust module with one operation, `uptime` (runs `uptime -p`) |
| `src/modules/acme-disk/index.ts`, `src/modules/acme-disk/AcmeDiskPage.tsx` | The page                                                        |
| `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src/modules.ts`           | Dependency, `.register(acme_disk::AcmeDisk)` and the UI import  |
| `ossiframe.json`                                                           | The `localModules` entry                                        |

### 3. Change the operation

Edit `modules/acme-disk/src/lib.rs`:

- Rename the operation to `root-usage` in `OPERATIONS` and in the check at the top of `run`.
- Run another fixed command: `CommandSpec::new("df", &["-P", "/"], TIMEOUT)`.
- Reject arguments: `if !args.is_null() { return Err(OperationError::InvalidArguments(...)) }`. Rename `_args` to `args`.
- Parse the output into a small struct (`size_kib`, `used_kib`, `use_percent`), and return an error for output you cannot parse. The parser reads the second line of `df -P /`, whose fields are `Filesystem 1024-blocks Used Available Capacity Mounted on`.
- Add unit tests for the parser with a valid line and malformed lines.

The command stays a fixed program with fixed arguments, so no user text reaches a shell.

### 4. Adjust the page

Edit `src/modules/acme-disk/AcmeDiskPage.tsx`: change the result interface to `{ observedAt, sizeKib, usedKib, usePercent }`, call `api.runOperation<RootUsage>(serverId, "acme-disk", "root-usage", null)`, and show the values as text in the `KeyValue` rows. The `id` in `index.ts` stays `acme-disk`, the Rust module id.

### 5. Check it

```sh
cd /tmp/acme
pnpm install
pnpm exec tsc --noEmit
pnpm exec vite build
(cd src-tauri && cargo check && cargo test)
(cd modules/acme-disk && cargo test && cargo clippy -- -D warnings && cargo fmt)
```

Observed result: `pnpm install` finished, `tsc` exited 0, `vite build` succeeded, `pnpm lint` exited 0, `cargo check` and `cargo test` in `src-tauri` passed, and the module's `cargo test` passed (3 tests: the manifest check and two parser tests). `cargo fmt --check` first reported a long line in the edited `lib.rs`. `cargo fmt` fixed it. The module crate is its own Cargo workspace (`[workspace]` in its `Cargo.toml`), so run its checks inside `modules/acme-disk/`. When many generated apps share one `CARGO_TARGET_DIR`, cargo waits for the build-directory lock, so run the steps one after the other.

The first build of `src-tauri` compiles the whole dependency tree and takes a few minutes. This tutorial did not run the app against a server. A module is not done until it works against a real, authorized server, so run `pnpm tauri dev`, connect to a disposable server and open the page.

### 6. Remove the module

```sh
cargo run -q --manifest-path $OSSIFRAME/Cargo.toml -p ossiframe-cli -- remove /tmp/acme acme-disk
```

Output: `Unregistered the local module 'acme-disk'. Its source is yours and was kept: modules/acme-disk/ and src/modules/acme-disk/.` The dependency, registration and UI import are gone from `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs` and `src/modules.ts`, and both source folders remain. To remove it for good, delete the two folders yourself.
<!-- #endregion custom-module-tutorial -->

## Module UI contract
<!-- #region module-ui-contract -->

A module UI folder (`src/modules/<id>/index.ts`) exports the following. `src/modules.ts` imports each folder and composes the sidebar. The types are in `packages/ui/src/module-ui.ts`.

| Export                  | Meaning                                                                                                                                       |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `moduleUi: ModuleUi`    | One page. Or                                                                                                                                  |
| `moduleUis: ModuleUi[]` | Several pages                                                                                                                                 |
| `hooks`                 | Optional `{ onStale, onConnected, onRemoved }`, each called with a server id                                                                  |
| `replaces: string[]`    | Page ids of other modules that this module's pages replace. `linux-audit` replaces `linux-inventory`, and its combined Overview keeps that id |

`ModuleUi` fields:

| Field     | Meaning                                                                                                   |
| --------- | --------------------------------------------------------------------------------------------------------- |
| `id`      | The Rust module id, or `<id>/<page>` for several pages                                                    |
| `title`   | Page title                                                                                                |
| `Page`    | Component receiving `{ serverId, connected }`                                                             |
| `group`   | Sidebar group heading. Pages without one are listed at the top level                                      |
| `section` | Pages with the same `section` become one sidebar entry titled by the section, and their pages become tabs |
| `icon`    | A `lucide-react` icon for the entry                                                                       |
| `offline` | The page works without a connection (it shows saved data), so it renders while disconnected               |

- Duplicate page ids are an error. The shell throws `Duplicate module page id "<id>"` instead of choosing one.
- Render remote output as text.
- `AssistButton` (`@ossiframe/ui`) offers "Analyze with AI" from any page. It renders nothing unless the app wraps its UI in the provider from the `ai-assistant` module UI, so pages do not depend on that module.
<!-- #endregion module-ui-contract -->

## Core contract reference
<!-- #region core-contract-reference -->

Source: `crates/ossiframe-core/src`. Core has no knowledge of any specific server software.

| Item               | Contract                                                                                                                                                                                                                                                                                                                                                                  |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Module` (trait)   | `manifest() -> ModuleManifest`, `operations() -> &'static [OperationInfo]`, and `async run(operation, args, ctx) -> Result<serde_json::Value, OperationError>`. `run` is called only with an id listed in `operations()`. The module validates `args` itself                                                                                                              |
| `ModuleManifest`   | `id: ModuleId`, `name`, `version`, `description`, `dependencies: Vec<ModuleId>`. Metadata, not a sandbox                                                                                                                                                                                                                                                                  |
| `OperationInfo`    | `id: &'static str`, `description: &'static str`                                                                                                                                                                                                                                                                                                                           |
| `OperationContext` | `exec: &dyn Executor`, `cancel: &CancelToken`, `observed_at` (RFC 3339, set by the dispatcher). The only way an operation reaches a server                                                                                                                                                                                                                                |
| `CommandSpec`      | A program, arguments, a timeout, a `Privilege` and optional stdin. Built with `CommandSpec::new(program, &[args], timeout)` (user), `privileged` (root, absolute program path) or `run_as` (another user, absolute path). Every word is quoted, there is no shell syntax. Stdin is at most 1 MiB (`MAX_STDIN_BYTES`), is never serialized, and is never in `Debug` output |
| `Privilege`        | `User` (the SSH login user), `Root` (`sudo -n`), `RunAs(LinuxUserName)` (`sudo -n -u <user>`, never root)                                                                                                                                                                                                                                                                 |
| `Executor` (trait) | `async run(&CommandSpec, &CancelToken) -> Result<ExecResult, ExecError>`. `ExecResult` has `exit`, `stdout`, `stderr` and `truncated`                                                                                                                                                                                                                                     |
| `ReadOnly`         | An executor wrapper that refuses every privilege other than `Privilege::User` (so `Root` and `RunAs`) with `ExecError::PrivilegeDenied`. It guards only code that is handed the wrapper. It does not stop a user-level command from changing state, and it is not a sandbox                                                                                               |
| `Registry`         | `Registry::builder().register(module)....build()`. Refuses duplicate ids, missing dependencies, dependency cycles and duplicate operations. `run` dispatches only to a listed operation of a registered module                                                                                                                                                            |
| `OperationError`   | `InvalidArguments(String)`, `Exec(ExecError)` (converted with `?`), `Failed(String)` (a short, redacted message, never raw command output)                                                                                                                                                                                                                                |

An `ExecError` other than `PrivilegeDenied` means the outcome is unknown: the remote process may still run, so do not retry automatically.
<!-- #endregion core-contract-reference -->

## Local mode and standalone mode
<!-- #region local-mode-and-standalone-mode -->

The generated `src-tauri/Cargo.toml` gets Ossiframe from one of two sources.

- **Standalone (default).** Git dependencies on one exact commit of `https://github.com/shojibur/Ossiframe`. The commit is `--rev`, or `HEAD` of the checkout. With no `--rev`, the generator refuses a checkout with uncommitted changes. It does no network access, so the commit must already be pushed to the public repository, or `cargo build` in the generated app fails. A standalone app built from a published revision was verified to build, connect and show inventory on a real server (see [verification/s02-modules-and-generator.md](verification/s02-modules-and-generator.md)).
- **Local (`--ossiframe-local <path>`).** Plain `path` dependencies into your checkout, for local testing only. The generator prints a warning. The paths exist only on your machine, so switch to a published `rev` before you share the app. A working local build does not show that the standalone build works.

An explicit `--rev` must be compatible with the current generator, the frontend packages and the starter template. The generator copies `@ossiframe/ui`, `@ossiframe/client` and the template from your checkout, and the Rust crates come from the pinned commit. Use a commit from the same checkout version unless you have verified the combination. The two frontend packages are copied into the app's `packages/` and are not published to npm.
<!-- #endregion local-mode-and-standalone-mode -->

## Opt-in modules in generated apps
<!-- #region opt-in-modules-in-generated-apps -->

Opt-in modules change what the app can do on a server, so the generator needs the matching flag and refuses the flag without its module. Presets never imply a flag. Doctor includes none of them. Wiring in the generated app:

- **Provisioning** (`--enable-provisioning`): enables the `provisioning` feature of `ossiframe-desktop`, registers the module, calls `provisioning::setup` and lists the ten `provision_*` commands. Without the flag, no `provision_*` command exists and `run_operation` rejects `Privilege::Root` and `Privilege::RunAs`. Mutating work belongs in the plan, approval and operation engine, not in `run_operation`.
- **App deployment** (`--enable-app-deploy` with `--enable-provisioning`): `app-deploy` registers its `app_*` commands behind its `tauri` feature, and its setup registers the provisioning engine with the application-aware provisioner, so an app has one engine and one activity registry. App types (Laravel, generic PHP, static) are data plus step builders inside the module. App code, Composer and Artisan run as the app's Linux user through `Privilege::RunAs`, never as root.
- **Terminal** (`--enable-terminal`): enables the module's `tauri` feature and the `terminal` transport, and calls `ossiframe_mod_ssh_terminal::commands::setup` after `tauri_support::setup`. See ADR-0008.
- **Files** (`--enable-files`): the eight read commands. `--enable-file-write` adds the five write commands and the module's `write` feature, and requires `--enable-files`. Sessions start read-only. See ADR-0009.
- **Tunnels** (`--enable-tunnels`): local TCP forwarding bound to 127.0.0.1. `ossiframe_desktop::tunnels::Tunnels` is a public Rust API that an app can use with the `tunnels` feature, without the module's UI. See ADR-0010.
- **AI assistant** (`ai-assistant`, no flag): the app passes an explicit `Vec<ToolSpec>` to `ossiframe_mod_ai_assistant::commands::setup(app, tools)` after `tauri_support::setup`. Nothing is a tool by default. Each `ToolSpec` names a registered `(module, operation)` pair, says whether it is sensitive, and carries an argument schema. The owning module still validates arguments, and calls run through the read-only executor. Its `records` feature, which lets "Diagnose failure" read operation records, is enabled only together with `--enable-provisioning`. See [security.md](security.md) for what is sent to the provider.

The module catalog above lists the commands each one adds. Verification status of each is in [known-limitations.md](known-limitations.md).
<!-- #endregion opt-in-modules-in-generated-apps -->

## Continuous integration

`.github/workflows/ci.yml` runs on every pull request, on every push to `main` and when the release workflow calls it. A push that changes only `docs/`, root `*.md`, `.kiro/specs/` or `LICENSE` skips it; pull requests and releases always run it in full. Template Markdown under `templates/` still triggers it, because the generator embeds it.

The `checks` job runs on a macOS Apple Silicon runner: version consistency (`tools/check-version.sh`), `cargo fmt --check`, clippy with and without all features, `cargo test --workspace --all-features`, `cargo check` of Doctor and Deploy separately, the Doctor guards, `pnpm typecheck` and `pnpm lint`. `tools/check-kiro-config.sh` validates the `.kiro/` configuration (hooks, steering, agents), and `tools/check-recipes.sh` checks the application recipes on the Modules page against the generator, in both generation modes, with `--dry-run` and by generating into a temporary folder. The Doctor guards run as `tools/check-doctor-boundary.sh` and fail if Doctor depends on a mutating module (`app-deploy`, `ubuntu-provisioning`), the terminal, SFTP or tunnel modules, or enables the `terminal`, `sftp`, `files`, `forward` or `tunnels` features. The `audit` job runs in parallel on a Linux runner: `cargo audit --deny warnings` (reviewed exceptions in `.cargo/audit.toml`) and `pnpm audit --prod`. The `shellcheck` job checks every tracked `*.sh` file. Every job has a timeout.

On pushes only, the `generated-projects` job generates four apps outside the checkout, in standalone mode pinned to the pushed commit:

| App         | Modules                                                                   |
| ----------- | ------------------------------------------------------------------------- |
| `readonly`  | `linux-inventory`                                                         |
| `provision` | `linux-inventory`, `ubuntu-provisioning` with `--enable-provisioning`     |
| `assistant` | `ai-assistant`                                                            |
| `tools`     | `linux-monitoring`, `linux-logs`, `ssh-terminal` with `--enable-terminal` |

It checks that `readonly` exposes no provisioning, AI, terminal or log-export command and no xterm dependency, that `provision` has exactly ten provisioning commands in `lib.rs`, `build.rs` and the capability file, that `assistant` has exactly ten AI commands and no provisioning, and that `tools` has the six terminal commands and `logs_save` and no provisioning. Then it runs `cargo check`, `pnpm install`, `pnpm typecheck` and `pnpm build` in each app.

`.github/workflows/windows.yml` is a separate build check for Windows x64. It runs on pushes to `main` that change code (the same path filter as CI), and on demand. For Doctor and Deploy it runs `cargo check` and `tauri build --no-bundle`, and it runs the `ossiframe-cli` tests as information only. It is not part of the release and publishes nothing; a manual run keeps the unsigned `.exe` files for 7 days. Windows is not a supported platform ([known-limitations.md](known-limitations.md)).

`.github/workflows/docs.yml` builds this documentation with VitePress and deploys it to GitHub Pages at <https://shojibur.github.io/Ossiframe/>. It runs on pushes to `main` that change `docs/`, and on demand. It builds no app and is not part of CI or the release.

## Documentation site

The Markdown in `docs/` is the only source. The site adds a home page and topic pages that include sections of the guides through `#region` and `#endregion` HTML comments, so each section is written once. Links to files outside `docs/`, to folders and to the verification records point to GitHub.

```sh
pnpm docs:dev       # local site with live reload
pnpm docs:build     # production build in docs/.vitepress/dist; fails on dead links
pnpm docs:preview   # serve the production build
```

When you move or rename a heading that a topic page includes, keep its region marker with it.

## Read more

- [architecture.md](architecture.md), [security.md](security.md), [roadmap.md](roadmap.md)
- [verification/s02-modules-and-generator.md](verification/s02-modules-and-generator.md)
- `templates/starter/README.md`, the README of a generated app
