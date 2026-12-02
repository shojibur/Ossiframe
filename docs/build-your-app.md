# Build your own app

Generate an app from Ossiframe, then keep developing it as your own project. Reference: [CLI](./cli.md), [Modules](./modules.md), [Custom modules](./custom-modules.md).

## Two folders

| Folder | What it is |
| --- | --- |
| **Ossiframe checkout** | The framework and the generator. Run every generator command from here. |
| **Your app** (for example `~/acme`) | A normal Tauri project you own, with its own git history. Develop here. |

The generator is not installed. It runs only from the checkout (`cargo run -p ossiframe-cli`) and takes your app's path as an argument. Running it from inside your app fails with `could not find Cargo.toml`.

## 1. Prerequisites and checkout

[Prerequisites](./getting-started.md#prerequisites), then:

```sh
git clone https://github.com/shojibur/Ossiframe
cd Ossiframe
pnpm install
```

## 2. Generate and run

From the checkout:

```sh
cargo run -q -p ossiframe-cli -- list        # modules, presets, opt-in flags
cargo run -q -p ossiframe-cli -- new ~/acme --name "Acme Ops" \
  --identifier dev.example.acme --preset observe --ossiframe-local "$PWD"
```

Then, in your app (it needs its own install):

```sh
cd ~/acme
pnpm install
pnpm tauri dev      # first build takes several minutes
```

`~/acme` is the **new folder the generator creates for your app**. `~` means your home folder, so on a Mac this is `/Users/<you>/acme`; the output printed `Generated /Users/<you>/acme`. Use any path you like, but not inside the checkout, and not in `/tmp`, which can be cleared. The folder must not exist yet or must be empty. Use the same path in later commands. Then `git init` it and commit `ossiframe.json` with your code.

## 3. Add modules and your own code

From the checkout, naming your app folder (`~/acme` here):

```sh
cargo run -q -p ossiframe-cli -- add ~/acme linux-audit
cargo run -q -p ossiframe-cli -- remove ~/acme linux-audit
cargo run -q -p ossiframe-cli -- new-module ~/acme --id uptime --name "Uptime"
```

- **Catalog modules** are copied in and managed by the generator. Don't edit them. Modules that change servers need their `--enable-*` flag; don't add their commands by hand.
- **Your modules** live in `modules/<id>/` (Rust) and `src/modules/<id>/` (React). The generator never rewrites them. Tutorial: [Custom modules](./custom-modules.md#tutorial).
- **Generated files** (`src-tauri/{Cargo.toml,build.rs,capabilities/main.json}`, `src-tauri/src/lib.rs`, `src/App.tsx`, `src/modules.ts`): avoid editing. If you must, later updates propose a merge ([Conflicts](./developer-guide.md#conflicts)).
- **Rules:** structured commands (no shell strings), secrets only in the OS keychain, server output is untrusted. See [Security](./security.md).

Checks: `pnpm typecheck`, `pnpm lint`, `cargo test` in `src-tauri` and in each `modules/<id>/` (each is its own Cargo project).

## 4. Share your app

`--ossiframe-local` creates path dependencies into your checkout, so others can't build the app. Before sharing, push the Ossiframe commit you built against and regenerate without that flag so the app pins a published commit ([Local and standalone mode](./custom-modules.md#local-mode-and-standalone-mode)). Build releases with `pnpm tauri build`; signing and distribution are yours.

Sharing a module between apps is a manual copy of `modules/<id>/` and `src/modules/<id>/`, then registering it. There is no registry or install command, and this is untested.

## The `.kiro` folder

`.kiro/steering/` and the `ossiframe-module` skill help AI tools such as Kiro follow Ossiframe's rules when editing your app. They aren't needed to build or run it, and there are no specs. Edit `product.md` or delete the folder.

## Common errors

| Message | Fix |
| --- | --- |
| `could not find Cargo.toml in … or any parent directory` | Run the generator from the checkout, not your app. |
| `'<module>' is already selected` | The preset includes it. `list` shows presets. |
| Standalone generation refuses with uncommitted changes | Commit and push the checkout, or pass `--rev <commit>`. |
