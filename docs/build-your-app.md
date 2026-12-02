# Build your own app

Generate an app from Ossiframe, then keep developing it as your own project. This page covers the whole workflow. Reference pages: [CLI](./cli.md), [Modules](./modules.md), [Custom modules](./custom-modules.md).

## How it fits together

Two folders, two jobs:

| Folder | What it is | You change it? |
| --- | --- | --- |
| Your **Ossiframe clone** | Holds the generator, `ossiframe-cli`. | No. Only run the CLI from it. |
| Your **app** (for example `~/acme`) | A normal Tauri project that you own. Its own git repository, its own releases. | Yes. This is where your code lives. |

`ossiframe-cli` is not installed on your system. It runs from the clone, so every CLI command names the clone with `--manifest-path`. Running `cargo run -p ossiframe-cli` from inside the app fails with `could not find Cargo.toml`, because the app does not contain the CLI.

Set the clone path once per terminal:

```sh
export OSSIFRAME=~/path/to/Ossiframe     # your clone
alias ossi='cargo run -q --manifest-path $OSSIFRAME/Cargo.toml -p ossiframe-cli --'
```

`ossi` is only a shortcut for this terminal. The rest of this page uses it.

## 1. Generate the app

```sh
ossi list                                  # modules, presets, opt-in flags
ossi new ~/acme --name "Acme Ops" --identifier dev.example.acme \
  --preset observe --ossiframe-local "$OSSIFRAME"
```

Choose the output folder outside the clone, and not in `/tmp`, which may be cleared. `--ossiframe-local` is for development only; see [Share your app](#4-share-your-app).

## 2. Run it and put it under git

```sh
cd ~/acme
pnpm install
pnpm tauri dev            # the first build takes several minutes
git init && git add -A && git commit -m "Generated from Ossiframe"
```

From here the app is yours. `ossiframe.json` records what the generator did; commit it.

## 3. Add modules and your own code

Run these with `ossi`, from the app folder, using `.` for the app:

```sh
ossi add . linux-audit                     # add a catalog module
ossi remove . linux-audit                  # unregister it again
ossi new-module . --id uptime --name "Uptime"   # create your own module
```

- **Catalog modules** are copied in and managed by the CLI. Avoid editing their copies. Opt-in modules (shell, files, tunnels, provisioning, app deploy) need their `--enable-*` flag; do not add their commands by hand.
- **Your own module** gets `modules/<id>/` (Rust) and `src/modules/<id>/` (the page). It is yours: the CLI never rewrites it. Write operations in Rust and the page in React. The step-by-step tutorial is in [Custom modules](./custom-modules.md#tutorial).
- **Managed files** (`src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/main.json`, `src/App.tsx`, `src/modules.ts`) are written by the CLI. If you must edit one, the CLI later proposes a merge instead of overwriting; see [Conflicts](./developer-guide.md#conflicts).
- **The rules your code must follow**: structured commands (program, arguments, timeout), no shell strings, secrets only in the OS keychain, remote output treated as untrusted. [Security](./security.md) has the model.

Check your work with `pnpm typecheck`, `pnpm lint`, `cargo test` in `src-tauri`, and `cargo test` inside `modules/<id>/` (each module is its own Cargo workspace).

## 4. Share your app

A local-mode app has `path` dependencies into your clone, so nobody else can build it. To share it:

1. Use a published Ossiframe commit: regenerate or update the app without `--ossiframe-local` (default: the clone's `HEAD`, which must be pushed). Details: [Local and standalone mode](./custom-modules.md#local-mode-and-standalone-mode).
2. Push your app repository.
3. Build with `pnpm tauri build`. Release builds are your responsibility: signing, notarization and distribution are not handled for you.

Sharing a module between apps is manual: copy `modules/<id>/` and `src/modules/<id>/` into the other app and register it there. There is no module registry or install command. That route is untested.

## The `.kiro` folder

Generated apps include `.kiro/steering/` (product, structure and tech notes) and `.kiro/skills/ossiframe-module/`. They are not required to build or run the app. They help AI coding tools, such as Kiro, follow the same rules when they edit your app. There are no specs: write your own in `.kiro/specs/` if you use that workflow.

Keep the folder and edit `product.md` to describe your product, or delete it. Nothing breaks either way.

## Common problems

| Message | Cause and fix |
| --- | --- |
| `could not find Cargo.toml in … or any parent directory` | You ran `cargo run -p ossiframe-cli` inside the app. Use `ossi` (the `--manifest-path` form) or run it from the clone. |
| `'linux-monitoring' is already selected` | The preset already includes that module. Run `ossi list` to see presets. |
| `refused with uncommitted changes` when generating standalone | Commit and push the clone, or use `--rev`. |
