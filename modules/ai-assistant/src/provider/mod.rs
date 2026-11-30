//! Provider-neutral request and reply shapes, the API key type and shared
//! HTTP handling. Hosts are fixed in each provider module.
pub mod anthropic;
pub mod bedrock;
pub mod openai;
use async_trait::async_trait;
use ossiframe_core::SecretString;
use serde_json::Value;
use std::fmt;
use std::time::Duration;
/// Largest response body read from a provider.
pub const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
/// An API key. Zeroized on drop (via `SecretString`); `Debug` prints `<hidden>`;
/// never serialized. Reach the text only with [`ApiKey::expose`], for a header.
#[derive(Clone)]
pub struct ApiKey(SecretString);
impl ApiKey {
    pub fn new(key: String) -> Self {
        Self(SecretString::new(key))
    }
    pub fn expose(&self) -> &str {
        self.0.expose()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<hidden>")
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    /// JSON schema object.
    pub parameters: Value,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResultMsg {
    pub call_id: String,
    pub content: String,
    pub is_error: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct AssistantMsg {
    pub text: Vec<String>,
    pub tool_calls: Vec<ToolCall>,
    /// Provider items to replay verbatim (Anthropic content blocks incl. thinking,
    /// OpenAI output items incl. reasoning). Only valid for the provider that made them.
    pub raw: Option<Value>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    User(String),
    Assistant(AssistantMsg),
    ToolResults(Vec<ToolResultMsg>),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub model: String,
    pub system: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolDef>,
    pub max_output_tokens: u32,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    End,
    ToolUse,
    MaxTokens,
    Refusal,
    Other(String),
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
}
impl Usage {
    pub fn add(&mut self, other: Usage) {
        self.input += other.input;
        self.output += other.output;
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub text: Vec<String>,
    pub tool_calls: Vec<ToolCall>,
    pub stop: Stop,
    pub usage: Usage,
    pub raw: Option<Value>,
}
impl Reply {
    pub fn into_message(self) -> (Message, Stop, Usage) {
        (
            Message::Assistant(AssistantMsg {
                text: self.text,
                tool_calls: self.tool_calls,
                raw: self.raw,
            }),
            self.stop,
            self.usage,
        )
    }
}
/// Short errors. None contains the request body or the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// 401 or 403.
    KeyRejected,
    RateLimited,
    /// 5xx.
    ProviderFailure,
    Timeout,
    Network,
    /// Another error status or an error body; carries the sanitized error type.
    Api(String),
    /// A 2xx body this code cannot read.
    BadResponse(String),
}
impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProviderError::KeyRejected => f.write_str("the API key was rejected"),
            ProviderError::RateLimited => f.write_str("rate limited by the provider"),
            ProviderError::ProviderFailure => f.write_str("provider error, try again later"),
            ProviderError::Timeout => f.write_str("the request timed out"),
            ProviderError::Network => f.write_str("could not reach the provider"),
            ProviderError::Api(kind) => write!(f, "the provider rejected the request ({kind})"),
            ProviderError::BadResponse(why) => write!(f, "unreadable provider response ({why})"),
        }
    }
}
impl std::error::Error for ProviderError {}
/// What the loop needs from a provider. Implemented by the two clients and by test fakes.
#[async_trait]
pub trait Provider: Send + Sync {
    fn model(&self) -> &str;
    /// Pure. The loop measures the body before sending it.
    fn build_request(&self, turn: &Turn) -> Value;
    async fn send(
        &self,
        key: &ApiKey,
        body: &Value,
        timeout: Duration,
    ) -> Result<Reply, ProviderError>;
}
/// Keeps `[a-z0-9_.-]`, at most 64 characters.
pub(crate) fn sanitize_kind(kind: &str) -> String {
    let k: String = kind
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-'))
        .take(64)
        .collect();
    if k.is_empty() { "unknown".into() } else { k }
}
pub(crate) fn status_error(
    status: u16,
    body: Option<&Value>,
    kind_of: fn(&Value) -> Option<String>,
) -> ProviderError {
    match status {
        401 | 403 => ProviderError::KeyRejected,
        429 => ProviderError::RateLimited,
        500..=599 => ProviderError::ProviderFailure,
        _ => ProviderError::Api(sanitize_kind(
            &body
                .and_then(kind_of)
                .unwrap_or_else(|| format!("http-{status}")),
        )),
    }
}
/// Posts JSON to a fixed URL. `headers` must include the auth header. Returns the
/// parsed body of a 2xx response; maps everything else to a short error.
pub(crate) async fn post_json(
    client: &reqwest::Client,
    url: &str,
    headers: Vec<(&'static str, reqwest::header::HeaderValue)>,
    body: &Value,
    timeout: Duration,
    kind_of: fn(&Value) -> Option<String>,
) -> Result<Value, ProviderError> {
    let payload =
        serde_json::to_vec(body).map_err(|_| ProviderError::BadResponse("request".into()))?;
    let mut req = client
        .post(url)
        .timeout(timeout)
        .header(reqwest::header::CONTENT_TYPE, "application/json");
    for (name, value) in headers {
        req = req.header(name, value);
    }
    let mut resp = req.body(payload).send().await.map_err(map_transport)?;
    let status = resp.status().as_u16();
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(map_transport)? {
        if bytes.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(ProviderError::BadResponse("too large".into()));
        }
        bytes.extend_from_slice(&chunk);
    }
    let parsed: Option<Value> = serde_json::from_slice(&bytes).ok();
    if !(200..300).contains(&status) {
        return Err(status_error(status, parsed.as_ref(), kind_of));
    }
    parsed.ok_or_else(|| ProviderError::BadResponse("not JSON".into()))
}
fn map_transport(e: reqwest::Error) -> ProviderError {
    if e.is_timeout() {
        ProviderError::Timeout
    } else {
        ProviderError::Network
    }
}
/// A header value carrying the key, marked sensitive. An unusable key is "rejected".
pub(crate) fn secret_header(value: &str) -> Result<reqwest::header::HeaderValue, ProviderError> {
    let mut v =
        reqwest::header::HeaderValue::from_str(value).map_err(|_| ProviderError::KeyRejected)?;
    v.set_sensitive(true);
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_debug_hides_the_key() {
        let k = ApiKey::new("sk-very-secret".into());
        assert_eq!(format!("{k:?}"), "<hidden>");
        assert!(!format!("{:#?}", Some(&k)).contains("sk-very-secret"));
        assert_eq!(k.expose(), "sk-very-secret");
        #[derive(Debug)]
        #[allow(dead_code)]
        struct Holder {
            key: ApiKey,
            list: Vec<ApiKey>,
        }
        let h = Holder {
            key: k.clone(),
            list: vec![k],
        };
        assert!(!format!("{h:?}").contains("sk-very-secret"));
        assert!(!format!("{h:#?}").contains("sk-very-secret"));
    }
    #[test]
    fn status_mapping_is_short_and_keyless() {
        let none = |_: &Value| None;
        assert_eq!(status_error(401, None, none), ProviderError::KeyRejected);
        assert_eq!(status_error(403, None, none), ProviderError::KeyRejected);
        assert_eq!(status_error(429, None, none), ProviderError::RateLimited);
        assert_eq!(
            status_error(503, None, none),
            ProviderError::ProviderFailure
        );
        assert_eq!(
            status_error(400, None, none).to_string(),
            "the provider rejected the request (http-400)"
        );
        assert_eq!(sanitize_kind("Bad Kind!\n"), "adind");
    }
}
