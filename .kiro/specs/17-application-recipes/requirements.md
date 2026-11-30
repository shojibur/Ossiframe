# Requirements Document

## Introduction

S17 extends the Modules page of the documentation site with a gallery of application recipes: ready combinations of existing modules that `ossiframe-cli new` can generate today. A section explains what a developer does not have to build because Core already does it. A last section lists application ideas that need a custom module. It adds no application feature, no dependency and no screenshots. The two kinds of content must never be confused, and nothing may be claimed that is not implemented or verified.

## Requirements

### Requirement 1: Recipe gallery

1. The Modules page SHALL have a section "What can you build with Ossiframe?" with eight recipes: Server Monitor, SSH Workspace, Security Auditor, Remote File Manager, Database Gateway, AI Server Assistant, PHP Hosting Manager and Server Log Explorer.
2. Each recipe SHALL show a concise description, the modules it uses, the opt-in flags it needs (or none), its verification status, and a working `ossiframe-cli new` command.
3. Every recipe SHALL use only modules that exist in the catalog. A recipe SHALL NOT describe behavior the modules do not have.
4. The status SHALL use the project vocabulary (Verified live, Partly verified, Implemented, Not verified) and follow `docs/compatibility.md`. Where a recipe depends on an unverified module it SHALL say so.
5. A recipe that changes servers (root, files, tunnels, a terminal) SHALL say what its opt-in flags allow.

### Requirement 2: Interactive selector

1. A lightweight Vue component in the VitePress theme SHALL let the reader select a recipe and copy its generator command.
2. The component SHALL use existing theme variables, work in light and dark mode, be keyboard accessible and responsive down to a phone width, and render all recipes in the static HTML.
3. The component SHALL add no dependency and no script from outside the repository.

### Requirement 3: Custom module concepts

1. A section "Extend with custom modules" SHALL list Docker Manager, Kubernetes Desktop, WordPress Manager, Backup Manager, Database Manager, GPU Server Manager and Node.js/Python Hosting Manager.
2. Each concept SHALL be labelled as a concept that needs custom development, SHALL say which existing recipe or modules it could start from, and SHALL NOT claim functionality, support or verification.
3. The section SHALL point to the custom module guide and to `ossiframe-cli new-module`.

### Requirement 4: Validation

1. Every recipe SHALL be validated against `ossiframe-cli list --json` (modules exist, opt-in flags match the catalog) and against the real CLI with `--dry-run` using the exact command shown, and the dry run SHALL write nothing.
2. The validation SHALL be a script that CI runs, so a catalog or flag change that breaks a recipe fails the build.

### Requirement 5: Site

1. The production site build SHALL pass, including the dead-link check.
2. The page SHALL be reachable from the existing navigation; no navigation change is needed unless a new page is added.
3. The design SHALL stay minimal and consistent with the rest of the site.

### Requirement 6: What Ossiframe already does for you

1. The Modules page SHALL have a section "What Ossiframe already does for you" between the recipes and the custom module ideas. It SHALL list the hard parts a developer does not have to build, each with what Ossiframe does and a link to the owning document.
2. Every statement SHALL be true of the code in this repository and SHALL NOT claim live verification that does not exist. The AI assistant and password login SHALL be described with their verification status.
3. The section SHALL show the real size of a minimal module (the generated example) so a developer can judge the work left, and SHALL say that code that runs is not the same as verified, with a link to Compatibility.
4. The tone SHALL stay plain and factual, as the documentation steering requires: the persuasion is the specific list, not adjectives.

### Requirement 7: Smaller ideas for a first module

1. Under "Extend with custom modules", a subsection "Smaller ideas for a first module" SHALL list ideas that need one or two read-only operations and a page.
2. Each idea SHALL be labelled a concept, name the recipe it could start from, state the custom work, and SHALL NOT claim that it works or that the SSH user can read the data on every server.
3. The text SHALL point to the `ports` example module (`--with-example-module`) as a complete read-only module to copy.

