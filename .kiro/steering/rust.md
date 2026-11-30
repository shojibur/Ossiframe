---
inclusion: fileMatch
fileMatchPattern: ["**/*.rs", "**/Cargo.toml", "rust-toolchain.toml", ".cargo/**"]
---
# Rust

Applies on top of `engineering.md`. It does not repeat those rules.

## Code
- Edition 2024, workspace dependencies in the root `Cargo.toml`. A new dependency needs the review in `tech.md`.
- Remote work: build a `CommandSpec` (program, fixed argv, `Privilege`, timeout) and run it through an `Executor`. Never format user input into a command string. Secrets go in `CommandSpec` stdin (up to 1 MiB), never in argv.
- Read-only paths (`run_operation`, `poll_operation`) receive the `ReadOnly` executor, which refuses every privilege except `Privilege::User`. Keep it that way.
- Errors are typed (`thiserror`). An error message never contains raw remote output, a secret or a key path.
- Secret-bearing types use `Zeroizing` and a redacting `Debug`.
- Feature flags gate privileged and interactive code (`provisioning`, `terminal`, `files`, `tunnels`, module `tauri` and `write`). Doctor must not enable them.

## Commands, capabilities and drift tests
Adding, removing or renaming a Tauri command changes three lists that must match: the `invoke_handler` in `src-tauri/src/lib.rs`, the command list in `build.rs`, and `capabilities/main.json`. Each app has drift tests that compare them; update the test expectations in the same change.

## Tests
- Plain unit tests for high-risk logic only (see `engineering.md` Quality). Large test modules live in a sibling `<name>_tests.rs`.
- Fakes over mocks: a fake `Executor`, SFTP client or connection.

## Checks
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the same with `--all-features`, and `cargo test --workspace --all-features`. The Rust hook runs rustfmt and the owning crate's tests on each save; run the full set before finishing.
