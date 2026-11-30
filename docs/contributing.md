# Contributing

Thanks for helping. Ossiframe is open source under the [MIT License](https://github.com/shojibur/Ossiframe/blob/main/LICENSE). By contributing you agree to license your work under it and to follow the [Code of Conduct](https://github.com/shojibur/Ossiframe/blob/main/CODE_OF_CONDUCT.md).

The full rules are in [CONTRIBUTING.md](https://github.com/shojibur/Ossiframe/blob/main/CONTRIBUTING.md) in the repository. This page is the short path from "I want to help" to an open pull request.

## Ways to help

- **Report a bug or suggest an improvement.** Open an [issue](https://github.com/shojibur/Ossiframe/issues). Say what you did, what you expected and what happened.
- **Improve these docs.** Every page has an **Edit this page on GitHub** link at the bottom. For a larger change, preview it locally with `pnpm docs:dev`.
- **Fix a bug or add a feature.** Open an issue first for anything larger than a small fix, so the approach can be agreed before you spend time on it.
- **Write a module.** Follow [Custom modules](./custom-modules.md). A module needs no change to Core.

::: warning Security issues
Do not report a vulnerability in a public issue. Follow the private process in [SECURITY.md](https://github.com/shojibur/Ossiframe/blob/main/SECURITY.md).
:::

## Before you start

1. Read [Architecture](./architecture.md) and [Security](./security.md). They explain the layers and the guarantees a change must keep.
2. Set up a checkout with [Getting started](./getting-started.md).
3. Only connect to servers you are allowed to access. During development use disposable servers.

## Rules that matter most

- Apps depend on modules, and modules depend on Core. Never the other way round. Doctor and Deploy never depend on each other.
- Every remote command is a structured command run by the Core executor. No shell strings built by concatenation.
- Secrets live only in the OS keychain. Never in the database, logs, IPC responses, fixtures, docs or commits.
- Doctor stays read-only. CI checks that it exposes no mutating or privileged command.
- Do not call a feature verified until it ran on a real server and the result is recorded in `docs/verification/`.

The complete list, with the reasons, is in [CONTRIBUTING.md](https://github.com/shojibur/Ossiframe/blob/main/CONTRIBUTING.md#rules-for-changes).

## Before you open a pull request

<!--@include: ./developer-guide.md#required-checks-->

## Pull requests

- Keep each pull request to one change, with a short description of what and why.
- Update the document that owns the topic. Each topic has one owner, listed in the [documentation index](https://github.com/shojibur/Ossiframe/blob/main/docs/README.md).
- Add an entry under "Unreleased" in the [changelog](https://github.com/shojibur/Ossiframe/blob/main/CHANGELOG.md) for anything users will notice.
