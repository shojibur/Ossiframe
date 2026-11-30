# Contributing

Thanks for helping. Ossiframe is a framework for local-first desktop apps that manage Linux servers over SSH. Doctor and Deploy are its first two apps. By contributing you agree that your work is licensed under the [MIT License](LICENSE), and you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md), not in an issue.

## Before you start

- Open an issue for anything larger than a small fix, so the approach can be agreed first.
- Read [docs/architecture.md](docs/architecture.md) and [docs/security.md](docs/security.md).
- Only connect to servers you are allowed to access. During development use disposable servers.

## Set up

Prerequisites, cloning and running the apps are in the [developer guide](docs/developer-guide.md#onboarding).

## Required checks

Run these before you open a pull request. CI runs the same commands.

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

- **Layers.** Apps depend on modules, and modules on Core. Core knows nothing about Laravel, PHP, NGINX or MySQL. Doctor and Deploy never depend on each other; shared code goes into Core or a module.
- **Remote commands.** Every remote command goes through the Core executor as a structured command (program, arguments, privilege, timeout). No shell strings built by concatenation. Only `ossiframe-ssh` opens SSH sessions.
- **Secrets.** Secrets live only in the OS keychain. Pass them to remote commands over stdin, never in arguments. Never put them in SQLite, logs, IPC responses, fixtures, docs or commits.
- **IPC.** The frontend gets typed, intent-level commands only. No generic shell or file access. Remote output is shown as text.
- **Doctor stays read-only.** Doctor exposes no mutating or privileged command. CI checks this.
- **Modules** are compile-time crates registered explicitly. No dynamic plugins. See the [custom module tutorial](docs/developer-guide.md#custom-module-tutorial).
- **Dependencies.** Add one only when it is needed. It must be maintained and permissively licensed.
- **Tests.** Write small unit tests for high-risk logic: quoting, hostile input, host key decisions, credentials, redaction, IPC validation, failures.
- **Claims.** Do not call a feature verified unless it ran on a real server and the result is recorded in `docs/verification/`. Never fabricate output.

## Pull requests

- Keep each pull request to one change, with a short description of what and why.
- Update the docs that own the topic (see [docs/README.md](docs/README.md)).
- Add an entry under "Unreleased" in [CHANGELOG.md](CHANGELOG.md) for user-visible changes.

## The `.kiro/` directory

The maintainer develops Ossiframe with the Kiro agent. `.kiro/steering/` holds the project rules the agent follows, and `.kiro/specs/` holds the reviewed specification of each feature (requirements, design, tasks). `.kiro/hooks/` runs local checks after the agent edits files, and `.kiro/agents/` defines read-only review agents. `tools/check-kiro-config.sh` validates all of it, and CI runs that script. You do not need Kiro to contribute, and the public docs do not depend on these files. If your change affects a rule or a spec, mention it in the pull request.
