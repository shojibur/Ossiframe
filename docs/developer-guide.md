# Developer quick-start

Generate your own desktop app for managing Linux servers over SSH, optionally add modules, and write your own module without changing Ossiframe Core.

Status: generated apps were verified against one real Ubuntu 24.04 server (read-only), in local mode and in standalone mode built from a published revision. Verification covers that one server and macOS Apple Silicon. See `docs/verification/s02-modules-and-generator.md` for what has been observed.

## Prerequisites

- Rust (stable, via rustup), Node.js and pnpm, git.
- Tauri 2 system prerequisites for your OS (see the official Tauri docs). The primary development platform is macOS Apple Silicon.
- A checkout of this repository. The generator is repository-local: you run it from the checkout.

## Generate an app

Run from the repository root. `<dir>` must be absent or empty.

```sh
# Minimal app: no modules, shows profile, endpoint, connection state and pinned fingerprint
cargo run -p ossiframe-cli -- new ../acme-min \
  --name "Acme Min" --identifier dev.example.acme-min

# With the linux-inventory module and the example ports module
cargo run -p ossiframe-cli -- new ../acme-ops \
  --name "Acme Ops" --identifier dev.example.acme-ops \
  --modules linux-inventory --with-example-module

# With the linux-audit module (linux-inventory is added automatically)
cargo run -p ossiframe-cli -- new ../acme-audit \
  --name "Acme Audit" --identifier dev.example.acme-audit \
  --modules linux-audit
```

Flags of `new`:

| Flag                       | Meaning                                                                                                                                                                                                                                                                                                                                 |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--name`                   | Product name, 1 to 64 chars, starts with a letter (`A-Z a-z 0-9 space _ -`).                                                                                                                                                                                                                                                            |
| `--identifier`             | Reverse-DNS id such as `dev.example.acme`. Lowercase segments. `dev.ossiframe.*` is refused unless `--allow-ossiframe-namespace`.                                                                                                                                                                                                       |
| `--modules a,b`            | Optional modules (comma separated). Today: `linux-inventory`, `linux-audit`, `linux-monitoring`, `linux-logs`, `ai-assistant`, `ubuntu-provisioning` with `--enable-provisioning`, `ssh-terminal` with `--enable-terminal`, `ssh-filesystem` with `--enable-files`, and `ssh-tunnel` with `--enable-tunnels` (see [Module catalog](#module-catalog)). Required dependencies are added automatically. Default is none. |
| `--enable-provisioning`    | Required to include `ubuntu-provisioning`, and valid only together with it. Off by default.                                                                                                                                                                                                                                             |
| `--enable-terminal`        | Required to include `ssh-terminal` (an interactive shell on servers, ADR-0008), and valid only together with it. Off by default.                                                                                                                                                                                                        |
| `--enable-files`           | Required to include `ssh-filesystem` (SFTP file browser and transfers, ADR-0009), and valid only together with it. Off by default.                                                                                                                                                                                                      |
| `--enable-tunnels`         | Required to include `ssh-tunnel` (local TCP port forwarding over SSH, ADR-0010), and valid only together with it. Off by default. |
| `--enable-app-deploy` | Required to include `app-deploy` (application deployment, S05), together with `--enable-provisioning`; valid only with the module. Off by default. |
| `--enable-file-write`      | Also generate the file write commands (upload, new folder, rename and move, delete). Valid only together with `--enable-files`. Off by default.                                                                                                                                                                                          |
| `--with-example-module`    | Copies the example `ports` module into `<dir>/modules/ports/`.                                                                                                                                                                                                                                                                          |
| `--rev <40-hex>`           | Ossiframe commit to pin. Default: `HEAD` of this checkout.                                                                                                                                                                                                                                                                              |
| `--ossiframe-local <path>` | Use path dependencies on a local Ossiframe checkout. Cannot be combined with `--rev`.                                                                                                                                                                                                                                                   |

Invalid input stops with a one-line error and writes nothing.

## Discover modules, presets and dry runs
The generator runs from a checkout of this repository: `cargo run -p ossiframe-cli -- <command>`. A standalone binary is not distributed yet.
- `list` shows every module with its dependencies, what it can do, the opt-in flag it needs, its command count and whether it has a UI page, followed by the presets. `list --json` prints the same data as JSON.
- `--preset <name>` selects a module list: `minimal` (none, the default), `monitor`, `observe`, `audit`, `connect` or `operator`. `--modules` adds to it.
- **Presets never enable opt-in flags.** `connect` and `operator` still need `--enable-terminal`, `--enable-files` and `--enable-tunnels`, and the error names the missing flags.
- `--dry-run` on `new`, `add`, `remove` and `new-module` shows the resolved modules and the files that would change, and writes nothing.
- `new --interactive` asks for each input in the terminal. Each opt-in needs a typed `yes`. It prints the equivalent command and asks for confirmation before writing.
```sh
cargo run -p ossiframe-cli -- list
cargo run -p ossiframe-cli -- new ../acme --name "Acme" --identifier dev.example.acme --preset observe --dry-run
cargo run -p ossiframe-cli -- new --interactive
```
## Change modules in a generated project
`new` writes `ossiframe.json` at the project root: the inputs, the pinned Ossiframe source, the opt-ins and the hashes of the selection-dependent files. It holds no secrets.
```sh
cargo run -p ossiframe-cli -- add ../acme ssh-tunnel --enable-tunnels
cargo run -p ossiframe-cli -- remove ../acme ssh-tunnel
cargo run -p ossiframe-cli -- new-module ../acme --id acme-disk --name "Acme Disk"
```
- **Which files change.**
  - The managed files are `package.json`, `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`, `src/App.tsx`, `src/modules.ts`, `OSSIFRAME-LICENSE` and the copied `src/modules/<catalog module>/` folders.
  - A change touches only those whose generated output differs between the old and the new selection. Your edits to other files, and to managed files whose output does not change, are kept.
- **Same rules as `new`.** Dependencies are resolved, and opt-in modules need their flag. `remove` refuses a module another module needs, and clears an opt-in when no module needs it any more.
- **Pinned checkout.**
  - A Git-pinned project needs this checkout to have no uncommitted changes and to be at the pinned commit; otherwise the CLI refuses.
  - A Local_Mode project must point at this checkout.
  - Changing the pin is not supported. Projects generated before `ossiframe.json` existed are refused.
- **Local modules are yours.** `new-module` creates `modules/<id>/` (a crate with one read-only operation) and `src/modules/<id>/` (a page) and registers the module. The CLI never rewrites them. `remove` only unregisters a local module, or the copied `ports` example, and keeps its source.
- **Safe updates.**
  - Each change takes an exclusive `.ossiframe.lock`, stages everything in `.ossiframe-staging/` with a journal, applies it, and writes `ossiframe.json` last.
  - If a run is interrupted, `recover <project>` finishes it when staging is complete, or discards it when it is not.
  - If the lock was left behind and no CLI is running, use `recover <project> --release-lock`.
- **Recovery never overwrites your changes.**
  - Each staged step records the destination's original hash and the intended hash.
  - Applying or replaying a step checks that the staged content matches the intended hash and that staging has no symlinks.
  - If you changed the destination after staging, the step refuses to overwrite or remove it. Move your change aside and run `recover` again, or delete `.ossiframe-staging/` and rerun the command.
- **Paths are checked.** The record is validated. Every path the CLI reads or writes must stay inside the project with no symlink component.
### Resolving conflicts
A managed file that you changed and that the update also changes is a conflict. The CLI writes nothing except a proposal `<file>.ossiframe-new`, and never overwrites an existing proposal.
1. Merge the proposal into the file by hand, keeping your changes.
2. Delete the `.ossiframe-new` file.
3. Rerun the same command with `--accept-merged <file>` for each merged file.

For the security files (`src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`), a merge is accepted only if its declarations equal the proposal's:
- the complete capability structure (identifier, windows, webviews, local and remote access, platforms and permissions; only `description` is ignored);
- the build command list;
- the handler commands, module registrations and plugins;
- the Ossiframe and plugin dependencies.

Otherwise the CLI prints what is missing and what is extra, and changes nothing. A changed copied module folder cannot be merged: restore it from version control first.

## Module catalog

The `linux-inventory`, `linux-audit` and `ports` operations are read-only, take no arguments (pass `null`; anything else is rejected) and use predefined commands without `sudo`. `ubuntu-provisioning` is different: see below.

| Module                                     | Depends on        | Operations                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| ------------------------------------------ | ----------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `linux-inventory`                          | none              | `server-info` (hostname, OS, kernel, CPU, memory, root disk), `services` (systemd services and their state), `listening-sockets` (TCP/UDP listeners with binding class and visible process), `software` (server software known to the dpkg database). Includes a UI page.                                                                                                                                                                                                                                        |
| `linux-audit` | `linux-inventory` | Eight read-only steps, in scan order: `resources`, `services`, `network`, `software`, `ssh`, `firewall`, `updates`, `certificates`. UI: Doctor's combined Overview (it replaces the inventory page and keeps its id) and the Audit pages (Diagnostics, Security, Network, Services, Software, Reports). Commands `audit_build_report` and `audit_save_report`: JSON or HTML reports saved through a dialog Rust opens. No opt-in flag. |
| `app-deploy` | `ubuntu-provisioning` | Creates, deploys, rolls back and removes applications (Laravel, generic PHP, static) through approved plans on the provisioning engine: Git access with deploy keys, environment values, releases and site removal. Fourteen `app_*` commands and the Applications page. Needs `--enable-app-deploy` and `--enable-provisioning`. Not verified live yet (S05). |
| `ubuntu-provisioning`                      | `linux-inventory` | Installs a base stack (Git, NGINX, PHP 8.3 CLI and FPM, Composer, MySQL, optional Redis) from the Ubuntu 24.04 archive through preflight, plan and approval. It runs commands as root through `sudo -n`. It registers no `run_operation` operations; the app uses the `provision_*` commands. Has UI pages in `modules/ubuntu-provisioning/ui/`. One full install was verified on a fresh Ubuntu 24.04 server; recovery and locking checks are still pending (see [known-limitations.md](known-limitations.md)). |
| `ai-assistant`                             | `linux-inventory` | Optional bring-your-own-key AI copilot (Anthropic, OpenAI). Registers no operations. Adds ten `ai_*` commands, an Assistant tab and copilot buttons (UI in `modules/ai-assistant/ui/`). Needs no `--enable-provisioning`. Tools are read-only and listed by the app; see [AI copilot](#ai-copilot). Not verified live yet.                                                                                                                                                                                       |
| `linux-monitoring`                         | none              | Read-only live metrics. Operations `sample` (CPU, memory, load, disks, network, uptime, filesystems) and `processes` (top processes, approximate CPU). Includes a Monitoring tab with 300 samples of in-memory history. Needs no flag and adds no command. Not verified live yet.                                                                                                                                                                                                                                |
| `linux-logs`                               | none              | Read-only operations `journal` (journalctl with cursor tailing) and `file` (allow-listed log files with offset tailing). Includes a Logs tab with filter, search, copy and export. Adds one command, `logs_save` (backend save dialog); the generated app also gets `tauri-plugin-dialog` and its Rust-side init, with no `dialog:` permission. No flag needed. Not verified live yet.                                                                                                                           |
| `ssh-terminal`                             | none              | Opt-in interactive terminal (xterm.js over a PTY channel). Registers no operations. Adds six `terminal_*` commands and a Terminal tab. Needs `--enable-terminal`; the app also gets `@xterm/xterm` and `@xterm/addon-fit`. Never part of Doctor. See [security.md](security.md). Not verified live yet.                                                                                                                                                                                                         |
| `ssh-filesystem` | none | Opt-in SFTP Files page on the existing SSH connection. Runs as the SSH user without sudo. Read-only unless `--enable-file-write`; sessions start read-only. `~/.ssh` is protected best-effort. No AI access. Never part of Doctor. Needs `--enable-files`; the app also gets `tauri-plugin-dialog` (opened from Rust only, no `dialog:` permissions). See ADR-0009. Not verified live yet. |
| `ssh-tunnel` | none | Opt-in local TCP port forwarding over the existing SSH connection. Listeners bind to 127.0.0.1 only. Tunnels can be saved per server; start and stop happen only on the user's action. No reverse forwarding, no SOCKS, no reconnection. Forwarding is not read-only: clients used through a tunnel can change remote services. Adds six `tunnel_*` commands and a Tunnels page, no dialog plugin. Never part of Doctor. Needs `--enable-tunnels`. See ADR-0010. Not verified live yet. |
| `ports` (example, `--with-example-module`) | none              | The simple third-party example copied into your app. It is not part of the catalog; use it as the model for your own module.                                                                                                                                                                                                                                                                                                                                                                                     |

Selecting `linux-audit` or `ai-assistant` adds `linux-inventory` to the generated app automatically, ordered before it.

### Terminal is opt-in
`ssh-terminal` opens an interactive shell as the SSH user, so the generator refuses it unless you pass `--enable-terminal`, and refuses the flag without the module:
```sh
cargo run -p ossiframe-cli -- new ../acme-ops \
  --name "Acme Ops" --identifier dev.example.acme-ops \
  --modules linux-monitoring,linux-logs,ssh-terminal --enable-terminal
```
The generated app enables the module's `tauri` feature (which enables the `terminal` transport in `ossiframe-desktop` and `ossiframe-ssh`), calls `ossiframe_mod_ssh_terminal::commands::setup` after `tauri_support::setup`, and lists the six `terminal_*` commands in its handler, build manifest and capability file. Apps generated without the module have none of this text.

### Files are opt-in
`ssh-filesystem` browses and transfers files as the SSH user, so the generator refuses it unless you pass `--enable-files`, refuses the flag without the module, and refuses `--enable-file-write` without `--enable-files`. Without `--enable-file-write` the app has the eight read commands only (`files_info`, `files_list`, `files_stat`, `files_preview`, `files_download`, `files_transfers`, `files_cancel`, `files_set_mode`). With it the app also has `files_pick_upload`, `files_upload`, `files_mkdir`, `files_rename` and `files_delete`, and enables the module's `write` feature.
```sh
cargo run -p ossiframe-cli -- new ../acme-files \
  --name "Acme Files" --identifier dev.example.acme-files \
  --modules ssh-filesystem --enable-files --enable-file-write
```
### Tunnels are opt-in
`ssh-tunnel` forwards local TCP ports over the existing SSH connection, so the generator refuses it unless you pass `--enable-tunnels`, and refuses the flag without the module. The app gets the six commands `tunnel_list`, `tunnel_save`, `tunnel_delete`, `tunnel_start`, `tunnel_stop` and `tunnel_suggest_port`.
```sh
cargo run -p ossiframe-cli -- new ../acme-tunnels \
  --name "Acme Tunnels" --identifier dev.example.acme-tunnels \
  --modules ssh-tunnel --enable-tunnels
```
`ossiframe_desktop::tunnels::Tunnels` (reached through `ServerService::tunnels()` and `tunnel_target`) is a public Rust API. An app can call it from its own code with the `tunnels` feature of `ossiframe-desktop`, without the module's UI.
### Provisioning is opt-in

`ubuntu-provisioning` runs commands as root on servers, so the generator refuses it unless you pass `--enable-provisioning`, and refuses the flag without the module:

```sh
cargo run -p ossiframe-cli -- new ../acme-deploy \
  --name "Acme Deploy" --identifier dev.example.acme-deploy \
  --modules ubuntu-provisioning --enable-provisioning
```

With the flag, the generated app enables the `ossiframe-desktop` `provisioning` feature, registers the module, calls `provisioning::setup` and lists the ten `provision_*` commands in its handler, build manifest and capability file. Without the flag (the default, including the plain starter) none of that is generated and the app stays read-only: it has no `provision_*` command, and `run_operation` rejects `Privilege::Root` and `Privilege::RunAs` commands. Doctor never includes provisioning. See [security.md](security.md) for the limits of these guards.

### Use `linux-audit` in your app

```sh
cargo run -p ossiframe-cli -- new ../acme-audit \
  --name "Acme Audit" --identifier dev.example.acme-audit --modules linux-audit
```

The generated app registers both modules. The module has no page, so you build your own UI. Call each step with `runOperation` from `@ossiframe/client`:

```ts
const step = await runOperation(serverId, "linux-audit", "resources", null);
```

Each step returns a step result with `step`, `observedAt`, step `evidence` and a list of `checks`. A check has `ruleId`, `title`, `category`, `outcome`, `severity` (only when the outcome is `finding`), `resource`, `evidence` (bounded lines), `explanation`, `recommendation` (advice text, never executed), `observedAt`, `limitations` and `inferred`.

Outcomes are `passed`, `finding`, `unavailable`, `incomplete`, `notApplicable` and `error`. Severities are `critical`, `high`, `medium`, `low` and `info`. Treat `unavailable`, `incomplete` and `error` as "not assessed", not as passed. There is no score. Run the steps one at a time in the order listed by `list_modules`, and combine the results in your UI.

## Ossiframe Deploy and the `app-deploy` module

Ossiframe Deploy (`apps/deploy`) combines `linux-inventory`, `ubuntu-provisioning` and `app-deploy`. `app-deploy` (`modules/app-deploy`) deploys applications from Git to a provisioned server:

- App types: Laravel, generic PHP (optionally with a MySQL database) and static HTML. A type is data plus step builders inside the module, so new types are added there without changing Core.
- Each app gets its own Linux user (`ossi-<slug>`), home under `/srv/ossiframe/apps/<slug>`, PHP-FPM pool, NGINX site, and optionally its own MySQL database and user.
- Application code, Composer and Artisan run as the app's user through `Privilege::RunAs`, never as root. Root is used for creating the user and its directories, writing system files Ossiframe owns (files named `ossiframe-*` in the NGINX and PHP-FPM directories), testing and reloading NGINX and PHP-FPM, the database, and launching long steps through `systemd-run`, which then run them as the app's user.
- Deploys go into `releases/<id>`, run a boot check, then switch a `current` symlink. Rollback switches it back.
- Every change goes through the same plan, approval and operation engine as provisioning, under the same per-server lock.

The generator offers `app-deploy` with `--enable-app-deploy --enable-provisioning`. Its commands live in the module (feature `tauri`), and its setup registers the provisioning engine with the application-aware provisioner, so an app has one engine and one activity registry. App deployment has not run on a real server yet. See [known-limitations.md](known-limitations.md).

## Continuous integration

`.github/workflows/ci.yml` runs on every push to `main` and every pull request, on a macOS Apple Silicon runner: fmt, clippy (with and without all features), tests, `pnpm typecheck`, `pnpm lint`, `cargo audit --deny warnings` (reviewed exceptions in `.cargo/audit.toml`), `pnpm audit`, separate checks of Doctor and Deploy, a check that Doctor depends on no mutating module, and `shellcheck` for repository scripts.

On pushes, a second job generates a read-only app and a provisioning app in standalone mode pinned to the pushed commit, outside the checkout, and builds and typechecks both. It fails if the read-only app exposes any provisioning command or permission.

## Local mode and standalone mode

The generated `src-tauri/Cargo.toml` gets Ossiframe from one of two sources.

- **Standalone (default).** Git dependencies on one exact commit of `https://github.com/shojibur/Ossiframe`. The commit is `--rev`, or `HEAD` of the checkout. With no `--rev`, the generator refuses a checkout with uncommitted changes. It does no network access, so the commit must already be pushed to the public repository, or `cargo build` in the generated app fails. A standalone app built purely from published revision 3ebdfc1 was verified to build, and to connect and show inventory and ports on a real server.
- **Local (`--ossiframe-local <path>`).** Plain `path` dependencies into your checkout. For local testing only. The generator prints a warning, and the paths exist only on your machine, so switch to a published `rev` before sharing the app. A working local build does not show that the standalone build works.

**`--rev` compatibility.** An explicit `--rev` must be compatible with the current generator, the frontend packages (`@ossiframe/ui`, `@ossiframe/client`) copied into the app, and the starter template. The generator copies those packages and the template from your checkout, but the Rust crates come from the pinned commit. A `--rev` from a different version can produce an app that does not build or behave correctly. Use a commit from the same checkout version unless you have verified the combination.

`@ossiframe/ui` and `@ossiframe/client` are copied into the app's `packages/`; they are not published to npm.

## Build and run

In the generated directory:

```sh
pnpm install
pnpm tauri dev      # development
pnpm tauri build    # release bundle
pnpm typecheck && pnpm lint
cargo test          # run inside src-tauri
```

Only connect to servers you are authorized to access.

**Disk space.** Cargo never deletes old build output, so `target/` keeps growing (often 10 to 30 GB for a Tauri app). In this repository, `tools/clean-build.sh` deletes it but keeps the built `.app` bundles, and `--all` deletes everything. When testing several generated apps, point them at one shared build directory, for example `CARGO_TARGET_DIR=~/.cache/ossiframe-target`, so compiled dependencies are reused instead of copied per app, and delete it when done.

## AI copilot
`ai-assistant` is optional. It depends only on `ossiframe-core`; its `tauri` feature adds the commands, and its `records` feature also lets "Diagnose failure" read operation records. `records` needs the desktop operation engine, so the generator enables it only together with `--enable-provisioning`. The app, not the module, decides which operations the model may call. Nothing is a tool by default.
- Pass an explicit `Vec<ToolSpec>` to `ossiframe_mod_ai_assistant::commands::setup(app, tools)` after `tauri_support::setup`. `tools::inventory::all()` and `tools::audit::all()` are ready-made lists for `linux-inventory` and `linux-audit`. The generator passes the inventory tools, plus the audit tools when `linux-audit` is selected.
- Each `ToolSpec` names a `(module, operation)` pair, says whether it is `sensitive` (log tools, offered only after separate log consent) and carries a JSON schema for its arguments. `setup` fails if a pair is not registered. The owning module still validates the arguments, and the call runs through `run_operation` with the read-only executor.
- To add a read-only tool from your own module: register the module, write an operation that validates its arguments and bounds its output, then add `ToolSpec` values for it to the list you pass to `setup`. Do not add operations that change a server.
- List the ten `ai_*` command names (`commands::COMMAND_NAMES`) in `generate_handler!`, `build.rs` and the capability, as the generator does.
- Wrap the UI in `CopilotProvider` and list the module's `moduleUi` and `hooks` in `src/modules.ts`. Without the provider, copilot buttons render nothing.
See [security.md](security.md) for what is sent to the provider.

## Add your own module

No change to Core is needed. The `ports` example in `examples/custom-module/` is the worked example, and the generated app contains `.kiro/skills/ossiframe-module/SKILL.md` with the full steps.

1. Create a crate under `modules/<id>/` that depends on `ossiframe-core` and implements the `Module` trait: a manifest (id, operations) and `run`, using structured commands (program, argv, timeout) through `ctx.exec`.
2. Validate operation arguments in Rust and bound and parse the remote output.
3. Test the parser and the operation with a fake executor.
4. Add the crate to `src-tauri/Cargo.toml` and register it with `.register(...)` in `src-tauri/src/lib.rs`.
5. Optional: add a page under `src/modules/<id>/` and list it in `src/modules.ts`. The page calls `runOperation(serverId, "<id>", "<operation>", args)` from `@ossiframe/client`.

## Security notes

- Modules are trusted compile-time code. A module manifest is not a sandbox.
- Modules built with the default starter are read-only: `run_operation` hands them an executor that rejects `Privilege::Root` and `Privilege::RunAs`. That guard checks the privilege field only; it is not a sandbox and does not stop a user-level command from changing a server. Mutating work belongs in the plan, approval and operation engine enabled by `--enable-provisioning`, not in `run_operation`.
- Secrets stay in the OS keychain. The frontend can run only operations registered in the app.

## Read more

- [architecture.md](architecture.md), [security.md](security.md), [roadmap.md](roadmap.md)
- [verification/s02-modules-and-generator.md](verification/s02-modules-and-generator.md)
- `templates/starter/README.md` (the README your generated app gets)
