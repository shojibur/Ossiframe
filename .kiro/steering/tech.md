---
inclusion: always
---
# Technology

Approved starting stack (see `docs/decisions/`):

- Desktop: Tauri 2. Backend: Rust (Tokio). Frontend: React + TypeScript, Tailwind CSS, the shared components in `@ossiframe/ui` (no shadcn/ui; see ADR-0001 revision).
- SSH: russh, used only inside `ossiframe-ssh`. Live evidence is in `docs/verification/`; claim only what is recorded there.
- Credentials: OS keychain through `keyring-core`, used only inside `ossiframe-desktop`. Only the macOS login keychain has a backend (`apple-native-keyring-store`); other platforms report it as unavailable.
- Persistence: SQLite, inside `ossiframe-desktop`.
- Workspaces: Cargo (Rust), pnpm (frontend). Monorepo.
- Server side: SSH plus native Ubuntu tools. No remote agent.
- Server targets: Ubuntu 24.04 first; Ubuntu 26.04 only after verification. Database: MySQL first, PostgreSQL later. Web server: NGINX. Framework: Laravel first.
- Primary dev platform: macOS Apple Silicon. Keep the app light enough for 8 GB machines.

Rules:
- Never implement cryptography or SSH protocol code.
- Check current official docs for Tauri 2 and russh APIs instead of relying on memory.
- Add a dependency only when it is needed. It must be maintained and permissively licensed.
- If a chosen technology shows a material limitation or security problem, report it and revisit the ADR. Do not silently switch.
