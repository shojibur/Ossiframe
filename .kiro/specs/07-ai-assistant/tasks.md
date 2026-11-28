# Implementation Plan: AI Assistant (S07)

## Overview

One module crate with a `tauri` feature, its UI, registration in Doctor and Deploy, generator support, then a live check on the read-only Doctor server with the user's own key. Core is unchanged. Plain unit tests only for the high-risk parts.

## Tasks

- [ ] 1. Module core (`modules/ai-assistant`)
  - [ ] 1.1 Crate, tools and redaction
    - New crate; dependencies `ossiframe-core`, `serde`, `serde_json`, `tokio`, `reqwest` (rustls, JSON, no default features). Registers zero operations.
    - `tools.rs`: tool list from the registry, `<module>__<operation>` names, reverse mapping, unknown names rejected, own module excluded.
    - `redact.rs`: host, reported IPs and hostname to placeholders.
    - Unit tests: tool list and round trip; unknown name rejected; redaction cases.
    - _Requirements: 2.1, 2.2, 3.2, 6.3_
  - [ ] 1.2 Provider clients
    - Check the current official Anthropic Messages and OpenAI Responses docs first, including tool calling, auth headers and current default model ids; record the doc URLs and date in a code comment.
    - Request building and response parsing for both, into one internal shape (text, tool calls, stop reason, token usage). Short error messages without the key.
    - Unit tests from inline JSON for both providers: tool call parsing, final text, error body.
    - _Requirements: 1.4, 4.4, 4.5_
  - [ ] 1.3 Agent loop
    - Loop with an injected tool runner; limits (8 calls, 16 KiB, 60 s, 3 min); cancel; tool results wrapped as untrusted data; system prompt.
    - Unit tests with a fake provider and fake runner: stops at the tool limit, on cancel and at a final answer; oversized result cut with a note; unknown tool runs nothing.
    - _Requirements: 2.2, 4.1, 4.2, 4.3, 5.1, 5.2_

- [ ] 2. Tauri commands (feature `tauri`)
  - The commands from the design, using the `ossiframe-desktop` vault for keys and the store for provider settings and Consent (no secrets). Tools run through `dispatch::run_operation`. In-memory history per server, cleared on disconnect.
  - Unit tests: no command response type or `Debug` output contains a key; nothing is sent before Consent; key IPC is write-only.
  - _Requirements: 1.1, 1.2, 1.3, 3.1, 3.4, 7.1_

- [ ] 3. UI (`modules/ai-assistant/ui`)
  - Assistant tab, settings, consent dialog, plain-text answers, "Checks used and data sent", Cancel, Clear, no-key state. Typed client wrappers in `@ossiframe/client`.
  - _Requirements: 1.1, 3.1, 3.3, 4.4_

- [ ] 4. Apps and generator
  - Register in Doctor and Deploy (handler, `build.rs`, capability, tab). Extend Doctor's drift tests to allow only the `ai_*` commands from this module and still no mutating command.
  - Add `ai-assistant` to the generator catalog; CI's generated-projects job builds a generated app with it.
  - _Requirements: 2.4, 6.1, 6.2_

- [ ] 5. Docs and quality gate
  - `docs/security.md` (new data flow), developer guide (module catalog), known limitations, install doc (keychain item for the key). Full CI checks pass.
  - _Requirements: 1.2, 3.2_

- [ ] 6. Live verification
  - [ ] 6.1 STOP: ask the user to add their own key in the app (never in chat) and to approve the test on the read-only Doctor server.
    - _Requirements: 8.1_
  - [ ] 6.2 Summarize, two questions, tools and data sent, redaction, Cancel, wrong-key error. Record in `docs/verification/s07-ai-assistant.md`, without the key and with addresses sanitized.
    - _Requirements: 8.1_

## Notes

- The S05 and S06 live checks continue in parallel; they are user-driven and do not depend on S07.
- Do not commit, push or publish without explicit user approval.
