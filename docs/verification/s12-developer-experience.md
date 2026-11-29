# S12 Developer Experience: verification

Status: **Implemented.** The generator workflow was checked end to end from a local checkout and from a published revision on 2026-11-29 (macOS Apple Silicon). The generated apps were built and tested. They were not run against a server.

## Unit tests

- Full local test run at the end of S12: 793 passed, 0 failed. The `ossiframe-cli` tests cover the record, presets, staging, the lock, conflict detection, `--accept-merged` and `recover`.
- CI: [CI #21](https://github.com/shojibur/Ossiframe/actions/runs/46245054252) on `667a653` and [CI #22](https://github.com/shojibur/Ossiframe/actions/runs/46250362360) on `010ab55` passed.

## Local checkout (`--ossiframe-local`)

A script ran each step in a temporary directory outside the repository. After each step it ran `pnpm install`, `tsc`, `vite build`, `cargo check` and the app's tests.

| Step | Result |
|---|---|
| `new --preset observe` | Generated; record written; build passed; 2 app tests passed |
| `add ssh-tunnel --enable-tunnels --dry-run` | "Dry run: nothing was written." |
| `add ssh-tunnel --enable-tunnels` | Build passed |
| `remove ssh-tunnel` | No `tunnel` in `lib.rs`, `build.rs`, `capabilities/main.json` or `Cargo.toml`; build passed |
| `new-module acme-disk` | Module created; build passed; module test passed (1) |
| Hand edit of `src-tauri/src/lib.rs`, then `add` | Refused: "These managed paths were changed in the project and also change in this update. Nothing was changed". A `lib.rs.ossiframe-new` file was written |
| Merge by hand, then `--accept-merged src-tauri/src/lib.rs` | "Accepted the merged src-tauri/src/lib.rs: its security declarations match." The hand edit was kept; build passed |
| End state | No lock or staging directory left |

## Published revision (Git-pinned)

Source: a fresh clone of published revision `010ab55330ee27c4a3872cd5a2883dab837d4815` (0 dirty files). Same build steps after each command.

| Step | Result |
|---|---|
| `new --preset observe` | Record `source.kind` is `git` with that revision; 5 Git-pinned dependencies, 0 absolute-path dependencies; build passed |
| `add ssh-tunnel --enable-tunnels` | 6 Git-pinned dependencies, 0 absolute-path; build passed |
| `remove ssh-tunnel` | No `tunnel` in the four security files; 5 Git-pinned dependencies; build passed |
| `new-module acme-disk` | The module's `ossiframe-core` dependency is pinned to the same revision; build passed; module test passed (1) |
| Command from a dirty checkout | Refused: "the Ossiframe checkout has uncommitted changes; commit or stash them, so the templates match the project's pinned revision" (exit 1) |
| End state | No lock or staging directory left |

## Not recorded

- A generated app run against a server.
- `recover` after a real interrupted update (covered by unit tests only).
