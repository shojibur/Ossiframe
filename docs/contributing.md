# Contributing

By contributing you license your work under the [MIT License](https://github.com/shojibur/Ossiframe/blob/main/LICENSE) and agree to follow the [Code of Conduct](https://github.com/shojibur/Ossiframe/blob/main/CODE_OF_CONDUCT.md). The full rules are in [CONTRIBUTING.md](https://github.com/shojibur/Ossiframe/blob/main/CONTRIBUTING.md), including the [rules for changes](https://github.com/shojibur/Ossiframe/blob/main/CONTRIBUTING.md#rules-for-changes).

## Ways to help

- **Report a bug or suggest an improvement.** Open an [issue](https://github.com/shojibur/Ossiframe/issues) with what you did, expected and saw.
- **Improve these docs.** Use the **Edit this page on GitHub** link on any page. Preview larger changes with `pnpm docs:dev`.
- **Fix a bug or add a feature.** Open an issue first for anything larger than a small fix.
- **Write a module.** Follow [Custom modules](./custom-modules.md). Core needs no change.

::: warning Security issues
Do not report a vulnerability in a public issue. Follow the private process in [SECURITY.md](https://github.com/shojibur/Ossiframe/blob/main/SECURITY.md).
:::

## Before you start

1. Read [Architecture](./architecture.md) and [Security](./security.md) for the layers and guarantees a change must keep.
2. Set up a checkout with [Getting started](./getting-started.md).
3. Connect only to servers you are allowed to access, and use disposable servers in development.

## Rules that matter most

- Apps depend on modules, modules on Core, never the reverse. Doctor and Deploy never depend on each other.
- Every remote command is a structured command run by the Core executor, never a concatenated shell string.
- Secrets live only in the OS keychain, never in the database, logs, IPC responses, fixtures, docs or commits.
- Doctor stays read-only. CI checks that it exposes no mutating or privileged command.
- Call a feature verified only after it ran on a real server and the result is in `docs/verification/`.

## Before you open a pull request

<!--@include: ./developer-guide.md#required-checks-->

## Pull requests

- One change per pull request, with a short what and why.
- Update the document that owns the topic ([documentation index](https://github.com/shojibur/Ossiframe/blob/main/docs/README.md)).
- Add an "Unreleased" entry to the [changelog](https://github.com/shojibur/Ossiframe/blob/main/CHANGELOG.md) for user-visible changes.
