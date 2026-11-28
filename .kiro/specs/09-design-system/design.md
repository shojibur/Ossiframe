# Design Document: Design System and Product Experience (S09)

## Overview

S09 rebuilds `@ossiframe/ui` into a small, consistent design system and recomposes Doctor, Deploy, the module UIs and the generated starter on it. The target feel is a compact, professional desktop tool: neutral colours, subtle 1 px borders, clear type, dense information, and colour used only for meaning (status, focus, the primary action). Linear's desktop app is the reference for density and restraint. Ossiframe copies none of its code, assets, icons, names or exact styling.

Frontend only. No backend, IPC, security boundary or module contract changes, except one additive, optional UI field (`ModuleUi.group` and `icon`, below).

Out of scope: new features, branding work (logo), animations beyond short state transitions, a visual test suite.

## What exists today

- `@ossiframe/ui`: 11 files, about 990 lines. Button (cva), Field and Input, Dialog (Radix), Notice, KeyValue, Mono, StatusBadge and StateBadge, SeverityBadge, the connection dialogs, ServerForm, `ServerWorkspace`, `MetricChart`, `AssistButton` and the format helpers.
- No design tokens. Colours are raw Tailwind classes: about 550 `slate-*` uses across 50 files. Dark mode works only through `dark:` variants that follow the OS; there is no theme setting.
- The shell is one fixed component: a server list sidebar, then a horizontal tab bar of module pages. Deploy shows 11 tabs per server (Overview, Preflight, Software, Plan, Operation, History, Applications, Monitoring, Logs, Terminal, Assistant) and Doctor about 10.
- Duplicated building blocks: `Section` boxes in both `ubuntu-provisioning/ui` and `app-deploy/ui`, two approval dialogs (provisioning `ApproveDialog`, app-deploy `ApprovePlanDialog`), two operation progress views (provisioning `OperationPage`, app-deploy `OperationView`), and ad-hoc empty, loading and error text in each page.
- No icon set, although `docs/design-system.md` names Lucide.

## Decisions

| Decision | Choice | Why | Rejected |
|---|---|---|---|
| Tokens | One `packages/ui/src/theme.css` with CSS variables for the Tailwind 4 `@theme`: neutral scale, surface levels (`bg`, `panel`, `raised`), `border`, `text`, `text-muted`, `accent` (one blue), semantic `ok`/`warn`/`error`/`info`, focus ring, radius (4 and 6 px), spacing on the 4 px scale, type scale (12, 13 base, 14, 16 px), and monospace. Light and dark values. Apps import this file instead of defining colours | One source of truth; dark mode by tokens, not `dark:` variants everywhere | A component library theme; per-app colours |
| Theme | Follows the OS by default; a System / Light / Dark setting in the app menu area, stored in `localStorage` (a UI preference, not data) | Expected in a desktop tool | OS only |
| Typography | System font stack (`-apple-system`, `system-ui`, …) at 13 px base, line height 1.4; headings at most 16 px semibold; `ui-monospace` for hosts, commands, ids and output | Dense and native; no font download | Bundled web fonts; large headings |
| Icons | `lucide-react` (ISC), imported per icon (tree-shaken), 14 to 16 px, always paired with a text label for status | Already named in `docs/design-system.md`; status must not rely on colour alone | Emoji; custom SVG set |
| Primitives | Shared `Button` (primary, secondary, ghost, danger; sizes sm and md), `IconButton` (always with `aria-label`), `Input`, `Select`, `Checkbox`, `Field`, `Badge`, `Status` (icon + label), `Kbd`, `Section` (title row + content; replaces both copies; a plain divider, not a card), `PageHeader` (title, short description, right-side actions, status), `Toolbar`, `Tabs` (for in-page subviews only), `DataTable` (dense rows, header, empty row; no sorting library), `KeyValue`, `Dialog` and `ConfirmDialog`, `Notice`, `Mono`, `Code` (bounded, plain text). The existing shadcn-style approach stays: Radix primitives plus `cva` and `tailwind-merge`. New Radix dependency only `@radix-ui/react-dropdown-menu` for the server selector and theme menu | Reuse the current stack; remove duplicates | A full component library |
| States | `LoadingState` (quiet skeleton rows or a small spinner with text after 300 ms), `EmptyState` (one sentence and at most one action), `ErrorState` (message, exit code and a bounded stderr excerpt where the backend gives one, retry), `DisconnectedState` (connect action) and `UnavailableState` (permission or unsupported, with the reason). Every module page uses them | `docs/design-system.md` requires distinct, honest states | Per-page text |
| Shell | `AppShell` replaces the inside of `ServerWorkspace` while keeping its props and behaviour. **Sidebar:** the app name and a server selector at the top (dropdown with search, connection state per server, Add server); below it the selected server's pages as a vertical navigation grouped into collapsible sections; the theme and settings at the bottom. Collapsed state per group is remembered. **Main area:** `PageHeader` with the server name, endpoint, connection status and Connect or Disconnect, then the page. Page groups come from the new optional `ModuleUi.group` (for example "Server", "Provisioning", "Applications", "Audit", "Tools") and `ModuleUi.icon`; ungrouped pages go under "Server". A module page keeps the same `{ serverId, connected }` props | 11 tabs do not fit; Linear-style grouped navigation scales and keeps density | Horizontal tabs; a router library |
| Keyboard | Visible focus everywhere (token focus ring). The sidebar is a list with arrow-key navigation. `⌘K` opens a quick switcher for servers and pages, built on the existing `Dialog`. `Esc` closes dialogs and panels. Shortcuts are shown with `Kbd`, are only active outside text inputs and the terminal, and each has a mouse path | Keyboard use without hidden features | Global shortcuts that steal terminal keys |
| Operation progress | One shared `OperationView`: header (kind, state, started, duration), a step list (status icon, title, duration, exit code), the selected step's bounded output in `Code`, verification results as a `DataTable`, and the state-specific actions already provided (Cancel after current step, Reconcile, Mark resolved, Roll back). Provisioning and app-deploy both use it; each passes its own data and actions | Same experience, no duplicated logic | Merging the two backends |
| Approval | One shared `ApprovalDialog` layout: target and host key, what changes (packages, files, services, users, database), privileges, resources, recovery limits, and the digest under a collapsed technical details row. Both approval flows feed it. All required disclosures from S04 and S05 stay | Consistency; easier to review | Removing disclosures for brevity |
| Charts | `MetricChart` reworked: token colours, thin lines, a light grid, an axis label at the min and max only, a hover readout with the value and time, gaps for missing samples (kept), and fixed heights in a compact grid | Readable, dense, and no chart library | A chart library |
| Logs | Monospace log view with a sticky toolbar (source, filters, search, tail, pause, copy, export), line numbers off by default, marker lines styled as muted separators, and virtualised rendering only if 5,000 lines are measurably slow (checked, not assumed) | Dense and fast | Card per entry |
| Terminal | Tab strip in the shell style, the xterm theme from tokens (light and dark), the notices as a slim banner, and full screen kept | Consistent look | Separate styling |
| AI assistant | A right-side panel (sheet) with a compact header (provider, consent status), the three answer sections as plain-text blocks with small headings, evidence sources collapsed, and the composer at the bottom | Matches the shell; keeps answers readable | Chat bubbles |
| Restraint | No cards around everything (sections with headings and dividers instead), no gradients, no shadows except on menus and dialogs, no oversized headings, no decorative illustrations, no colour without meaning | The requested direction | Generic dashboard styling |

## Recomposition

- `ServerWorkspace` keeps its API, so Doctor, Deploy and the starter switch over by updating dependencies, then setting `group`/`icon` on their pages.
- Every module UI replaces its local `Section`, inline colour classes and ad-hoc states with shared components, and keeps its logic and IPC calls unchanged.
- Doctor's own pages (Overview, Diagnostics, Security, Network, Services, Software, Reports) use `PageHeader`, `DataTable`, `Status` and the state components.
- The starter template's `App.tsx` and its sample module page use the same components; the generator output changes only in those UI files.

## Accessibility

WCAG AA contrast for text and status in both themes (checked with the token values), visible focus, labels for every control and icon button, status as icon plus text, dialogs that trap focus and restore it, `prefers-reduced-motion` respected.

## Verification

- `pnpm typecheck`, `pnpm lint` and the production builds pass; the Rust checks still pass, since no backend changes.
- A contrast check of the token pairs (a small script or a documented table in `docs/design-system.md`).
- The user reviews screenshots of each main page in light and dark mode in both apps, plus a generated app, before S09 closes. No automated visual or end-to-end tests (engineering rule).

## Approval refinements (binding)

1. **Sidebar and panel sizing.** The whole sidebar can collapse (toggle in the page header and `⌘\`) and expand again. The sidebar and the AI panel are resizable by a drag handle that also works with arrow keys; widths have a minimum and maximum and are remembered locally.
2. **Typography.** 13 px base. Page titles 18 to 20 px semibold. Key metrics (CPU, memory, counts) 22 to 24 px with tabular figures. Section titles 13 to 14 px semibold. Labels and secondary text 12 px.
3. **Workflow navigation.** Navigation follows what the user does, not one entry per module page. Pages that share a `ModuleUi.section` appear as one sidebar entry, and their pages become in-page tabs under the page header. Provisioning is one entry, "Provisioning", with tabs Software (default), Preflight, Plan, Operation and History, so Preflight and Plan stay reachable without filling the sidebar. Proposed sidebar for Deploy: Overview, Applications, Provisioning, Monitoring, Logs, Terminal, Assistant. For Doctor: Overview; Audit (Diagnostics, Security, Network, Services, Software, Reports); Monitoring, Logs, Assistant.
4. **First-time experience.** With no servers, the main area explains what Ossiframe needs (host, user, SSH key, and that the host key is verified before anything runs) with one "Add server" action. A selected but disconnected server shows its endpoint, the pinned fingerprint and a Connect action instead of empty pages.
5. **Component gallery.** A development-only gallery of every shared component in both themes, in `packages/ui`, shown by the apps only when `import.meta.env.DEV` and the URL hash is `#gallery`. Sample data in it is labelled as sample data. No Storybook, no new dependency; production builds do not include it.
6. **Unchanged.** All existing functionality, operation disclosures and security boundaries stay as they are. No backend changes.

Implementation order: tokens, primitives and the shell first; then one Doctor Overview and one Deploy Applications screen in light and dark mode; then STOP for visual review before migrating the remaining pages.

