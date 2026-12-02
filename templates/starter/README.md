# {{product_name}}

A desktop app for managing remote Linux servers over SSH, built on [Ossiframe](https://github.com/shojibur/Ossiframe). Identifier: `{{identifier}}`.

The app is minimal by default. Add modules with the Ossiframe generator. Modules that can change a server need an explicit opt-in flag.

## Requirements

- Rust (stable) and Cargo
- Node.js and pnpm
- Tauri 2 system prerequisites for your OS (see the official Tauri docs)

## Commands

```sh
pnpm install        # install frontend dependencies
pnpm tauri dev      # run the app in development
pnpm tauri build    # build a release bundle
```

Other checks: `pnpm typecheck`, `pnpm lint`, and `cargo test` in `src-tauri`.

## Modules
`ossiframe.json` records the modules, the pinned Ossiframe source and the opt-ins. Change modules with `ossiframe-cli`, run from an Ossiframe checkout, not from this folder (it is not installed separately). Replace `<this-project>` with the path of this folder:
```sh
cargo run -p ossiframe-cli -- add <this-project> linux-monitoring
cargo run -p ossiframe-cli -- remove <this-project> linux-monitoring
cargo run -p ossiframe-cli -- new-module <this-project> --id acme-disk --name "Acme Disk"
```
- Modules that run as root, open a shell, transfer files or forward ports each need their `--enable-*` flag. Do not add their commands by hand.
- `new-module` creates and registers `modules/<id>/` (a Rust crate with one read-only operation) and `src/modules/<id>/` (a page). Local modules are yours: the CLI never rewrites them, and `remove` only unregisters them.
- Avoid hand-editing managed files (`src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`, `src/App.tsx`, `src/modules.ts`). If you do, the CLI proposes merges.
- Modules are trusted compile-time code. Module metadata is not a sandbox, and the frontend can run only operations registered in the app.
- Keep commands structured (program, arguments, timeout), validate inputs, and keep secrets out of logs and arguments.
Full workflow: `docs/developer-guide.md` in the Ossiframe repository.
## Where data lives

- Server profiles and pinned host keys: SQLite file `app.sqlite3` in the app data directory Tauri assigns for `{{identifier}}` (on macOS, `~/Library/Application Support/{{identifier}}/`).
- Credentials (passwords, key passphrases): only in the OS keychain, under the service name `{{identifier}}`. Nothing secret is stored in SQLite or logs.
- Removing a server from the app removes its keychain entry. Uninstalling the app does not touch the servers.

## Ossiframe dependency modes

The `ossiframe-*` crates in `src-tauri/Cargo.toml` come from one of two sources.

- **Standalone:** git dependencies on an exact public commit (`rev`). It builds without an Ossiframe checkout, but only if that commit is pushed to the public repository.
- **Local:** generated from a local Ossiframe checkout, with plain `path =` dependencies on it. For local testing only. Switch to a public `rev` before you share or release the app, since the paths exist only on your machine. A successful local build does not prove the standalone build works.

`@ossiframe/ui` and `@ossiframe/client` are copied into `packages/` in both modes and are not published to npm.

## App icon

The starter icon is in `src-tauri/icons/`. To use your own, make a square 1024 x 1024 PNG with a transparent background and run `pnpm tauri icon path/to/icon.png`, which regenerates the PNG, `.icns` and `.ico` files that `tauri.conf.json` lists. `ossiframe-cli add` and `remove` never change them.

## License

`OSSIFRAME-LICENSE` at the project root holds the MIT license for the Ossiframe source copied into this project and lists the copied directories. Keep it when you distribute the app. You choose the license of your own code.
