---
layout: home
title: Ossiframe
titleTemplate: A local-first framework for Linux server apps

hero:
  name: Ossiframe
  text: Local-first desktop apps for Ubuntu servers
  tagline: An open-source framework for building them over SSH. Ossiframe Doctor and Ossiframe Deploy are built on it.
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
      text: App recipes
      link: /modules#recipes

features:
  - icon:
      src: /brand/doctor.png
      alt: Ossiframe Doctor icon
    title: Ossiframe Doctor
    details: Read-only discovery, audit and diagnostics for Ubuntu 24.04 servers. It registers no mutating or privileged command.
    link: /doctor
    linkText: Doctor guide
  - icon:
      src: /brand/deploy.png
      alt: Ossiframe Deploy icon
    title: Ossiframe Deploy
    details: Provisions Ubuntu servers and deploys Laravel, PHP and static sites from Git after you approve a plan.
    link: /deploy
    linkText: Deploy guide
  - icon:
      src: /brand/starter.png
      alt: Starter app icon
    title: Your own app
    details: Generate an app from the starter template, pick its modules and write your own without changing Core.
    link: /custom-modules
    linkText: Build a module
---

<div class="ossi-home vp-doc">

## What the framework provides

- **Pinned SSH host keys.** An unknown or changed key stops the connection before authentication, until you trust it.
- **Credentials in the OS keychain.** Never in SQLite, logs or IPC responses.
- **Typed remote commands.** Rust builds each command from a program, arguments and a privilege; the frontend calls intent-level commands.
- **Operations that handle unknown outcomes.** Plans are approved before they run. After a dropped connection the app reads the server's state instead of retrying.
- **Compile-time modules and a shared UI.** Ten modules; anything privileged or interactive needs an opt-in flag.

## Quick start

```bash
git clone https://github.com/shojibur/Ossiframe
cd Ossiframe
pnpm install
pnpm run doctor                              # Doctor in development mode
cargo run -p ossiframe-cli -- list           # modules, presets and opt-in flags
```

Next: [Getting started](./getting-started.md) or [Architecture](./architecture.md).

</div>
