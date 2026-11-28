# Requirements Document

## Introduction

S07 adds an optional AI assistant module. The user supplies their own API key for Anthropic or OpenAI. The assistant summarizes a server and answers questions about it by running only the app's registered read-only operations. These requirements are derived from `design.md`.

## Glossary

- **Assistant_Module**: crate `modules/ai-assistant` (`ossiframe-mod-ai-assistant`) and its UI.
- **Provider**: Anthropic (Messages API) or OpenAI (Responses API).
- **Tool**: a registered read-only operation exposed to the Provider by `(module, operation)`, with no arguments.
- **Consent**: the user's stored choice, per server and Provider, to send tool results to that Provider.

## Requirements

### Requirement 1: Optional, bring your own key

**User Story:** As a user, I want to use my own AI account, so that Ossiframe needs no AI service of its own.

#### Acceptance Criteria

1. WITHOUT a saved key, THE app SHALL work as before, and the Assistant tab SHALL explain that the user's own key is needed.
2. THE API key SHALL be stored only in the OS keychain, and SHALL never appear in SQLite, logs, IPC responses, fixtures, docs or `Debug` output.
3. THE IPC SHALL allow setting, checking and deleting a key, and SHALL NOT allow reading it.
4. THE key SHALL be sent only in the auth header of HTTPS requests to the selected Provider's fixed host.

### Requirement 2: Read-only tools

**User Story:** As a user, I want the AI to look at my server without being able to change it.

#### Acceptance Criteria

1. THE Tools SHALL be exactly the registered operations that take no arguments, excluding the Assistant_Module's own, and SHALL be run through `run_operation` and the `ReadOnly` executor.
2. WHEN the Provider requests a tool name that is not in the list, THE assistant SHALL reject it without running anything.
3. THE assistant SHALL never run a command it or the Provider suggests. Suggested commands SHALL be shown as text only.
4. Doctor SHALL expose no mutating command after adding the module.

### Requirement 3: Data sent and consent

**User Story:** As a user, I want to know and control what server data goes to the AI provider.

#### Acceptance Criteria

1. BEFORE the first request for a server and Provider, THE app SHALL show the Consent dialog and SHALL send nothing until the user accepts.
2. BY default, THE assistant SHALL replace the server's connection address and hostname with placeholders in everything sent. The user MAY turn this off in the Consent dialog.
3. EACH answer SHALL list the tools used and SHALL let the user view the exact redacted data sent.
4. THE user SHALL be able to withdraw Consent.

### Requirement 4: Summarize and ask

**User Story:** As a user, I want a plain summary of a server and answers to my questions about it.

#### Acceptance Criteria

1. "Summarize" SHALL produce a plain-text summary of the server and its main audit findings.
2. "Ask" SHALL answer a free-text question (at most 2,000 characters) using the Tools.
3. EACH question SHALL be limited to 8 tool calls, 16 KiB per tool result, 60 seconds per Provider request and 3 minutes in total, and SHALL be cancellable.
4. Answers SHALL render as plain text, and SHALL show the token usage the Provider reports.
5. Provider errors (wrong key, rate limit, network) SHALL be shown as short messages without the key or the full request.

### Requirement 5: Untrusted content

**User Story:** As a user, I want server output and AI output treated as untrusted.

#### Acceptance Criteria

1. Tool results SHALL be sent as data, with an instruction that they are untrusted.
2. Neither tool results nor Provider output SHALL be able to add Tools, change limits or trigger anything other than listed Tools.

### Requirement 6: Reuse

**User Story:** As a framework user, I want to add the assistant to my own app.

#### Acceptance Criteria

1. THE Assistant_Module SHALL require no change to `ossiframe-core`.
2. THE generator SHALL offer `--modules ai-assistant` and the generated app SHALL build in standalone mode.
3. Read-only operations of a new module SHALL become Tools without changes to the Assistant_Module.

### Requirement 7: History

1. Conversations SHALL be kept in memory only, per server, and SHALL be cleared on disconnect, Clear and app exit.

### Requirement 8: Verification

1. A live check with the user's own key on the read-only Doctor server SHALL cover Summarize, two questions, the tools and data sent, redaction, Cancel and a wrong-key error, recorded without the key.
