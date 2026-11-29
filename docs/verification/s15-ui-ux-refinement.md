# S15 UI and UX Refinement: verification

Status: **Implemented; partly verified.** Rust, TypeScript and dependency checks passed locally on macOS Apple Silicon on 2026-11-30. The Windows CLI fixes are covered by tests that run on every platform, but they were not run on Windows from this machine. The visual pass on the release builds is the reviewer's step and is not recorded yet.

## Dependency advisory (RUSTSEC-2026-0620)

- Chain: `russh 0.65.4` → `ed25519-dalek 3.0.0` → `curve25519-dalek 5.0.0`. Only `Cargo.lock` carries the version, so no manifest changed.
- Fix: `cargo update -p curve25519-dalek@5.0.0` → **5.1.0** (the advisory's patched range is `>=5.1.0`, and `ed25519-dalek` requires `^5`). `.cargo/audit.toml` is unchanged; the advisory is not ignored.
- Result: `cargo audit --deny warnings` exits 0. `pnpm audit --prod`: no known vulnerabilities.

## Windows CLI tests

Failing on Windows before: `linux_audit_deps_in_both_modes_and_no_ui_tokens` and `local_mode_uses_paths_and_no_git_or_patch` (93 passed, 2 failed).

- Cause: `--ossiframe-local` canonicalizes the root. On Windows that gives a verbatim path (`\\?\C:\…`), and `join` adds backslashes. The generator escaped them in TOML, so `Cargo.toml` held mixed, escaped, verbatim paths, and the tests compared against forward-slash text.
- Fix: `render::cargo_path` writes every local path in a generated `Cargo.toml` with forward slashes and without the verbatim prefix (`C:/work/Ossiframe/crates/ossiframe-core`, `//host/share/…` for UNC). Cargo accepts forward slashes on Windows, no TOML escaping is needed, and the text is the same on every platform. On other platforms a backslash in a path is left alone. The record file keeps the native path.
- The two tests were not weakened. They expect the same strings and now hold on Windows too.
- New tests (run on every platform because the function takes the platform as a parameter): drive path, verbatim drive path, verbatim UNC, already-plain paths, no backslash or `?` left in the output, TOML needs no escapes, and non-Windows paths keep backslashes.
- Local result (macOS): `ossiframe-cli` 100 passed, 0 failed.
- **Not verified:** a run of `cargo test -p ossiframe-cli` on a Windows runner. That is the next Windows CI run's job.

## `list_ssh_keys` privacy review

The command is shared, read-only and takes no input. Reviewed in `crates/ossiframe-desktop/src/ssh_keys.rs`:

| Question | Result | Evidence |
|---|---|---|
| Private key contents leave the process? | No. At most 80 bytes of a candidate are read to check the header line. They are compared and dropped, never stored or returned | tests `the_listing_never_contains_key_material`, `output_is_names_only_…` (the JSON is compared exactly) |
| Other data returned? | Only `~/.ssh/<name>`, the name and a key type word. No absolute path (so no user name), no `.pub` comment, no error text | `output_is_names_only_…` checks the output text for the home path and a planted comment |
| Reads outside `~/.ssh`? | No. Links are listed only if they resolve to a file directly inside it. A `.pub` link elsewhere gives no type | `a_link_leaving_the_directory_is_not_listed`, `a_pub_link_to_another_file_gives_no_kind` |
| Bounded? | Yes. At most 512 directory entries examined (the four usual key names are always probed by name), 16 KiB per file, 80 and 512 byte reads, 50 results. Hidden files, `*.pub`, `known_hosts*`, `authorized_keys*`, `config*` are skipped | `work_is_bounded_but_the_usual_keys_are_always_found`, `skips_oversized_files_…`, `a_header_alone_is_not_enough_…` |
| Blocks the UI? | No. It runs in `spawn_blocking`. A failure gives an empty list, and the form falls back to typing a path | `tauri_support.rs` |
| Frontend input? | None. No path or directory is accepted | command signature |
| Granted where? | Shared command list, so Doctor, Deploy and the starter. Doctor stays read-only; no new feature, module or dependency | drift tests and the Doctor tree and feature checks pass |

Accepted residual risk, documented in the module: a file swapped for a named pipe between the `stat` and the open would block that one call. Doing that needs write access to `~/.ssh`, which already means the account is compromised.

## Required checks (macOS Apple Silicon, local)

| Check | Result |
|---|---|
| `tools/check-version.sh` | consistent (0.1.0) |
| `cargo fmt --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | pass |
| `cargo test --workspace --all-features` | 813 passed, 0 failed |
| `cargo check -p ossiframe-doctor`, `-p ossiframe-deploy` | pass |
| Doctor has no mutating, terminal, file or tunnel module or feature | pass |
| `pnpm typecheck`, `pnpm lint` | pass |
| `cargo audit --deny warnings`, `pnpm audit --prod` | pass |
| `node --test modules/linux-monitoring/tests/health.test.ts` | 6 passed |

## Not verified

- Windows `ossiframe-cli` tests and a Windows generated app build after this change.
- The standalone generator job on a published revision after this change (CI runs it).
- Visual review of Overview, Monitoring, Software checkboxes, Terminal and the key picker in light and dark on the release builds, and the key picker against a real `~/.ssh`.
