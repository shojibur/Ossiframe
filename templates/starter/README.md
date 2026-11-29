# {{product_name}}

A desktop app for managing remote Linux servers over SSH, built on [Ossiframe](https://github.com/shojibur/Ossiframe). Identifier: `{{identifier}}`.

The app is minimal by default. Optional modules are added with the Ossiframe generator, and modules that can change a server need an explicit opt-in flag.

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
`ossiframe.json` records which modules this app uses, the pinned Ossiframe source and the opt-ins. Change modules with `ossiframe-cli` from an Ossiframe checkout (it is not installed separately):
```sh
cargo run -p ossiframe-cli -- add <this-project> linux-monitoring
cargo run -p ossiframe-cli -- remove <this-project> linux-monitoring
cargo run -p ossiframe-cli -- new-module <this-project> --id acme-disk --name "Acme Disk"
```
- Modules that run as root, open a shell, transfer files or forward ports exist, and each needs its `--enable-*` flag. Do not add their commands by hand.
- `new-module` creates `modules/<id>/` (a Rust crate with one read-only operation) and `src/modules/<id>/` (a page) and registers them. Local modules are yours: the CLI never rewrites them, and `remove` only unregisters them.
- Do not hand-edit managed files (`src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`, `src/App.tsx`, `src/modules.ts`) unless you must. The CLI proposes merges when you did.
- Modules are trusted compile-time code. Module metadata is not a sandbox, and the frontend can only run operations that are registered in the app.
- Keep commands structured (program, arguments, timeout), validate inputs, and keep secrets out of logs and arguments.
See the Ossiframe developer guide (`docs/developer-guide.md` in the Ossiframe repository) for the full workflow.
## Where data lives

- Server profiles, pinned host keys: SQLite file `app.sqlite3` in the app data directory that Tauri assigns for `{{identifier}}` (on macOS, `~/Library/Application Support/{{identifier}}/`).
- Credentials (passwords, key passphrases): only in the OS keychain, under the service name `{{identifier}}`. Nothing secret is stored in SQLite or logs.
- Removing a server from the app removes its keychain entry. Uninstalling the app does not touch the servers.

## Ossiframe dependency modes

The `ossiframe-*` crates in `src-tauri/Cargo.toml` come from one of two sources.

- **Standalone:** git dependencies on an exact public commit (`rev`). This builds without an Ossiframe checkout, and it works only if that commit is pushed to the public repository.
- **Local:** the app was generated with a local Ossiframe checkout. Plain `path =` dependencies point at that checkout. Use this for local testing only. Switch to a public `rev` before you share or release the app, because the paths only exist on your machine. A successful local build does not prove the standalone build works.

`@ossiframe/ui` and `@ossiframe/client` are copied into `packages/` in both modes and are not published to npm.

## App icon

The app starts with the Ossiframe starter icon in `src-tauri/icons/`. To use your own, make a square 1024 x 1024 PNG with a transparent background and run `pnpm tauri icon path/to/icon.png`. It regenerates the PNG, `.icns` and `.ico` files that `tauri.conf.json` lists. The icon files are yours: `ossiframe-cli add` and `remove` do not change them.

## License

`OSSIFRAME-LICENSE` at the project root holds the MIT license for the Ossiframe source copied into this project and lists the copied directories. Keep it when you distribute the app. The license of your own code is your choice.
