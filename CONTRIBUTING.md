# Contributing

By contributing you license your work under the [MIT License](LICENSE) and agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md), not in an issue.

## Before you start

- Open an issue first for anything larger than a small fix.
- Read [docs/architecture.md](docs/architecture.md) and [docs/security.md](docs/security.md).
- Connect only to servers you are allowed to access, and use disposable servers in development.

## Set up

Prerequisites, cloning and running: [developer guide](docs/developer-guide.md#onboarding).

## Required checks

Run these before opening a pull request. CI runs the same commands.

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
pnpm typecheck
pnpm lint
pnpm build
shellcheck tools/*.sh   # when you change scripts
```

## Rules for changes

- **Layers.** Apps depend on modules, modules on Core. Core knows nothing about Laravel, PHP, NGINX or MySQL. Doctor and Deploy never depend on each other; shared code goes into Core or a module.
- **Remote commands.** Every remote command goes through the Core executor as a structured command (program, arguments, privilege, timeout), never a concatenated shell string. Only `ossiframe-ssh` opens SSH sessions.
- **Secrets.** Secrets live only in the OS keychain. Pass them to remote commands over stdin, never in arguments, and never put them in SQLite, logs, IPC responses, fixtures, docs or commits.
- **IPC.** The frontend gets typed, intent-level commands only: no generic shell or file access. Remote output is shown as text.
- **Doctor stays read-only.** It exposes no mutating or privileged command. CI checks this.
- **Modules** are compile-time crates registered explicitly, with no dynamic plugins. See the [custom module tutorial](docs/developer-guide.md#custom-module-tutorial).
- **Dependencies.** Add one only when needed. It must be maintained and permissively licensed.
- **Tests.** Write small unit tests for high-risk logic: quoting, hostile input, host key decisions, credentials, redaction, IPC validation, failures.
- **Claims.** Call a feature verified only if it ran on a real server and the result is recorded in `docs/verification/`. Never fabricate output.

## Pull requests

- One change per pull request, with a short what and why.
- Update the docs that own the topic ([docs/README.md](docs/README.md)).
- Add an "Unreleased" entry to [CHANGELOG.md](CHANGELOG.md) for user-visible changes.

## The `.kiro/` directory

The maintainer develops Ossiframe with the Kiro agent. `.kiro/steering/` holds the agent's project rules, `.kiro/specs/` the reviewed specification of each feature, `.kiro/hooks/` local checks that run after the agent edits files, and `.kiro/agents/` read-only review agents. CI validates all of it with `tools/check-kiro-config.sh`. You do not need Kiro to contribute, and the public docs do not depend on these files. If your change affects a rule or spec, say so in the pull request.
