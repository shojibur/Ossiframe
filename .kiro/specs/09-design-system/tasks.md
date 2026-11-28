# Implementation Plan: Design System and Product Experience (S09)

## Overview

Tokens and primitives first, then the shell and the shared operation and approval views, then recomposition of the module UIs, Doctor, Deploy and the starter, then checks and the user's screenshot review. Frontend only. Tasks 4.1 to 4.4 can run in parallel once 1 to 3 are done.

## Tasks

- [ ] 1. Tokens, theme and typography
  - `packages/ui/src/theme.css` with light and dark tokens; apps and the starter import it instead of their own colours. Theme setting (System, Light, Dark) stored in `localStorage`. System font stack, 13 px base. Contrast table for the token pairs in `docs/design-system.md`.
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5_

- [ ] 2. Primitives and states
  - Development-only component gallery (`#gallery`, dev builds only).
  - `Button`, `IconButton`, `Input`, `Select`, `Checkbox`, `Field`, `Badge`, `Status`, `Kbd`, `Section`, `PageHeader`, `Toolbar`, `Tabs`, `DataTable`, `KeyValue`, `Dialog`, `ConfirmDialog`, `Notice`, `Mono`, `Code`, and the five state components. Add `lucide-react` and `@radix-ui/react-dropdown-menu` (check current versions first). Existing exports keep working.
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 3.1, 3.2, 6.1, 6.2, 7.1_

- [ ] 3. Shell, navigation and keyboard
  - `AppShell` inside `ServerWorkspace` (same props): server selector, grouped collapsible page navigation from `ModuleUi.group`/`section`/`icon` (optional, additive), whole-sidebar collapse, resizable sidebar and AI panel, first-time and disconnected states, `PageHeader` with connection status and actions, theme menu, `⌘K` quick switcher, arrow-key sidebar navigation, shortcuts inactive in inputs and the terminal.
  - _Requirements: 4.1, 4.2, 4.3, 4.4, 4.5, 7.2, 7.3, 7.4_

- [ ] 3a. First screens and review
  - [ ] 3a.1 Doctor Overview and Deploy Applications (list and detail header) on the new components, light and dark.
    - _Requirements: 1.5, 3.1, 4.8_
  - [ ] 3a.2 STOP: user visual review of the gallery and the two screens before migrating the remaining pages.
    - _Requirements: 9.2_

- [ ] 4. Shared views and recomposition
  - [ ] 4.1 Operation and approval: shared `OperationView` and `ApprovalDialog`; switch `ubuntu-provisioning/ui` and `app-deploy/ui` to them with all S04 and S05 disclosures and actions kept; replace their local `Section`, colours and states.
    - _Requirements: 5.1, 5.2, 5.3, 8.2_
  - [ ] 4.2 Monitoring and logs: reworked `MetricChart` and the monitoring page; the log view and toolbar; states.
    - _Requirements: 5.4, 5.5, 3.1_
  - [ ] 4.3 Terminal and AI assistant: tab strip and token xterm theme; the assistant side panel, settings and consent dialog in the new layout.
    - _Requirements: 5.6, 5.7, 8.2_
  - [ ] 4.4 Inventory and Doctor pages: Overview, Diagnostics, Security, Network, Services, Software, Reports with `PageHeader`, `DataTable`, `Status` and states.
    - _Requirements: 3.1, 3.2, 8.1_

- [ ] 5. Apps and starter
  - Doctor and Deploy set `group` and `icon` on their pages and use the shell. The starter's `App.tsx` and sample page use the shared components; the generator output differs only in those UI files; a generated app builds.
  - _Requirements: 4.2, 8.1, 8.3_

- [ ] 6. Checks and review
  - [ ] 6.1 `pnpm typecheck`, `pnpm lint`, production builds of both apps, the existing Rust checks; confirm no Rust, IPC or capability file changed.
    - _Requirements: 8.1, 8.2, 9.1_
  - [ ] 6.2 STOP: ask the user to review screenshots of each main page in light and dark mode in both apps and a generated app. Apply the requested changes.
    - _Requirements: 9.2_
  - [ ] 6.3 Update `docs/design-system.md` (tokens, components, rules, shortcuts) and the roadmap.
    - _Requirements: 9.3_

## Notes

- Frontend only; features are frozen. Live verification of S04, S05, S07 and S08 stays pending and is not blocked by S09.
- Do not commit, push or publish without explicit user approval.
- Delete build output after production builds (`tools/clean-build.sh`).
