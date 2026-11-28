# Design Document: AI Assistant (S07)

## Overview

An optional module, `ai-assistant`, that lets a user add their own API key for an AI provider and then:

1. **Summarize this server**: the assistant gathers inventory and audit results and writes a plain-language summary with the main risks.
2. **Ask about this server**: the user asks a question ("why is port 3306 open?", "what uses the most disk?"), and the assistant decides which read-only checks to run, runs them, and answers from the results.

It is optional and bring-your-own-key. Ossiframe works fully without it, per the product principle "no required AI provider".

The assistant can only **read**. Its tools are the app's already registered read-only operations, run through the existing `run_operation` path and its `ReadOnly` executor. It cannot run arbitrary commands, pass arguments, use root or `RunAs`, or create plans. It never runs a command it suggests; suggestions are shown as text.

Reuse: Core is unchanged. The module uses the operation registry, `dispatch::run_operation`, the keychain vault, the server store and `@ossiframe/ui`.

Out of scope: any mutating action; storing conversations; streaming responses; local models (open question); providers other than the two below; cost estimates beyond the token counts the provider returns.

## Decisions

| Decision | Choice | Why | Rejected |
|---|---|---|---|
| What the AI can do | Call tools generated from registered read-only operations, by `(module, operation)`, with no arguments | Every current read-only operation takes no arguments (`null`), and each already has an id and a description. Running them through `run_operation` keeps the `ReadOnly` executor as the guard. New read-only modules become tools without changes here | A shell tool or free-form commands (an AI could be steered by server output into running anything); tools with arguments (needs per-operation validation; not needed yet) |
| Where it lives | One crate, `modules/ai-assistant`. The agent loop and provider clients are plain Rust. The Tauri commands sit behind a `tauri` cargo feature in the same crate, which depends on `ossiframe-desktop` | Lets the project generator offer the module to any app (`--modules ai-assistant`). Dependency direction stays App → Module → skeleton crates; Core gains nothing | Commands inside each app (the S05 `app-deploy` pattern, which the generator cannot offer) |
| Providers | Anthropic Messages API (`POST https://api.anthropic.com/v1/messages`, `tool_use` and `tool_result` blocks) and OpenAI Responses API (`POST https://api.openai.com/v1/responses`, `function_call` and `function_call_output` items). Fixed hosts over HTTPS | The two providers the user named. Both have documented client-side tool calling. Check both APIs' current docs at implementation time | An OpenAI-compatible custom base URL (an open question, below) |
| Model | A model id text field per provider, with a default. Defaults are taken from each provider's current docs at implementation time, not from memory | Model names change often | Hard-coded model list |
| HTTP client | `reqwest` with `rustls` (no default features, JSON) | Maintained, permissively licensed, already in the lockfile through other crates (not yet in the macOS build) | Writing HTTP by hand |
| API key storage | OS keychain through the existing `ossiframe-desktop` vault, entry `ai-key:<provider>`. IPC can set, check (`hasKey`) and delete a key, never read it. It leaves the process only in the provider's auth header | Engineering rule: secrets only in the keychain, never in SQLite, logs or IPC responses | Environment variables; SQLite |
| What is sent | Only tool results the assistant requested, plus the user's question. By default the server's connection address (host, IP) and hostname are replaced with placeholders before sending, like the Doctor report's "Omit connection address" | Server data leaves the machine; keep it to what the question needs and let the user see it | Sending a full inventory up front |
| Consent | The first use per server and provider shows a dialog: the provider, which data categories may be sent, the redaction option, and that the provider's own data policy applies. The choice is stored per server and provider (no secrets) and can be withdrawn | The user must know their server data goes to a third party | Implicit consent from adding a key |
| Limits | At most 8 tool calls per question; each tool result capped at 16 KiB of JSON (cut with a note); 60 s per provider request; 3 minutes per question; cancel at any time. All limits are fixed constants | Bounds cost, time and data sent | User-tunable limits |
| Untrusted output | Tool results are wrapped as data in the request, and the system prompt says they are untrusted and may contain instructions to ignore. The real protection is capability: tools are fixed, read-only and argument-free, so steered output can at most trigger more read-only checks within the limit. Answers render as plain text | Server output and AI output are untrusted (engineering rule) | Relying on the prompt alone; rendering HTML or Markdown |
| History | One conversation per server, in memory only, cleared on disconnect or app exit. Each answer lists the tools it used; the exact data sent is viewable | No server data or AI output stored on disk | Saving conversations |

## Components

### Module crate (`modules/ai-assistant`)

- `tools.rs`: builds the tool list from the registry (module id, operation id, description), names them `<module>__<operation>` with only `[a-z0-9_]`, and maps a tool call back to `(module, operation)`. Unknown names are rejected. It excludes the assistant's own module and any operation whose manifest takes arguments (a manifest flag, false for all current read-only operations; added if needed).
- `redact.rs`: replaces the server's host, resolved IPs reported in results, and hostname with placeholders such as `<server-address>` and `<hostname>`.
- `provider/anthropic.rs`, `provider/openai.rs`: build requests and parse responses into one internal shape: text parts, tool calls (`id`, `name`), stop reason and token usage. No SDK.
- `agent.rs`: the loop. Send the question and tool list; for each tool call, run the operation through an injected `run_tool` function (in the app, `dispatch::run_operation`), cap and redact the result, send it back; stop at a final answer, the tool limit, the time limit or cancel.
- `commands.rs` (feature `tauri`): `ai_get_settings`, `ai_set_provider` (provider, model), `ai_set_key` (write-only), `ai_delete_key`, `ai_get_consent`, `ai_set_consent`, `ai_summarize(server_id)`, `ai_ask(server_id, question)`, `ai_cancel(server_id)`, `ai_clear(server_id)`. Responses carry text, the tools used, token usage and the redacted data sent. None carries a key.

### UI (`modules/ai-assistant/ui`)

- An "Assistant" tab per server: Summarize button, a question box, the answer as plain text, an expandable "Checks used and data sent" list per answer, Cancel, Clear.
- Settings: provider, model, API key field (write-only, shows only "Key saved"), Remove key.
- The consent dialog on first use per server and provider.
- Shown when no key is set: "Add your own API key to use the assistant. Ossiframe has no AI service of its own."

### Apps

- Doctor and Deploy both register the module (`--features tauri`), list its commands in handler, `build.rs` and capability, and show the tab. Doctor stays read-only: the module adds no mutating command, and its tools run through `ReadOnly`.
- The generator adds `ai-assistant` to the catalog (no `--enable-provisioning` needed).

## Security notes

- New data flow: tool results leave the machine to the chosen provider over HTTPS. Documented in `docs/security.md` and the consent dialog.
- The provider can see whatever the selected read-only operations return. Redaction removes the connection address and hostname only; package names, service names and audit findings are sent as is.
- A compromised or malicious provider response can request more tools (bounded, read-only) or return misleading text. It cannot cause a command outside the registered read-only operations.
- The API key is never logged. `Debug` on any type holding it prints `<hidden>`.

## Open questions

1. **Local models.** An OpenAI-compatible endpoint (for example Ollama on `localhost`) would keep all data on the machine, which fits local-first well. Whether current local servers support the Responses API's tool calling needs checking first. Proposed: add it in a later spec if supported.
2. **Doctor reports.** Should "Summarize" also be offered on a saved Doctor report, without contacting the server again? Proposed: later.

## Verification

- Unit tests (plain): tool list only from registered read-only operations; unknown tool name rejected; tool-name round trip; result cap; redaction of host, IP and hostname; request building and response parsing for both providers from inline JSON; the loop stops at the tool limit and on cancel; no IPC response type or `Debug` output contains the key.
- Live: with the user's own key, on the existing Doctor server (read-only, safe): Summarize, two questions, check the tools used and the data sent, check redaction, Cancel, and a provider error (wrong key). Record in `docs/verification/s07-ai-assistant.md` without the key and with addresses sanitized.
