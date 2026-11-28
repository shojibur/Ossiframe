# Requirements Document

## Introduction

S07 adds an optional AI infrastructure copilot module to Doctor and Deploy. With the user's own Anthropic or OpenAI key, it analyzes servers, explains findings, diagnoses failed operations, troubleshoots applications and answers questions, using existing results and explicitly registered read-only operations only. These requirements are derived from `design.md`.

## Glossary

- **Copilot_Module**: crate `modules/ai-assistant` (`ossiframe-mod-ai-assistant`) and its UI.
- **Provider**: Anthropic (Messages API) or OpenAI (Responses API).
- **Tool**: an explicitly registered read-only operation the Provider may call, by `(module, operation)`.
- **Context**: one of `server`, `auditReport`, `finding`, `operation`, `app`, built from data Ossiframe already holds.
- **Consent**: the user's stored choice, per server and Provider, to send data to that Provider.

## Requirements

### Requirement 1: Optional, bring your own key

1. WITHOUT a saved key, THE apps SHALL work as before, and copilot buttons SHALL open AI setup instead of sending anything.
2. THE API key SHALL be stored only in the OS keychain and SHALL never appear in SQLite, logs, IPC responses, fixtures, docs or `Debug` output.
3. THE IPC SHALL allow setting, checking and deleting a key, and SHALL NOT allow reading it.
4. THE key SHALL be sent only in the auth header of HTTPS requests to the selected Provider's fixed host.

### Requirement 2: User-triggered only

1. EVERY Provider request SHALL follow a user click on a copilot button or a sent message.
2. Opening a page, connecting, finishing a scan, an operation failing or a timer SHALL NOT cause a Provider request.
3. THE copilot SHALL NOT retry a failed Provider request automatically.

### Requirement 3: Entry points

1. Doctor SHALL offer "Analyze with AI" on scan results and the server overview, and "Explain finding" on each finding and not-assessed check.
2. Deploy SHALL offer "Diagnose failure" on Failed and UnknownOutcome operations and on apps whose last operation or verification failed, "Ask about this app" on app detail, and "Analyze with AI" on the server overview.
3. Both apps SHALL offer an Assistant tab for chat.
4. Pages in modules other than the Copilot_Module SHALL show these buttons only when the app provides the copilot, and SHALL NOT depend on the Copilot_Module.

### Requirement 4: Read-only tools

1. THE Tools SHALL be exactly the read-only operations the app explicitly lists, including no-argument ones, run through `run_operation` and the `ReadOnly` executor, with arguments validated by the owning module. No operation SHALL be a Tool by default.
2. WHEN the Provider requests a tool that is not listed, or invalid arguments, THE copilot SHALL run nothing and SHALL report the error to the Provider.
3. `linux-inventory` SHALL provide `service-status`, `service-logs` (at most 200 lines), `nginx-error-log` (at most 200 lines) and `http-check`, all unprivileged and reporting a permission error as `unavailable`.
4. THE copilot SHALL never run a command it recommends and SHALL never create, approve or execute a plan.
5. Doctor SHALL still expose no mutating command.

### Requirement 5: Context and data minimization

1. Contexts SHALL be typed: `auditReport` and `finding` SHALL be the module's result types; `operation` and `app` SHALL be ids loaded from the store by the backend.
2. THE copilot SHALL never send `.env` keys or values, database passwords, API keys, private keys, the SSH key path or the SSH username.
3. BY default, the connection address, server IPs and hostname SHALL be replaced with placeholders; log lines SHALL get best-effort secret masking, and lines with authentication headers SHALL be dropped.
4. BEFORE the first request for a server and Provider, THE app SHALL show the Consent dialog and SHALL send nothing until the user accepts. Consent SHALL be withdrawable.
5. EACH answer SHALL list its evidence sources and SHALL let the user view the exact data sent.
6. Log Tools SHALL be offered to the Provider only when the user has separately allowed logs in the Consent dialog; this choice SHALL be off by default.
7. `operation` and `app` contexts SHALL be refused unless their record belongs to the selected server.

### Requirement 6: Answers

1. Answers SHALL contain Evidence (each item naming its source), Possible causes and Recommendations, or SHALL state that the evidence is not enough and which check would help.
2. Recommendations SHALL prefer existing Ossiframe actions by name, and SHALL mark shell commands as not run by Ossiframe.
3. Diagnosis of UnknownOutcome operations SHALL follow Ossiframe's recovery rules (no killing apt or dpkg, no `dpkg --configure -a` without inspection, use Reconcile and Mark resolved).
4. Answers SHALL render as plain text and SHALL show the Provider's reported token usage.

### Requirement 7: Limits

1. Per question: at most 8 tool calls, 9 Provider requests, 16 KiB per tool result, 32 KiB initial context, 128 KiB sent in total, 2,000 output tokens per request, 60 s per request and 3 minutes in total. Conversations SHALL keep the last 10 messages.
2. THE user SHALL be able to cancel at any time.
3. Provider errors SHALL be shown as short messages without the key or request body.

### Requirement 8: Untrusted content

1. Context and tool results SHALL be sent as data marked untrusted.
2. Neither SHALL be able to add Tools, change limits or trigger anything outside the listed Tools.

### Requirement 9: Reuse

1. THE Copilot_Module SHALL require no change to `ossiframe-core` and SHALL use no RAG, vector database, embeddings or agent framework.
2. THE generator SHALL offer `--modules ai-assistant`, and the generated app SHALL build in standalone mode.

### Requirement 10: History

1. Conversations SHALL be kept in memory only, keyed by server id, pinned host key fingerprint and Provider, and cleared on disconnect, Clear and app exit. A changed host key or Provider SHALL start a new conversation.

### Requirement 11: Verification

1. A live check with the user's own key SHALL cover, on the read-only Doctor server, Analyze, Explain finding and chat; and on the Deploy server, Diagnose failure and Ask about this app. It SHALL check evidence sources, data sent, redaction, Cancel, a wrong-key error, and that opening pages made no Provider request. Results SHALL be recorded without the key.
