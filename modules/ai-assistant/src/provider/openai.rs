//! OpenAI Responses API client. Checked against the current docs on 2026-11-28:
//! - https://developers.openai.com/api/docs/guides/function-calling (`function_call`, `function_call_output`, `call_id`;
//!   reasoning items returned with tool calls must be passed back with the outputs)
//! - https://developers.openai.com/api/reference/resources/responses/methods/create (request fields, `usage`, `incomplete_details`, `store`)
//! - https://developers.openai.com/api/docs/guides/reasoning (stateless mode: encrypted reasoning items)
//! - https://developers.openai.com/api/docs/guides/latest-model (latest model: `gpt-6.2-astra`)
//!
//! Requests set `store: false` so nothing is kept on the provider side for
//! later retrieval, and ask for `reasoning.encrypted_content` so reasoning
//! items can be replayed statelessly. Auth is `Authorization: Bearer <key>`.
use super::*;
use serde_json::json;
pub const URL: &str = "https://api.openai.com/v1/responses";
pub const DEFAULT_MODEL: &str = "gpt-6.2-astra";
fn arguments_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
/// Pure request body for `POST /v1/responses`.
pub fn build_request(turn: &Turn) -> Value {
    let mut input: Vec<Value> = Vec::new();
    for m in &turn.messages {
        match m {
            Message::User(text) => input.push(json!({"role": "user", "content": text})),
            Message::Assistant(a) => {
                if let Some(Value::Array(items)) = &a.raw {
                    input.extend(items.iter().cloned());
                } else {
                    for t in a.text.iter().filter(|t| !t.is_empty()) {
                        input.push(json!({"role": "assistant", "content": t}));
                    }
                    for c in &a.tool_calls {
                        input.push(json!({
                            "type": "function_call", "call_id": c.id, "name": c.name,
                            "arguments": arguments_string(&c.arguments)
                        }));
                    }
                }
            }
            Message::ToolResults(results) => {
                for r in results {
                    input.push(json!({"type": "function_call_output", "call_id": r.call_id, "output": r.content}));
                }
            }
        }
    }
    let mut body = json!({
        "model": turn.model,
        "instructions": turn.system,
        "input": input,
        "max_output_tokens": turn.max_output_tokens,
        "store": false,
        "include": ["reasoning.encrypted_content"],
    });
    if !turn.tools.is_empty() {
        body["tools"] = Value::Array(
            turn.tools
                .iter()
                .map(|t| json!({"type": "function", "name": t.name, "description": t.description, "parameters": t.parameters}))
                .collect(),
        );
    }
    body
}
pub(crate) fn error_kind(body: &Value) -> Option<String> {
    let e = body.get("error")?;
    e.get("code")
        .and_then(Value::as_str)
        .or_else(|| e.get("type").and_then(Value::as_str))
        .map(str::to_owned)
}
fn count(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}
/// Reads a 2xx body (or an error body) into a [`Reply`].
pub fn parse_response(body: &Value) -> Result<Reply, ProviderError> {
    if body.get("error").is_some_and(|e| !e.is_null()) {
        return Err(ProviderError::Api(sanitize_kind(
            &error_kind(body).unwrap_or_default(),
        )));
    }
    let output = body
        .get("output")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::BadResponse("no output".into()))?;
    let mut text = Vec::new();
    let mut tool_calls = Vec::new();
    let mut refused = false;
    for item in output {
        match item.get("type").and_then(Value::as_str) {
            Some("message") => {
                for part in item
                    .get("content")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    match part.get("type").and_then(Value::as_str) {
                        Some("output_text") => {
                            if let Some(t) = part.get("text").and_then(Value::as_str) {
                                text.push(t.to_owned());
                            }
                        }
                        Some("refusal") => {
                            refused = true;
                            if let Some(t) = part.get("refusal").and_then(Value::as_str) {
                                text.push(t.to_owned());
                            }
                        }
                        _ => {}
                    }
                }
            }
            Some("function_call") => {
                let field = |k: &str| item.get(k).and_then(Value::as_str).map(str::to_owned);
                let (Some(id), Some(name)) = (field("call_id"), field("name")) else {
                    return Err(ProviderError::BadResponse("function_call".into()));
                };
                let raw_args = field("arguments").unwrap_or_default();
                // Invalid JSON stays a string; the loop rejects non-object arguments.
                let arguments = if raw_args.trim().is_empty() {
                    json!({})
                } else {
                    serde_json::from_str(&raw_args).unwrap_or(Value::String(raw_args))
                };
                tool_calls.push(ToolCall {
                    id,
                    name,
                    arguments,
                });
            }
            _ => {}
        }
    }
    let incomplete = body
        .get("incomplete_details")
        .and_then(|d| d.get("reason"))
        .and_then(Value::as_str);
    let stop = match incomplete {
        Some("max_output_tokens") => Stop::MaxTokens,
        Some("content_filter") => Stop::Refusal,
        Some(other) => Stop::Other(sanitize_kind(other)),
        None if !tool_calls.is_empty() => Stop::ToolUse,
        None if refused => Stop::Refusal,
        None => Stop::End,
    };
    let usage = body.get("usage").map_or_else(Usage::default, |u| Usage {
        input: count(u, "input_tokens"),
        output: count(u, "output_tokens"),
    });
    Ok(Reply {
        text,
        tool_calls,
        stop,
        usage,
        raw: Some(Value::Array(output.clone())),
    })
}
/// Builds the request and posts it to the fixed OpenAI host.
pub async fn send(
    client: &reqwest::Client,
    key: &ApiKey,
    turn: &Turn,
    timeout: Duration,
) -> Result<Reply, ProviderError> {
    send_body(client, key, &build_request(turn), timeout).await
}
pub async fn send_body(
    client: &reqwest::Client,
    key: &ApiKey,
    body: &Value,
    timeout: Duration,
) -> Result<Reply, ProviderError> {
    let bearer = secret_header(&format!("Bearer {}", key.expose()))?;
    let resp = post_json(
        client,
        URL,
        vec![("authorization", bearer)],
        body,
        timeout,
        error_kind,
    )
    .await?;
    parse_response(&resp)
}
/// The provider used by the app.
#[derive(Clone)]
pub struct OpenAi {
    client: reqwest::Client,
    model: String,
}
impl OpenAi {
    pub fn new(client: reqwest::Client, model: Option<String>) -> Self {
        Self {
            client,
            model: model.unwrap_or_else(|| DEFAULT_MODEL.to_owned()),
        }
    }
}
impl fmt::Debug for OpenAi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAi")
            .field("model", &self.model)
            .finish()
    }
}
#[async_trait]
impl Provider for OpenAi {
    fn model(&self) -> &str {
        &self.model
    }
    fn build_request(&self, turn: &Turn) -> Value {
        build_request(turn)
    }
    async fn send(
        &self,
        key: &ApiKey,
        body: &Value,
        timeout: Duration,
    ) -> Result<Reply, ProviderError> {
        send_body(&self.client, key, body, timeout).await
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn turn(raw: Option<Value>) -> Turn {
        Turn {
            model: DEFAULT_MODEL.into(),
            system: "sys".into(),
            messages: vec![
                Message::User("hi".into()),
                Message::Assistant(AssistantMsg {
                    text: vec![],
                    tool_calls: vec![ToolCall {
                        id: "call_1".into(),
                        name: "linux_inventory__services".into(),
                        arguments: json!({"x": 1}),
                    }],
                    raw,
                }),
                Message::ToolResults(vec![ToolResultMsg {
                    call_id: "call_1".into(),
                    content: "out".into(),
                    is_error: false,
                }]),
            ],
            tools: vec![ToolDef {
                name: "linux_inventory__services".into(),
                description: "d".into(),
                parameters: json!({"type": "object"}),
            }],
            max_output_tokens: 2000,
        }
    }
    #[test]
    fn builds_request_with_function_call_output() {
        let b = build_request(&turn(None));
        assert_eq!(b["store"], false);
        assert_eq!(b["instructions"], "sys");
        assert_eq!(b["max_output_tokens"], 2000);
        assert_eq!(b["tools"][0]["type"], "function");
        assert_eq!(b["input"][1]["type"], "function_call");
        assert_eq!(b["input"][1]["arguments"], "{\"x\":1}");
        assert_eq!(
            b["input"][2],
            json!({"type": "function_call_output", "call_id": "call_1", "output": "out"})
        );
    }
    #[test]
    fn replays_reasoning_and_function_call_items() {
        let raw = json!([
            {"type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": "enc"},
            {"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "n", "arguments": "{}"}
        ]);
        let b = build_request(&turn(Some(raw)));
        assert_eq!(b["input"][1]["type"], "reasoning");
        assert_eq!(b["input"][2]["call_id"], "call_1");
        assert_eq!(b["input"][3]["type"], "function_call_output");
    }
    #[test]
    fn parses_tool_call_with_reasoning() {
        let body = json!({
            "id": "resp_1", "status": "completed",
            "output": [
                {"type": "reasoning", "id": "rs_1", "summary": []},
                {"type": "function_call", "id": "fc_1", "call_id": "call_7", "name": "linux_inventory__services", "arguments": "{\"a\":2}"}
            ],
            "usage": {"input_tokens": 20, "output_tokens": 9, "total_tokens": 29}
        });
        let r = parse_response(&body).unwrap();
        assert_eq!(r.tool_calls[0].id, "call_7");
        assert_eq!(r.tool_calls[0].arguments, json!({"a": 2}));
        assert_eq!(r.stop, Stop::ToolUse);
        assert_eq!(
            r.usage,
            Usage {
                input: 20,
                output: 9
            }
        );
        assert_eq!(r.raw.unwrap().as_array().unwrap().len(), 2);
    }
    #[test]
    fn parses_final_text_incomplete_and_error_body() {
        let body = json!({"status": "completed", "error": null, "output": [
            {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "done"}]}
        ], "usage": {"input_tokens": 1, "output_tokens": 2}});
        let r = parse_response(&body).unwrap();
        assert_eq!((r.text, r.stop), (vec!["done".to_owned()], Stop::End));
        let cut = json!({"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}, "output": []});
        assert_eq!(parse_response(&cut).unwrap().stop, Stop::MaxTokens);
        let err = json!({"error": {"message": "bad key sk-secret", "type": "invalid_request_error", "code": "invalid_api_key"}});
        let e = parse_response(&err).unwrap_err();
        assert_eq!(e, ProviderError::Api("invalid_api_key".into()));
        assert!(!e.to_string().contains("sk-secret"));
    }
    #[test]
    fn invalid_argument_json_stays_a_string() {
        let body = json!({"output": [{"type": "function_call", "call_id": "c", "name": "n", "arguments": "{oops"}]});
        let r = parse_response(&body).unwrap();
        assert_eq!(r.tool_calls[0].arguments, json!("{oops"));
    }
}
