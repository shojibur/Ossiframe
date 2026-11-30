# Requirements Document

## Introduction

S19 adds Amazon Bedrock as a third provider of the AI copilot (S07), next to Anthropic and OpenAI. It uses the Bedrock Converse API with a Bedrock API key, so the copilot can use the models a user has enabled in their AWS account. It also turns the per-provider settings into one table. Everything in S07 still holds: user-triggered only, read-only tools, consent, data minimization.

## Requirements

### Requirement 1: Provider

1. THE copilot SHALL offer Amazon Bedrock as a provider, with a model id (a model or inference profile id the user's account can use), an AWS region and an API key.
2. THE client SHALL use the Converse API (`POST /model/{modelId}/converse`) with the same tool loop, bounds and read-only tools as the other providers.
3. THE key SHALL be a Bedrock API key sent only as `Authorization: Bearer` to `bedrock-runtime.<region>.amazonaws.com`, and SHALL be stored only in the OS keychain, like the other keys.

### Requirement 2: Fixed host

1. THE region SHALL be validated to an AWS region name (lower-case letters, digits and `-`), so the host cannot leave `amazonaws.com`. An invalid stored region SHALL be ignored.
2. THE model id SHALL pass the existing model validation and SHALL NOT start with `.` or contain `..`.
3. THE frontend SHALL NOT set a URL. It sends a provider, a model id and a region name.

### Requirement 3: Consent

1. Consent for Bedrock SHALL be per server and per region. Choosing another region SHALL ask again.
2. THE consent dialog SHALL name the region.

### Requirement 4: Errors and data

1. An error response body SHALL never be read or shown. Errors map from the HTTP status only.
2. Reasoning blocks SHALL be replayed as returned.

### Requirement 5: Settings table

1. Models and key presence SHALL be maps keyed by provider name, so adding a provider adds one `Kind` entry, not new fields.
2. A region SHALL be accepted only for Bedrock.

### Requirement 6: Settings help

1. AI settings SHALL offer a user-clicked **Test connection** that sends one fixed question with the saved provider, model, region and key. It SHALL send no server data, run no tool, need no consent, keep no conversation and show only a short message.
2. THE model field SHALL suggest ids per provider and SHALL still accept any valid id.
3. THE assistant panel SHALL show the Bedrock region next to the provider name.

### Requirement 7: Scope

1. IAM access keys, SigV4, AWS profiles, China regions and streaming answers are out of scope. Streaming needs the Server-Sent Events of the other providers and Bedrock's binary event stream, and is a separate spec.
2. THE default model id SHALL be marked as an example from the AWS documentation, not verified.
3. A live check with a real Bedrock key SHALL be recorded before this is called verified.
