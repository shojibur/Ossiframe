//! Amazon Bedrock Converse API client, authenticated with a Bedrock API key.
//! Checked against the AWS documentation on 2026-11-30:
//! - https://docs.aws.amazon.com/bedrock/latest/userguide/api-keys-use.html (a Bedrock API key is
//!   sent as `Authorization: Bearer <key>`; the key is limited to Bedrock and Bedrock Runtime)
//! - https://docs.aws.amazon.com/bedrock/latest/APIReference/API_runtime_Converse.html (the request
//!   and response shapes below: `messages`, `system`, `inferenceConfig.maxTokens`, `toolConfig`,
//!   `toolUse`, `toolResult`, `stopReason`, `usage`)
//!
//! Not checked live: no request has been sent to Bedrock with a real key. The error body shape
//! (`message`, header `x-amzn-ErrorType`) is not confirmed, so errors are mapped from the HTTP
//! status only and no part of an error body is shown.
//!
//! The host is `bedrock-runtime.<region>.amazonaws.com`. The region is stored by the app and must
//! pass [`valid_region`], which allows only `[a-z0-9-]`: the host can never leave `amazonaws.com`.
//! Assistant turns are replayed from the raw content blocks, so reasoning blocks stay intact.
use super::*;
use serde_json::json;

/// A cross-region inference profile id from the AWS documentation's examples. Whether this id
/// exists for your account and region is not verified; set the id your console shows.
pub const DEFAULT_MODEL: &str = "us.anthropic.claude-sonnet-4-6";
pub const DEFAULT_REGION: &str = "us-east-1";

/// `us-east-1`, `eu-central-1`, `ap-southeast-2`, `us-gov-west-1`: two letters, one or more
/// lower-case words, and a number, joined by `-`. No dots, slashes or other characters.
pub fn valid_region(r: &str) -> bool {
    let parts: Vec<&str> = r.split('-').collect();
    r.len() <= 25
        && parts.len() >= 3
        && parts.first().is_some_and(|p| p.len() == 2)
        && parts[..parts.len() - 1]
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase()))
        && parts
            .last()
            .is_some_and(|n| !n.is_empty() && n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The Converse URL for a region and a model id. Both must already be validated.
pub fn url(region: &str, model: &str) -> String {
    format!("https://bedrock-runtime.{region}.amazonaws.com/model/{model}/converse")
}

fn assistant_blocks(m: &AssistantMsg) -> Value {
    if let Some(raw) = &m.raw {
        return raw.clone();
    }
    let mut blocks: Vec<Value> = m
        .text
        .iter()
        .filter(|t| !t.is_empty())
        .map(|t| json!({"text": t}))
        .collect();
    for c in &m.tool_calls {
        blocks.push(json!({"toolUse": {"toolUseId": c.id, "name": c.name, "input": c.arguments}}));
    }
    Value::Array(blocks)
}

/// Pure request body for `POST /model/{modelId}/converse`.
pub fn build_request(turn: &Turn) -> Value {
    let messages: Vec<Value> = turn
        .messages
        .iter()
        .map(|m| match m {
            Message::User(text) => json!({"role": "user", "content": [{"text": text}]}),
            Message::Assistant(a) => json!({"role": "assistant", "content": assistant_blocks(a)}),
            Message::ToolResults(results) => {
                let blocks: Vec<Value> = results
                    .iter()
                    .map(|r| {
                        json!({"toolResult": {
                            "toolUseId": r.call_id,
                            "content": [{"text": r.content}],
                            "status": if r.is_error { "error" } else { "success" },
                        }})
                    })
                    .collect();
                json!({"role": "user", "content": blocks})
            }
        })
        .collect();
    let mut body = json!({
        "system": [{"text": turn.system}],
        "messages": messages,
        "inferenceConfig": {"maxTokens": turn.max_output_tokens},
    });
    if !turn.tools.is_empty() {
        body["toolConfig"] = json!({"tools": turn.tools.iter().map(|t| json!({"toolSpec": {
            "name": t.name,
            "description": t.description,
            "inputSchema": {"json": t.parameters},
        }})).collect::<Vec<_>>()});
    }
    body
}

/// An error body is never read: its text can echo the request.
pub(crate) fn error_kind(_: &Value) -> Option<String> {
    None
}

fn count(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// Reads a 2xx body into a [`Reply`].
pub fn parse_response(body: &Value) -> Result<Reply, ProviderError> {
    let content = body
        .get("output")
        .and_then(|o| o.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_array)
        .ok_or_else(|| ProviderError::BadResponse("no content".into()))?;
    let mut text = Vec::new();
    let mut tool_calls = Vec::new();
    for block in content {
        if let Some(t) = block.get("text").and_then(Value::as_str) {
            text.push(t.to_owned());
        } else if let Some(u) = block.get("toolUse") {
            let field = |k: &str| u.get(k).and_then(Value::as_str).map(str::to_owned);
            let (Some(id), Some(name)) = (field("toolUseId"), field("name")) else {
                return Err(ProviderError::BadResponse("toolUse".into()));
            };
            tool_calls.push(ToolCall {
                id,
                name,
                arguments: u.get("input").cloned().unwrap_or(Value::Null),
            });
        }
    }
    let stop = match body.get("stopReason").and_then(Value::as_str) {
        Some("end_turn") | Some("stop_sequence") | None => Stop::End,
        Some("tool_use") => Stop::ToolUse,
        Some("max_tokens") | Some("model_context_window_exceeded") => Stop::MaxTokens,
        Some("guardrail_intervened") | Some("content_filtered") => Stop::Refusal,
        Some(other) => Stop::Other(sanitize_kind(other)),
    };
    let usage = body.get("usage").map_or_else(Usage::default, |u| Usage {
        input: count(u, "inputTokens"),
        output: count(u, "outputTokens"),
    });
    Ok(Reply {
        text,
        tool_calls,
        stop,
        usage,
        raw: Some(Value::Array(content.clone())),
    })
}

pub async fn send_body(
    client: &reqwest::Client,
    region: &str,
    model: &str,
    key: &ApiKey,
    body: &Value,
    timeout: Duration,
) -> Result<Reply, ProviderError> {
    if !valid_region(region) {
        return Err(ProviderError::Api("bad-region".into()));
    }
    // The id is a path segment: no dot segments.
    if model.starts_with('.') || model.contains("..") {
        return Err(ProviderError::Api("bad-model".into()));
    }
    let bearer = format!("Bearer {}", key.expose());
    let headers = vec![("authorization", secret_header(&bearer)?)];
    let resp = post_json(
        client,
        &url(region, model),
        headers,
        body,
        timeout,
        error_kind,
    )
    .await?;
    parse_response(&resp)
}

/// The provider used by the app.
#[derive(Clone)]
pub struct Bedrock {
    client: reqwest::Client,
    model: String,
    region: String,
}

impl Bedrock {
    pub fn new(client: reqwest::Client, model: Option<String>, region: Option<String>) -> Self {
        Self {
            client,
            model: model.unwrap_or_else(|| DEFAULT_MODEL.to_owned()),
            region: region.unwrap_or_else(|| DEFAULT_REGION.to_owned()),
        }
    }
}

impl fmt::Debug for Bedrock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bedrock")
            .field("model", &self.model)
            .field("region", &self.region)
            .finish()
    }
}

#[async_trait]
impl Provider for Bedrock {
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
        send_body(&self.client, &self.region, &self.model, key, body, timeout).await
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
                        id: "tooluse_1".into(),
                        name: "linux_inventory__services".into(),
                        arguments: json!({}),
                    }],
                    raw: None,
                }),
                Message::ToolResults(vec![ToolResultMsg {
                    call_id: "tooluse_1".into(),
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
    fn regions_cannot_leave_amazonaws_com() {
        for ok in [
            "us-east-1",
            "eu-central-1",
            "ap-southeast-2",
            "us-gov-west-1",
            "ca-central-1",
        ] {
            assert!(valid_region(ok), "{ok}");
        }
        for bad in [
            "",
            "us",
            "us-east",
            "US-EAST-1",
            "us-east-1.evil.com",
            "us-east-1/../x",
            "evil.com#-a-1",
            "us-east-1\n",
            "u-east-1",
            "us--1",
            "us-east-123",
            "us-east-1 ",
            "us-east-1@evil.com",
            "us_east_1",
        ] {
            assert!(!valid_region(bad), "{bad:?}");
        }
        assert_eq!(
            url("eu-west-1", "us.anthropic.claude-sonnet-4-6"),
            "https://bedrock-runtime.eu-west-1.amazonaws.com/model/us.anthropic.claude-sonnet-4-6/converse"
        );
    }

    #[test]
    fn builds_a_converse_request_with_tool_use_and_result() {
        let b = build_request(&turn());
        assert_eq!(b["system"][0]["text"], "sys");
        assert_eq!(b["inferenceConfig"]["maxTokens"], 2000);
        assert_eq!(b["messages"][0]["content"][0]["text"], "hi");
        assert_eq!(
            b["toolConfig"]["tools"][0]["toolSpec"]["inputSchema"]["json"],
            json!({"type": "object"})
        );
        assert_eq!(
            b["messages"][1]["content"][1]["toolUse"]["toolUseId"],
            "tooluse_1"
        );
        let r = &b["messages"][2];
        assert_eq!(r["role"], "user");
        assert_eq!(r["content"][0]["toolResult"]["toolUseId"], "tooluse_1");
        assert_eq!(r["content"][0]["toolResult"]["status"], "error");
        assert_eq!(r["content"][0]["toolResult"]["content"][0]["text"], "{}");
        assert!(b.get("model").is_none(), "the model is in the URL");
    }

    #[test]
    fn replays_raw_blocks_and_omits_empty_tools() {
        let mut t = turn();
        t.tools.clear();
        t.messages[1] = Message::Assistant(AssistantMsg {
            text: vec![],
            tool_calls: vec![],
            raw: Some(
                json!([{"reasoningContent": {"reasoningText": {"text": "t", "signature": "s"}}}]),
            ),
        });
        let b = build_request(&t);
        assert!(b.get("toolConfig").is_none());
        assert!(
            b["messages"][1]["content"][0]
                .get("reasoningContent")
                .is_some()
        );
    }

    #[test]
    fn parses_a_tool_call_and_the_stop_reasons() {
        let body = json!({
            "output": {"message": {"role": "assistant", "content": [
                {"text": "Checking."},
                {"toolUse": {"toolUseId": "tooluse_9", "name": "linux_inventory__services", "input": {"a": 1}}}
            ]}},
            "stopReason": "tool_use",
            "usage": {"inputTokens": 12, "outputTokens": 5, "totalTokens": 17}
        });
        let r = parse_response(&body).unwrap();
        assert_eq!(r.text, vec!["Checking."]);
        assert_eq!(r.tool_calls[0].id, "tooluse_9");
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

        let stop = |s: &str| {
            parse_response(&json!({"output": {"message": {"content": []}}, "stopReason": s}))
                .unwrap()
                .stop
        };
        assert_eq!(stop("end_turn"), Stop::End);
        assert_eq!(stop("max_tokens"), Stop::MaxTokens);
        assert_eq!(stop("guardrail_intervened"), Stop::Refusal);
        assert_eq!(stop("content_filtered"), Stop::Refusal);
        assert_eq!(stop("Weird Reason!"), Stop::Other("eirdeason".into()));
        assert!(parse_response(&json!({"message": "nope"})).is_err());
    }

    #[test]
    fn an_error_body_is_never_read_and_the_key_stays_out_of_debug() {
        assert_eq!(error_kind(&json!({"message": "echoes secret key"})), None);
        let b = Bedrock::new(reqwest::Client::new(), None, None);
        let dbg = format!("{b:?}");
        assert!(dbg.contains("us-east-1") && !dbg.to_lowercase().contains("bearer"));
    }
}
