# Requirements Document

## Introduction

S09 turns `@ossiframe/ui` into a compact, consistent design system and recomposes Doctor, Deploy, the module UIs and the generated starter on it. Frontend only; backend behaviour and security boundaries stay unchanged. These requirements are derived from `design.md`.

## Glossary

- **Token**: a named CSS variable for a colour, size, radius or font, with light and dark values.
- **AppShell**: the sidebar, server selector, page navigation and page header shared by all apps.
- **State components**: `LoadingState`, `EmptyState`, `ErrorState`, `DisconnectedState`, `UnavailableState`.

## Requirements

### Requirement 1: Tokens and themes

1. All colours, radii, spacing, type sizes and fonts used by shared components SHALL come from Tokens defined once in `@ossiframe/ui`.
2. Light and dark values SHALL exist for every colour Token.
3. THE theme SHALL follow the OS by default and SHALL offer System, Light and Dark, remembered locally.
4. Text and status colours SHALL meet WCAG AA contrast in both themes.
5. THE base font size SHALL be 13 px with a system font stack; page titles SHALL be 18 to 20 px; key metrics SHALL be 22 to 24 px with tabular figures.

### Requirement 2: Primitives

1. `@ossiframe/ui` SHALL provide the primitives listed in the design, built on the existing Radix, `cva` and `tailwind-merge` approach.
2. Status SHALL always be shown as an icon plus a text label.
3. Icon-only buttons SHALL have an accessible label.
4. Existing exports SHALL keep working until every caller is migrated.

### Requirement 3: States

1. Every module and app page SHALL show loading, empty, error, disconnected and unavailable conditions with the State components.
2. Errors SHALL show the backend's message and, where provided, the exit code and a bounded stderr excerpt; never invent success.

### Requirement 4: Shell and navigation

1. THE AppShell SHALL show the app name, a server selector with each server's connection state and an Add server action, and the selected server's pages as grouped, collapsible navigation.
2. `ModuleUi` SHALL gain optional `group` and `icon` fields; pages without a group SHALL appear under "Server".
3. THE page header SHALL show the server name, endpoint, connection status and the connect or disconnect action.
4. `ServerWorkspace` SHALL keep its current props and behaviour (hooks, dialogs, host key flows).
5. THE collapsed state of groups and the selected server SHALL be remembered locally.
6. THE whole sidebar SHALL be collapsible, and the sidebar and the AI panel SHALL be resizable by pointer and keyboard within limits, remembered locally.
7. Pages that share a `ModuleUi.section` SHALL appear as one navigation entry with in-page tabs; Provisioning SHALL be one entry.
8. With no servers, and for a disconnected server, THE main area SHALL show a first-time or connect state instead of empty pages.

### Requirement 5: Shared views

1. Provisioning and application operations SHALL use one shared operation view with header, step list, bounded step output, verification results and the existing actions.
2. Both approval flows SHALL use one shared approval dialog that keeps every disclosure required by S04 and S05, with the digest under technical details.
3. Operation and approval behaviour (polling, cancel, reconcile, mark resolved, roll back, plan expiry) SHALL be unchanged.
4. Monitoring charts SHALL use Token colours, show gaps for missing samples and offer a hover readout.
5. THE log view SHALL be monospace and dense, with a sticky toolbar and marker lines visibly distinct from log lines.
6. THE terminal SHALL use a Token-based xterm theme in light and dark and keep its notices, tabs and full screen.
7. THE AI assistant SHALL open as a side panel with its consent, settings and answer sections in the new layout, and SHALL still send nothing except on the user's click.

### Requirement 6: Restraint

1. Pages SHALL use sections with headings and dividers rather than a card around each block.
2. THE UI SHALL use no gradients, no decorative illustrations, shadows only on menus and dialogs, and colour only for meaning.

### Requirement 7: Keyboard and accessibility

1. Every control SHALL be reachable by keyboard with a visible focus ring.
2. THE sidebar SHALL support arrow-key navigation.
3. `⌘K` SHALL open a quick switcher for servers and pages; `Esc` SHALL close dialogs and panels.
4. Shortcuts SHALL be inactive while typing in inputs or the terminal, and each SHALL have a mouse equivalent.
5. Dialogs SHALL trap and restore focus; `prefers-reduced-motion` SHALL be respected.

### Requirement 8: Recomposition and boundaries

1. Doctor, Deploy and the starter SHALL use the shared components; module UIs SHALL drop their local `Section` copies, inline colour classes and ad-hoc states.
2. No Rust code, IPC command, capability file or security boundary SHALL change, and no AI request SHALL become automatic.
3. Generated apps SHALL build, and their output SHALL differ from before only in UI files.

### Requirement 9: Verification

1. `pnpm typecheck`, `pnpm lint`, the production builds and the existing Rust checks SHALL pass.
2. THE user SHALL review screenshots of each main page in light and dark mode in both apps and a generated app before S09 closes.
3. `docs/design-system.md` SHALL describe the Tokens, components, rules and shortcuts as built.
4. A development-only component gallery SHALL show every shared component in both themes, without new dependencies, and SHALL NOT be part of production builds.
