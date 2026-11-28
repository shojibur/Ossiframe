# Implementation Plan: AI Infrastructure Copilot (S07)

## Overview

New read-only operations first, then the copilot crate, its commands and UI, the contextual buttons, app and generator wiring, docs, and a live check with the user's own key. Core is unchanged. Plain unit tests only for the high-risk parts.

## Tasks

- [x] 1. Read-only diagnostic operations (`modules/linux-inventory`)
  - `service-status {unit}`, `service-logs {unit, lines}`, `nginx-error-log {lines}`, `http-check {host}` as in the design. Typed argument validation (systemd unit name pattern, lines 1 to 200, `DomainName`), absolute program paths, bounded output, permission errors as `unavailable`.
  - Unit tests: argument validation (hostile unit names, out-of-range lines, invalid host); parsers; no command is privileged.
  - _Requirements: 4.3_

- [x] 2. Copilot core (`modules/ai-assistant`)
  - [x] 2.1 Crate, tools, contexts, redaction
    - Dependencies `ossiframe-core`, `serde`, `serde_json`, `tokio`, `reqwest` (rustls, JSON, no default features).
    - Explicit tool allowlist (every tool listed, including no-argument ones), checked against the registry; names, schemas, reverse mapping; log tools marked sensitive. Context enum and bundles, first questions and domain notes, size caps. Redaction, log masking and dropping auth-header lines.
    - Unit tests: tool round trip and unknown tool; an unlisted registered operation is not a tool; auth-header lines dropped; contexts exclude `.env`, passwords, keys, SSH path and username; redaction and masking cases; caps.
    - _Requirements: 4.1, 4.2, 5.1, 5.2, 5.3, 7.1_
  - [x] 2.2 Provider clients
    - Check current Anthropic Messages and OpenAI Responses docs first (tool calling, auth headers, default model ids); record URLs and date in a comment. Request building and parsing into one shape; short errors.
    - Unit tests from inline JSON for both providers.
    - _Requirements: 1.4, 6.4, 7.3_
  - [x] 2.3 Loop and answer format
    - Bounded loop with an injected tool runner; limits including 9 requests and 128 KiB sent per question; cancel; untrusted-data wrapping; system prompt with the three sections and domain notes; section parsing with raw-text fallback.
    - Unit tests with a fake provider and runner: stops at limits, on cancel and at a final answer; invalid tool arguments run nothing; history keeps the last 10 messages.
    - _Requirements: 6.1, 6.2, 6.3, 7.1, 7.2, 8.1, 8.2_

- [x] 3. Tauri commands (feature `tauri`)
  - Commands from the design using the vault, the store (settings, consent including the separate log choice, operation and app records) and `dispatch::run_operation`. Nothing sent before consent; log tools offered only with log consent. History keyed by server id, pinned host key fingerprint and provider. `operation` and `app` contexts refused unless they belong to the selected server.
  - Unit tests: key IPC is write-only; no response or `Debug` contains a key; no request without consent; no log tool without log consent; contexts from another server refused; a changed host key or provider gives a new conversation.
  - _Requirements: 1.1, 1.2, 1.3, 2.1, 5.4, 10.1_

- [x] 4. UI
  - [x] 4.1 `@ossiframe/ui` hook and copilot UI
    - `AssistProvider`, `useAssist()`, `AssistButton` (renders nothing without a provider). In `modules/ai-assistant/ui`: side panel, Assistant tab, settings, consent dialog, answer sections, evidence sources and data sent, Cancel, Clear. Typed client wrappers.
    - _Requirements: 1.1, 3.3, 3.4, 5.4, 5.5, 6.4_
  - [x] 4.2 Contextual buttons
    - Doctor: Analyze with AI (scan results, overview), Explain finding. `ubuntu-provisioning/ui`: Diagnose failure (Operation page). `app-deploy/ui`: Diagnose failure, Ask about this app. Server overview: Analyze with AI. No request on page open.
    - _Requirements: 2.2, 3.1, 3.2, 3.4_

- [x] 5. Apps, generator, docs and quality gate
  - Register in Doctor and Deploy with their tool lists; wrap in `AssistProvider`; extend Doctor drift tests. Generator catalog entry; CI generated-projects job builds an app with it.
  - Docs: `docs/security.md` (data flow), developer guide, known limitations, install (keychain item). Full CI checks pass.
  - _Requirements: 4.5, 9.1, 9.2_

- [ ] 6. Live verification
  - [ ] 6.1 STOP: ask the user to add their own key in the app (never in chat) and to approve the tests on the Doctor server (read-only) and the Deploy server.
    - _Requirements: 11.1_
  - [ ] 6.2 Run and record the checks in Requirement 11 in `docs/verification/s07-ai-assistant.md`, without the key and with addresses sanitized.
    - _Requirements: 11.1_

## Notes

- The S05 and S06 live checks continue in parallel; they do not depend on S07.
- Do not commit, push or publish without explicit user approval.
