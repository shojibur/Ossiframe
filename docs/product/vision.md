# Product Vision

**Ossiframe**: a local-first framework for desktop apps that manage Linux servers over SSH.

## Problem

Every team that builds a tool for managing remote servers solves the same problems again: SSH authentication, host verification, credential storage, remote execution with streaming and timeouts, recovery when a connection drops mid-operation, OS detection, and a desktop UI. These parts are security-sensitive and easy to get wrong.

## Product

Ossiframe is a local-first framework for building desktop applications that manage remote infrastructure over SSH. It has three layers:

1. **Core**: the reusable skeleton (`ossiframe-core`, `ossiframe-ssh`, `ossiframe-desktop`, `@ossiframe/ui`, `@ossiframe/client`). Connections, credentials, remote execution, operations, persistence, module contracts and a shared desktop foundation.
2. **Modules**: optional, independently selectable capabilities such as Linux inventory, auditing, monitoring, logs, Ubuntu provisioning (NGINX, PHP, MySQL) and application deployment (Laravel, PHP, static sites).
3. **Applications**: products that combine Core and modules. The first two are **Ossiframe Deploy** (provision and deploy) and **Ossiframe Doctor** (discover, audit, diagnose).

A developer generates an application, picks modules, adds their own module against the public module contracts, and ships it without changing Core.

## Long-term vision

An open-source foundation for infrastructure management applications across operating systems, providers, runtimes and deployment environments.

## Principles

- Local-first. No required backend, cloud account, subscription or AI provider.
- The user owns the infrastructure. Hosted applications keep running if Ossiframe apps are closed or uninstalled.
- SSH is the only management channel in the initial release.
- Servers are general-purpose, never "PHP servers" or "Node servers". Runtimes are installed independently and can coexist.
- Operations are transparent: the user sees what will run, what ran, and the real result.
- Recovery-oriented: an unknown outcome is reported as unknown, never as success or failure.
- Real functionality only. Mock data is allowed only in a clearly labeled demo mode or isolated UI development.
- Capabilities are labeled verified or unverified based on evidence.

## Target users

| User                                           | Primary interest                                                  |
| ---------------------------------------------- | ----------------------------------------------------------------- |
| Software developers building infra tools       | Core and modules as a foundation (primary audience)               |
| Freelancers, agencies, indie SaaS developers   | Deploy as a self-hosted alternative to paid server control panels |
| DevOps and infrastructure engineers            | Doctor for audits; Core for internal tools                        |
| System administrators                          | Doctor diagnostics on servers they did not build                  |
| Hosting providers                              | Custom branded control panels built on Core                       |
| Homelab enthusiasts and open-source developers | Lightweight local tools, extensible modules                       |

The primary customer is the **developer building an infrastructure application**. Deploy and Doctor prove Core works and are useful on their own.

## What makes it different

- It is a framework for building infra apps, not one more control panel.
- It runs locally and talks SSH directly, with no agent or SaaS in between.
- Doctor reports separate verified findings, inferred relationships, failed checks and unsupported checks, instead of one opaque score.
