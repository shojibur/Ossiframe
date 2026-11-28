//! Anthropic Messages API client. Checked against the current docs on 2026-11-28:
//! - https://platform.claude.com/docs/en/api/messages (request, response, stop reasons, usage)
//! - https://platform.claude.com/docs/en/agents-and-tools/tool-use/implement-tool-use (`tool_use`, `tool_result`)
//! - https://platform.claude.com/docs/en/get-started (API key sent as `x-api-key`, `anthropic-version: 2026-10-21`)
//! - https://platform.claude.com/docs/en/about-claude/models/overview (model ids; "start with Claude Opus 5.5")
//!
//! Assistant turns are replayed from the raw content blocks (so thinking
//! blocks stay intact). Tool results go in a user message as `tool_result` blocks.
use super::*;
use serde_json::json;
pub const URL: &str = "https://api.anthropic.com/v1/messages";
pub const VERSION: &str = "2026-10-21";
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";
fn assistant_blocks(m: &AssistantMsg) -> Value {
    if let Some(raw) = &m.raw {
        return raw.clone();
    }
    let mut blocks: Vec<Value> = m
        .text
        .iter()
        .filter(|t| !t.is_empty())
        .map(|t| json!({"type": "text", "text": t}))
        .collect();
    for c in &m.tool_calls {
        blocks.push(json!({"type": "tool_use", "id": c.id, "name": c.name, "input": c.arguments}));
    }
    Value::Array(blocks)
}
/// Pure request body for `POST /v1/messages`.
pub fn build_request(turn: &Turn) -> Value {
    let messages: Vec<Value> = turn
        .messages
        .iter()
        .map(|m| match m {
            Message::User(text) => json!({"role": "user", "content": text}),
            Message::Assistant(a) => json!({"role": "assistant", "content": assistant_blocks(a)}),
            Message::ToolResults(results) => {
                let blocks: Vec<Value> = results
                    .iter()
                    .map(|r| {
                        let mut b = json!({"type": "tool_result", "tool_use_id": r.call_id, "content": r.content});
                        if r.is_error {
                            b["is_error"] = json!(true);
                        }
                        b
                    })
                    .collect();
                json!({"role": "user", "content": blocks})
            }
        })
        .collect();
    let mut body = json!({
        "model": turn.model,
        "max_tokens": turn.max_output_tokens,
        "system": turn.system,
        "messages": messages,
    });
    if !turn.tools.is_empty() {
        body["tools"] = Value::Array(
            turn.tools
                .iter()
                .map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.parameters}))
                .collect(),
        );
    }
    body
}
pub(crate) fn error_kind(body: &Value) -> Option<String> {
    body.get("error")?.get("type")?.as_str().map(str::to_owned)
}
fn count(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}
/// Reads a 2xx body (or an error body) into a [`Reply`].
pub fn parse_response(body: &Value) -> Result<Reply, ProviderError> {
    if body.get("type").and_then(Value::as_str) == Some("error")
        || body.get("error").is_some_and(|e| !e.is_null())
    {
        return Err(ProviderError::Api(sanitize_kind(
            &error_kind(body).unwrap_or_default(),
        )));
    }
    let content = body
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::BadResponse("no content".into()))?;
    let mut text = Vec::new();
    let mut tool_calls = Vec::new();
    for block in content {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(t) = block.get("text").and_then(Value::as_str) {
                    text.push(t.to_owned());
                }
            }
            Some("tool_use") => {
                let field = |k: &str| block.get(k).and_then(Value::as_str).map(str::to_owned);
                let (Some(id), Some(name)) = (field("id"), field("name")) else {
                    return Err(ProviderError::BadResponse("tool_use".into()));
                };
                tool_calls.push(ToolCall {
                    id,
                    name,
                    arguments: block.get("input").cloned().unwrap_or(Value::Null),
                });
            }
            _ => {}
        }
    }
    let stop = match body.get("stop_reason").and_then(Value::as_str) {
        Some("end_turn") | Some("stop_sequence") | None => Stop::End,
        Some("tool_use") => Stop::ToolUse,
        Some("max_tokens") => Stop::MaxTokens,
        Some("refusal") => Stop::Refusal,
        Some(other) => Stop::Other(sanitize_kind(other)),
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
        raw: Some(Value::Array(content.clone())),
    })
}
/// Builds the request and posts it to the fixed Anthropic host.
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
    let headers = vec![
        ("x-api-key", secret_header(key.expose())?),
        (
            "anthropic-version",
            reqwest::header::HeaderValue::from_static(VERSION),
        ),
    ];
    let resp = post_json(client, URL, headers, body, timeout, error_kind).await?;
    parse_response(&resp)
}
/// The provider used by the app.
#[derive(Clone)]
pub struct Anthropic {
    client: reqwest::Client,
    model: String,
}
impl Anthropic {
    pub fn new(client: reqwest::Client, model: Option<String>) -> Self {
        Self {
            client,
            model: model.unwrap_or_else(|| DEFAULT_MODEL.to_owned()),
        }
    }
}
impl fmt::Debug for Anthropic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Anthropic")
            .field("model", &self.model)
            .finish()
    }
}
#[async_trait]
impl Provider for Anthropic {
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
    fn turn() -> Turn {
        Turn {
            model: DEFAULT_MODEL.into(),
            system: "sys".into(),
            messages: vec![
                Message::User("hi".into()),
                Message::Assistant(AssistantMsg {
                    text: vec!["looking".into()],
                    tool_calls: vec![ToolCall {
                        id: "toolu_1".into(),
                        name: "linux_inventory__services".into(),
                        arguments: json!({}),
                    }],
                    raw: None,
                }),
                Message::ToolResults(vec![ToolResultMsg {
                    call_id: "toolu_1".into(),
                    content: "{}".into(),
                    is_error: true,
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
    fn builds_request_with_tool_use_and_result() {
        let b = build_request(&turn());
        assert_eq!(b["model"], DEFAULT_MODEL);
        assert_eq!(b["max_tokens"], 2000);
        assert_eq!(b["system"], "sys");
        assert_eq!(b["tools"][0]["input_schema"], json!({"type": "object"}));
        assert_eq!(b["messages"][1]["content"][1]["type"], "tool_use");
        assert_eq!(b["messages"][1]["content"][1]["id"], "toolu_1");
        let r = &b["messages"][2];
        assert_eq!(r["role"], "user");
        assert_eq!(r["content"][0]["type"], "tool_result");
        assert_eq!(r["content"][0]["tool_use_id"], "toolu_1");
        assert_eq!(r["content"][0]["is_error"], true);
    }
    #[test]
    fn replays_raw_blocks_and_omits_empty_tools() {
        let mut t = turn();
        t.tools.clear();
        t.messages[1] = Message::Assistant(AssistantMsg {
            text: vec![],
            tool_calls: vec![],
            raw: Some(json!([{"type": "thinking", "thinking": "t", "signature": "s"}])),
        });
        let b = build_request(&t);
        assert!(b.get("tools").is_none());
        assert_eq!(b["messages"][1]["content"][0]["type"], "thinking");
    }
    #[test]
    fn parses_tool_call() {
        let body = json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "m",
            "content": [
                {"type": "text", "text": "Checking."},
                {"type": "tool_use", "id": "toolu_9", "name": "linux_inventory__services", "input": {"a": 1}}
            ],
            "stop_reason": "tool_use",
            "usage": {"input_tokens": 12, "output_tokens": 5}
        });
        let r = parse_response(&body).unwrap();
        assert_eq!(r.text, vec!["Checking."]);
        assert_eq!(r.tool_calls[0].id, "toolu_9");
        assert_eq!(r.tool_calls[0].arguments, json!({"a": 1}));
        assert_eq!(r.stop, Stop::ToolUse);
        assert_eq!(
            r.usage,
            Usage {
                input: 12,
                output: 5
            }
        );
        assert_eq!(r.raw.unwrap().as_array().unwrap().len(), 2);
    }
    #[test]
    fn parses_final_text_and_error_body() {
        let body = json!({"content": [{"type": "text", "text": "done"}], "stop_reason": "end_turn", "usage": {"input_tokens": 1, "output_tokens": 2}});
        let r = parse_response(&body).unwrap();
        assert_eq!((r.text, r.stop), (vec!["done".to_owned()], Stop::End));
        let err = json!({"type": "error", "error": {"type": "invalid_request_error", "message": "echoes secret sk-x"}});
        let e = parse_response(&err).unwrap_err();
        assert_eq!(e, ProviderError::Api("invalid_request_error".into()));
        assert!(!e.to_string().contains("sk-x"));
        assert!(parse_response(&json!({"nothing": 1})).is_err());
    }
}
