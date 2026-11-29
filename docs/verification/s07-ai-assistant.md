# S07 AI Assistant: verification

Status: **Not verified** live. Listed in `docs/known-limitations.md` until a live check is recorded here.

## What was checked

- Unit tests in `modules/ai-assistant` (56 at revision `ff0b949`). They cover request building and response parsing for the OpenAI and Anthropic adapters, redaction of context and tool results, the tool set, the run limits (tool calls, requests, bytes), cancel, consent and history length.
- App drift tests: Doctor and Deploy register exactly the `ai_*` commands, and the copilot tool set rejects the terminal, file and tunnel modules.
- CI: [CI #8](https://github.com/shojibur/Ossiframe/actions/runs/46150010866) on `7b718ef` (the S07 implementation) passed. Later CI runs on `main` passed with the same tests.

## Not recorded

- A live run with the user's own provider key: Analyze, Explain finding and chat on the read-only Doctor server; Diagnose failure and Ask about this app on the Deploy server.
- The data sent to the provider, redaction on real output, Cancel, a wrong-key error, and that opening a page makes no provider request.
