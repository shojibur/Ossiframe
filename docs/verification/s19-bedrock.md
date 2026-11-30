# S19 Amazon Bedrock provider: verification

Status: **Implemented; not verified with a real key.** Rust, TypeScript and documentation checks passed on macOS Apple Silicon on 2026-11-30. No request was sent to Amazon Bedrock.

## What was built

- `provider/bedrock.rs`: the Converse request and response mapping (`system`, `messages`, `inferenceConfig.maxTokens`, `toolConfig`, `toolUse`, `toolResult`, `stopReason`, `usage`), authenticated with a Bedrock API key as a bearer token. The shapes were taken from the AWS API reference and the Bedrock API key page on 2026-11-30.
- A stored AWS region, validated so the host stays under `amazonaws.com`. The model id has no dot segments.
- Consent per server, provider and, for Bedrock, region.
- Settings as one table: models and key presence are maps keyed by provider, and `ai_set_provider` takes an optional region.
- UI: the Bedrock choice, the region field, hints for the model id, the region in the consent dialog and in the assistant header.
- **Test connection** (`ai_test_connection`): one fixed question with the saved settings, no server data, no tool, no consent, no conversation; the message never carries the key or an error body.
- Suggested model ids per provider in the model field (only ids that appear in the repository's provider checks; the field stays free text).
- Not built: streaming answers (see below).

## Checks that ran

| Check | Result |
| ----- | ------ |
| Request building with tool use and tool results, reasoning blocks replayed, no `toolConfig` without tools | pass |
| Response parsing: text, tool calls, every stop reason, usage; an unreadable body is an error | pass |
| Region validation: 14 hostile values (dots, slashes, `@`, newline, upper case, too long) refused; stored invalid region ignored | pass |
| Model ids `..` and `.hidden` refused; a region refused for a provider that has none | pass |
| Consent for one region is not valid in another | pass |
| Test connection: refused without a provider or a key (nothing sent), sends exactly one request with no tools and one message, reports a rejected key in words without the key, starts no conversation and takes no server lock | pass (fake provider) |
| `cargo test --workspace --all-features`, clippy `-D warnings`, `cargo fmt --check`, `pnpm typecheck`, `pnpm lint`, `pnpm build` | pass |

## Not verified

Everything against Bedrock itself. Not confirmed: that a Bedrock API key works with the Converse endpoint in practice, the error behavior (the error body field and header names could not be confirmed, so errors use the HTTP status only), the status codes for throttling (the AWS pages disagree: 429 or 400), the default model id `us.anthropic.claude-sonnet-4-6` (an example from the AWS documentation) for any account or region, tool use with the model you choose, and reasoning-block replay.

## Live check to run

With a Bedrock API key, an enabled model that supports tool use and a region where it is available: save the settings, accept consent, run Analyze with AI on a server, ask a follow-up question that makes the model call a read-only tool, and confirm the answer, the evidence list and the token usage. Then change the region and confirm that consent is asked again. Try a wrong key and a model that is not enabled, and note the messages.
