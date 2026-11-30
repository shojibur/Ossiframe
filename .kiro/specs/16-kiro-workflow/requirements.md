# Requirements Document

## Introduction

S16 improves how Ossiframe is developed with Kiro. It adds no application feature. It covers conditional steering, a manual release-readiness workflow, local agent hooks, two read-only specialist agents, a check of the starter `ossiframe-module` skill, and a proposal (not an implementation) for a small property-based testing workflow.

Constraints: nothing is committed, pushed or published without the maintainer's approval; hooks never connect to a server; the existing testing policy ("small plain unit tests, no property-testing framework") is unchanged until the maintainer approves a change.

## Requirements

### Requirement 1: Steering

1. The always-included files (`product`, `engineering`, `tech`, `structure`) SHALL keep the architecture and security rules, with outdated statements corrected.
2. Conditional steering SHALL exist for Rust, the frontend, modules and the generator, and documentation, each selected by `fileMatchPattern` and written as additions to `engineering.md` without repeating it.
3. A manual steering file (`inclusion: manual`) SHALL define a release-readiness workflow that follows `docs/release.md`, runs local checks only, and stops before any tag, push, publish or commit.
4. No two steering files SHALL give contradictory instructions.

### Requirement 2: Agent hooks

1. Four hooks SHALL exist: Doctor security boundary and IPC capabilities; Rust formatting and targeted tests; module composition and generator; documentation build and consistency.
2. Hooks SHALL reuse existing checks (`tools/check-doctor-boundary.sh`, the drift tests, `ossiframe-cli list --json`, the generator tests, `pnpm docs:build`) and SHALL run only for the files they apply to. No hook SHALL run a full workspace build on every save.
3. Hooks SHALL NOT connect to a server, deploy, commit, push, publish, generate a project or change tracked files, and SHALL use cargo offline.
4. Hook output SHALL go to git-ignored `target/kiro-hooks/`, with a short summary and exit code 1 on failure.
5. The configuration SHALL use the formats in the current Kiro documentation, and a script SHALL validate it without Kiro.

### Requirement 3: Specialist agents

1. `ossiframe-security-reviewer` and `ossiframe-module-architect` SHALL be Kiro custom agents with `write` and `web` excluded, no MCP or powers, a read-only shell allow list and deny rules for commits, pushes, deletion, network and package managers.
2. Each SHALL load the steering and documents it needs as `resources`, within the Kiro limits (32 files, 100000 characters).
3. Each SHALL be run on real work, and its findings, its usefulness and the fixes it led to SHALL be recorded.

### Requirement 4: Developer skill

1. The starter `ossiframe-module` skill SHALL be verified in a newly generated standalone app: generate, add a module as the skill says, build, test, lint and type-check. Defects found SHALL be fixed.

### Requirement 5: Property-based testing proposal

1. A proposal SHALL describe a small Kiro Correctness workflow for argument quoting and module dependency resolution, with the properties written as EARS statements.
2. The proposal SHALL NOT add a dependency or change the testing policy. It SHALL state what needs the maintainer's approval.
3. Feasibility SHALL be shown by a throwaway prototype outside the repository, including a check that the properties detect a broken implementation.

### Requirement 6: Records

1. `docs/verification/s16-kiro-workflow.md` SHALL hold real results only and SHALL list what could not be verified, including everything that needs Kiro itself.
2. Contributor documentation SHALL describe the `.kiro/` workflow, and CI SHALL run the configuration validator.
