---
inclusion: fileMatch
fileMatchPattern: ["apps/*/src/**", "packages/**/*.ts", "packages/**/*.tsx", "packages/**/*.css", "modules/*/ui/**", "templates/starter/src/**", "**/vite.config.ts", "**/tauri.conf.json"]
---
# Frontend

Applies on top of `engineering.md`.

## IPC and safety
- Call the backend only through the typed wrappers in `@ossiframe/client`. No generic shell, file or HTTP access from the UI.
- Render remote output as text. No `dangerouslySetInnerHTML` on server data.
- Secrets are write-only from the UI: the backend never returns them, so never display a saved secret.
- `tauri.conf.json` keeps the strict CSP and `freezePrototype: true`. The only relaxation is `style-src-elem 'self' 'unsafe-inline'` for apps that enable the terminal (xterm adds `<style>` elements at run time); never add `unsafe-inline` to `script-src` or `style-src`. A library that assigns to built-in prototypes breaks the app with a white screen; patch it at build time as `apps/deploy/vite.config.ts` does for xterm, never by turning the freeze off.

## Design system
- Use the components and tokens in `@ossiframe/ui` (`docs/design-system.md`). No new UI library, no inline colours, no gradients or decorative effects.
- Status is an icon plus a label. Keep 13 px base text and the existing type scale.
- Module pages declare `ModuleUi` (`id`, `title`, `Page`, optional `group`, `section`, `icon`, `offline`). Each module page ships a default icon; apps may override grouping and titles in `src/modules.ts`.
- Check narrow windows (900 × 600) for truncation and hidden actions.

## Checks
`pnpm typecheck`, `pnpm lint`, `pnpm build`. Production builds use `safari16` as the target, so avoid APIs newer than that.
