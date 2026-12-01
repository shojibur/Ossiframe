---
layout: home
title: Ossiframe
titleTemplate: A local-first framework for Linux server apps

hero:
  name: Ossiframe
  text: Desktop apps for Linux servers, built on one framework
  tagline: Ossiframe is an open-source, local-first framework for desktop apps that manage Linux servers over SSH. Ossiframe Doctor and Ossiframe Deploy are the first two apps built on it.
  image:
    src: /brand/ossiframe.png
    alt: Ossiframe
  actions:
    - theme: brand
      text: Download v0.1.0
      link: /downloads
    - theme: brand
      text: Get started
      link: /getting-started
    - theme: alt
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

## Download

[Ossiframe v0.1.0](https://github.com/shojibur/Ossiframe/releases/tag/v0.1.0) runs on macOS with Apple Silicon and manages Ubuntu 24.04 servers over SSH. There are no builds for Intel Macs, Windows or Linux desktops. The build is not notarized, so macOS asks you to confirm the first launch: [install guide](./install.md).

<div class="ossi-cta-block">

**Not sure what to build?** Eight recipes combine existing modules. Each has a command that generates the app, in a standalone or a local development mode, and shows how far its modules have been verified.

[Explore App Recipes](./modules.md#what-can-you-build-with-ossiframe){.ossi-cta}

</div>

## What the framework gives you

- **SSH with pinned host keys.** A changed key blocks the connection until you trust the new one.
- **Credentials in the OS keychain.** Never in SQLite, logs or IPC responses.
- **Typed remote commands.** The frontend calls intent-level commands; Rust builds each remote command from a program, arguments and a privilege.
- **Operations that handle unknown outcomes.** A plan is approved before it runs. After a dropped connection the app reads the server's state and never retries blindly.
- **Compile-time modules and a shared UI.** There are ten modules. Each app registers the ones it uses, and anything privileged or interactive needs an opt-in flag.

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

v0.1.0 is early software. [Compatibility](./compatibility.md) lists what has run on real servers, and [Known limitations](./known-limitations.md) lists the rest.

</div>
