# Architecture Decisions

Each ADR separates **accepted decisions** from **unverified assumptions** (expected behavior not yet tested) and **open questions**. When implementation contradicts an assumption, update the ADR in the same change. To reverse an accepted decision, add a dated "Revised" entry explaining why.

| ADR | Topic | Status |
|---|---|---|
| [0001](0001-local-first-and-stack.md) | Local-first architecture and technology stack | Accepted, revised 2026-11-29 |
| [0002](0002-skeleton-and-modules.md) | Reusable skeleton and module boundaries | Accepted |
| [0003](0003-ssh-and-credentials.md) | SSH, authentication and credential storage | Accepted, revised 2026-11-29 |
| [0004](0004-remote-execution-and-privilege.md) | Remote execution and privileged operations | Accepted, with open questions, revised 2026-11-29 |
| [0005](0005-provisioning-and-config-ownership.md) | Server provisioning and configuration ownership | Accepted, with open questions, revised 2026-11-29 |
| [0006](0006-application-and-runtime-extensibility.md) | Application and runtime extensibility | Accepted, revised 2026-11-29 |
| [0007](0007-project-generation-and-distribution.md) | Independent project generation and distribution | Accepted, with open questions, revised 2026-11-29 |
| [0008](0008-interactive-terminal.md) | Interactive terminal (the one generic shell exception) | Accepted |
| [0009](0009-ssh-filesystem.md) | SSH filesystem (the one generic file access exception) | Accepted |
| [0010](0010-ssh-tunneling.md) | SSH tunneling (local forwarding only, loopback listeners) | Accepted |
