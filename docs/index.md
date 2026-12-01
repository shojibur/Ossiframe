---
layout: home
title: Ossiframe
titleTemplate: One foundation. Endless infrastructure tools.

hero:
  name: Ossiframe
  text: One foundation. Endless infrastructure tools.
  tagline: An open-source, local-first framework for desktop apps that manage Linux servers over SSH. Ossiframe Doctor and Ossiframe Deploy are the first two apps built on it.
  image:
    src: /brand/ossiframe.png
    alt: Ossiframe
  actions:
    - theme: brand
      text: Get started
      link: /getting-started
    - theme: brand
      text: Explore App Recipes
      link: /modules#what-can-you-build-with-ossiframe
    - theme: alt
      text: Architecture
      link: /architecture
    - theme: alt
      text: View on GitHub
      link: https://github.com/shojibur/Ossiframe

features:
  - icon:
      src: /brand/doctor.png
      alt: Ossiframe Doctor icon
    title: Ossiframe Doctor
    details: Read-only discovery, audit and diagnostics. It registers no mutating or privileged command and works on servers Deploy never touched.
    link: /doctor
    linkText: Doctor guide
  - icon:
      src: /brand/deploy.png
      alt: Ossiframe Deploy icon
    title: Ossiframe Deploy
    details: Provisions Ubuntu servers and deploys Laravel, PHP and static sites from Git, after you review and approve a plan.
    link: /deploy
    linkText: Deploy guide
  - icon:
      src: /brand/starter.png
      alt: Starter app icon
    title: Your own app
    details: Generate an app from the starter template, choose the modules it needs, and write your own modules without changing Core.
    link: /custom-modules
    linkText: Build a module
---

<div class="ossi-home vp-doc">

<div class="ossi-cta-block">

**Not sure what to build?** Explore eight ready combinations of existing modules. Each has a command that generates the app, in a standalone or a local development mode, and says how far its modules have been verified.

[Explore App Recipes](./modules.md#what-can-you-build-with-ossiframe){.ossi-cta}

</div>

## What the framework gives you

- **SSH with pinned host keys.** A changed key blocks the connection until you trust the new one.
- **Credentials in the OS keychain.** Never in SQLite, logs or IPC responses.
- **Typed remote commands.** The frontend calls intent-level commands; Rust builds each remote command from a program, arguments and a privilege.
- **Operations that handle unknown outcomes.** Plans are approved before they run, and a dropped connection is reconciled, never retried blindly.
- **Compile-time modules and a shared UI.** Ten modules today, registered explicitly, with opt-in flags for anything privileged or interactive.

## Quick start

```bash
git clone https://github.com/shojibur/Ossiframe
cd Ossiframe
pnpm install
pnpm run doctor                              # Doctor in development mode
cargo run -p ossiframe-cli -- list           # modules, presets and opt-in flags
```

Continue with [Getting started](./getting-started.md), or read the [architecture](./architecture.md).

## Status

Ossiframe is early software. [v0.1.0](https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0) is the first release, with builds for macOS on Apple Silicon. What has run on real servers is listed in [Compatibility](./compatibility.md); everything else is in [Known limitations](./known-limitations.md).

</div>
