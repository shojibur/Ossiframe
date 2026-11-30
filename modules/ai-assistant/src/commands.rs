//! Tauri commands for the assistant (feature `tauri`). Apps register them
//! explicitly and list [`COMMAND_NAMES`] in their `build.rs` and capability.
//!
//! The frontend never sends a prompt template, a tool name, a shell command or
//! a provider URL. It sends typed intents: a provider, a consent, a context
//! kind with record ids, and a bounded question. The API key is write-only: it
//! goes into the OS keychain and no response type has a field for it. The key is
//! loaded per request and dropped afterwards. Nothing runs in the background.
use crate::agent::{self, Answer, Conversation, ToolRunner};
use crate::context::{
    AppContext, AuditCheck, AuditStep, Context, MAX_CONTEXT_BYTES, MAX_LOG_LINE_CHARS,
    MAX_LOG_LINES, OperationSummary, ReleaseContext, valid_log_source,
};
#[cfg(feature = "records")]
use crate::context::{OperationContext, PlanSummary, StepContext, VerificationCheck};
use crate::provider::anthropic::{self, Anthropic};
use crate::provider::bedrock::{self, Bedrock};
use crate::provider::openai::{self, OpenAi};
use crate::provider::{ApiKey, Provider};
use crate::redact::Redactor;
use crate::tools::{ToolSet, ToolSpec};
use async_trait::async_trait;
use ossiframe_core::{CancelToken, Registry, SecretString};
use ossiframe_desktop::ipc::{AiReason, IpcError, cap};
use ossiframe_desktop::store::{AppRecord, ReleaseRecord, Store, StoreError};
#[cfg(feature = "records")]
use ossiframe_desktop::store::{OperationRecord, StepRecord, state_name};
use ossiframe_desktop::tauri_support::commands::server_id as check_server_id;
use ossiframe_desktop::{ConnState, KeychainVault, SecretVault, ServerService};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fmt;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{Manager, Runtime, State};

/// Bare names of the commands, for `AppManifest::commands` and capability
/// `allow-` entries.
pub const COMMAND_NAMES: [&str; 11] = [
    "ai_get_settings",
    "ai_set_provider",
    "ai_set_key",
    "ai_delete_key",
    "ai_get_consent",
    "ai_set_consent",
    "ai_start",
    "ai_ask",
    "ai_cancel",
    "ai_clear",
    "ai_test_connection",
];

const TEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
const MAX_QUESTION_CHARS: usize = 2000;

fn provider_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Anthropic => "Anthropic",
        Kind::OpenAi => "OpenAI",
        Kind::Bedrock => "Amazon Bedrock",
    }
}
const MAX_KEY_CHARS: usize = 512;
const MAX_AUDIT_STEPS: usize = 16;
const MAX_AUDIT_CHECKS: usize = 500;
const MAX_RELEASES: usize = 5;

// ---- Types -----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Anthropic,
    OpenAi,
    Bedrock,
}

impl Kind {
    /// Every provider, in the order the settings list them.
    pub const ALL: [Kind; 3] = [Kind::Anthropic, Kind::OpenAi, Kind::Bedrock];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Anthropic => "anthropic",
            Kind::OpenAi => "openai",
            Kind::Bedrock => "bedrock",
        }
    }
    fn default_model(self) -> &'static str {
        match self {
            Kind::Anthropic => anthropic::DEFAULT_MODEL,
            Kind::OpenAi => openai::DEFAULT_MODEL,
            Kind::Bedrock => bedrock::DEFAULT_MODEL,
        }
    }
    /// Ids offered in the model field. Only ids that appear in this repository's
    /// provider documentation checks; the user can type any other.
    fn suggested_models(self) -> Vec<&'static str> {
        match self {
            Kind::Anthropic => vec!["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"],
            Kind::OpenAi => vec![openai::DEFAULT_MODEL],
            Kind::Bedrock => vec![bedrock::DEFAULT_MODEL],
        }
    }

    fn key_entry(self) -> String {
        format!("ai-key:{}", self.as_str())
    }
    fn model_meta(self) -> String {
        format!("ai.model.{}", self.as_str())
    }
    fn parse(s: &str) -> Option<Kind> {
        match s {
            "anthropic" => Some(Kind::Anthropic),
            "openai" => Some(Kind::OpenAi),
            "bedrock" => Some(Kind::Bedrock),
            _ => None,
        }
    }
}

/// Per provider, keyed by the provider's name (`anthropic`, `openai`, `bedrock`). A new provider
/// is one entry in [`Kind`], not a new field here.
pub type ModelsDto = std::collections::BTreeMap<&'static str, String>;
pub type HasKeyDto = std::collections::BTreeMap<&'static str, bool>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub provider: Option<Kind>,
    pub models: ModelsDto,
    pub has_key: HasKeyDto,
    /// The AWS region Bedrock requests go to.
    pub bedrock_region: String,
    /// Model ids to suggest per provider. The field stays free text.
    pub suggested_models: std::collections::BTreeMap<&'static str, Vec<&'static str>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentDto {
    pub accepted: bool,
    pub redact: bool,
    pub allow_logs: bool,
    pub provider: Option<Kind>,
}

/// Result of `ai_test_connection`. Never carries the key or a provider error body.
#[derive(Debug, Clone, Serialize)]
pub struct TestDto {
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SectionsDto {
    pub evidence: String,
    pub causes: String,
    pub recommendations: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolUseDto {
    pub name: String,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsageDto {
    pub input: u64,
    pub output: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerDto {
    pub text: String,
    pub sections: Option<SectionsDto>,
    pub tools_used: Vec<ToolUseDto>,
    pub data_sent: Vec<String>,
    pub usage: UsageDto,
    pub stopped: Option<String>,
}

impl From<Answer> for AnswerDto {
    fn from(a: Answer) -> Self {
        Self {
            text: a.text,
            sections: a.sections.map(|s| SectionsDto {
                evidence: s.evidence,
                causes: s.causes,
                recommendations: s.recommendations,
            }),
            tools_used: a
                .tools_used
                .into_iter()
                .map(|t| ToolUseDto {
                    name: t.name,
                    ok: t.ok,
                })
                .collect(),
            data_sent: a.data_sent,
            usage: UsageDto {
                input: a.usage.input,
                output: a.usage.output,
            },
            stopped: a.stopped,
        }
    }
}

/// What the user attaches to a conversation. Records are named by id and
/// loaded from the local store; the frontend cannot send record contents.
#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ContextInput {
    Server,
    AuditReport {
        steps: Vec<AuditStep>,
    },
    Finding {
        check: Box<AuditCheck>,
    },
    Operation {
        operation_id: String,
    },
    App {
        app_id: String,
    },
    /// Log lines from the Logs tab. Needs `allow_logs` in the consent.
    Logs {
        source: String,
        lines: Vec<String>,
    },
}

/// Stored consent. Bound to the pinned host key at the time of consent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConsentRecord {
    accepted: bool,
    redact: bool,
    allow_logs: bool,
    host_key_sha256: String,
}

/// What the commands know about a server before a request.
#[derive(Debug, Clone)]
struct ServerFacts {
    host: String,
    pin_sha: Option<String>,
    connected: bool,
}

type ConvKey = (String, String, Kind);

/// Managed state. Holds no key: keys stay in the vault.
pub struct Copilot {
    tools: ToolSet,
    client: reqwest::Client,
    vault: Arc<dyn SecretVault>,
    conversations: Mutex<HashMap<ConvKey, Conversation>>,
    cancels: Mutex<HashMap<String, CancelToken>>,
}

impl fmt::Debug for Copilot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Copilot")
            .field("tools", &self.tools.len())
            .field("conversations", &lock(&self.conversations).len())
            .finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- Errors and validation -------------------------------------------------

fn ai(reason: AiReason, message: &str) -> IpcError {
    IpcError::Ai {
        reason,
        message: message.to_owned(),
    }
}

fn storage(e: &StoreError) -> IpcError {
    IpcError::Storage {
        message: cap(&e.to_string()),
    }
}

fn keychain(e: &ossiframe_desktop::vault::VaultError) -> IpcError {
    IpcError::Keychain {
        message: cap(&e.to_string()),
    }
}

fn validation(field: &str, message: &str) -> IpcError {
    IpcError::Validation {
        field: field.to_owned(),
        message: message.to_owned(),
    }
}

/// `^[A-Za-z0-9._:-]{1,100}$`
fn valid_model(m: &str) -> bool {
    (1..=100).contains(&m.len())
        && m.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'))
}

/// 1..=512 printable ASCII characters, no whitespace.
fn valid_key(k: &str) -> bool {
    (1..=MAX_KEY_CHARS).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_graphic())
}

fn valid_question(q: &str) -> Result<&str, IpcError> {
    let n = q.chars().count();
    if q.trim().is_empty() || n > MAX_QUESTION_CHARS {
        return Err(validation("question", "must be 1 to 2000 characters"));
    }
    Ok(q)
}

fn check_context(input: &ContextInput) -> Result<(), IpcError> {
    match input {
        ContextInput::AuditReport { steps } => {
            let checks: usize = steps.iter().map(|s| s.checks.len()).sum();
            if steps.is_empty() || steps.len() > MAX_AUDIT_STEPS || checks > MAX_AUDIT_CHECKS {
                return Err(validation("context", "audit report is empty or too large"));
            }
        }
        ContextInput::Operation { operation_id } => {
            check_server_id(operation_id).map_err(|_| validation("operationId", "invalid id"))?;
        }
        ContextInput::App { app_id } => {
            check_server_id(app_id).map_err(|_| validation("appId", "invalid id"))?;
        }
        ContextInput::Logs { source, lines } => {
            let total: usize = lines.iter().map(String::len).sum();
            if !valid_log_source(source) {
                return Err(validation("source", "invalid log source"));
            }
            if lines.is_empty()
                || lines.len() > MAX_LOG_LINES
                || lines.iter().any(|l| l.chars().count() > MAX_LOG_LINE_CHARS)
                || total > MAX_CONTEXT_BYTES
            {
                return Err(validation("lines", "log lines are empty or too large"));
            }
        }
        ContextInput::Server | ContextInput::Finding { .. } => {}
    }
    Ok(())
}

// ---- Settings and consent (store + vault only) -------------------------------

fn current_provider(store: &Store) -> Result<Option<Kind>, IpcError> {
    Ok(store
        .get_meta("ai.provider")
        .map_err(|e| storage(&e))?
        .as_deref()
        .and_then(Kind::parse))
}

fn model_for(store: &Store, kind: Kind) -> Result<String, IpcError> {
    Ok(store
        .get_meta(&kind.model_meta())
        .map_err(|e| storage(&e))?
        .filter(|m| valid_model(m))
        .unwrap_or_else(|| kind.default_model().to_owned()))
}

fn has_key(vault: &dyn SecretVault, kind: Kind) -> Result<bool, IpcError> {
    Ok(vault
        .load(&kind.key_entry())
        .map_err(|e| keychain(&e))?
        .is_some_and(|k| !k.is_empty()))
}

fn settings(store: &Store, vault: &dyn SecretVault) -> Result<SettingsDto, IpcError> {
    Ok(SettingsDto {
        provider: current_provider(store)?,
        models: Kind::ALL
            .into_iter()
            .map(|k| Ok((k.as_str(), model_for(store, k)?)))
            .collect::<Result<_, IpcError>>()?,
        has_key: Kind::ALL
            .into_iter()
            .map(|k| Ok((k.as_str(), has_key(vault, k)?)))
            .collect::<Result<_, IpcError>>()?,
        bedrock_region: bedrock_region(store)?,
        suggested_models: Kind::ALL
            .into_iter()
            .map(|k| (k.as_str(), k.suggested_models()))
            .collect(),
    })
}

fn bedrock_region(store: &Store) -> Result<String, IpcError> {
    Ok(store
        .get_meta(BEDROCK_REGION_META)
        .map_err(|e| storage(&e))?
        .filter(|r| bedrock::valid_region(r))
        .unwrap_or_else(|| bedrock::DEFAULT_REGION.to_owned()))
}

const BEDROCK_REGION_META: &str = "ai.region.bedrock";

/// What a provider client is built from: the model id and, for Bedrock, the region.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderConfig {
    pub model: String,
    pub region: Option<String>,
}

fn provider_config(store: &Store, kind: Kind) -> Result<ProviderConfig, IpcError> {
    Ok(ProviderConfig {
        model: model_for(store, kind)?,
        region: if kind == Kind::Bedrock {
            Some(bedrock_region(store)?)
        } else {
            None
        },
    })
}

/// Saves the model for a provider and makes it the current one. `region` is only for Bedrock:
/// it is validated and saved there, and refused for the other providers.
fn set_provider(
    store: &Store,
    kind: Kind,
    model: &str,
    region: Option<&str>,
) -> Result<(), IpcError> {
    if !valid_model(model) {
        return Err(validation(
            "model",
            "use letters, digits and . _ : - (1 to 100)",
        ));
    }
    if model.starts_with('.') || model.contains("..") {
        return Err(validation(
            "model",
            "must not start with '.' or contain '..'",
        ));
    }
    match (kind, region) {
        (Kind::Bedrock, Some(r)) if !bedrock::valid_region(r) => {
            return Err(validation(
                "region",
                "use an AWS region name such as us-east-1",
            ));
        }
        (Kind::Bedrock, Some(r)) => store
            .set_meta(BEDROCK_REGION_META, r)
            .map_err(|e| storage(&e))?,
        (_, Some(_)) => return Err(validation("region", "only Bedrock has a region")),
        (_, None) => {}
    }
    store
        .set_meta(&kind.model_meta(), model)
        .and_then(|()| store.set_meta("ai.provider", kind.as_str()))
        .map_err(|e| storage(&e))
}

fn set_key(vault: &dyn SecretVault, kind: Kind, key: &SecretString) -> Result<(), IpcError> {
    if !valid_key(key.expose()) {
        return Err(validation(
            "key",
            "1 to 512 printable characters without spaces",
        ));
    }
    vault.save(&kind.key_entry(), key).map_err(|e| keychain(&e))
}

/// Consent is per server and provider. For Bedrock it is also per region, because the region is
/// where the data goes: choosing another region asks again.
fn consent_meta(store: &Store, server_id: &str, kind: Kind) -> Result<String, IpcError> {
    Ok(match kind {
        Kind::Bedrock => format!("ai.consent.{server_id}.bedrock.{}", bedrock_region(store)?),
        _ => format!("ai.consent.{server_id}.{}", kind.as_str()),
    })
}

/// The stored consent, valid only while the pinned host key is the one the
/// user consented for.
fn valid_consent(
    store: &Store,
    server_id: &str,
    kind: Kind,
    pin_sha: Option<&str>,
) -> Result<Option<ConsentRecord>, IpcError> {
    let raw = store
        .get_meta(&consent_meta(store, server_id, kind)?)
        .map_err(|e| storage(&e))?;
    let rec: Option<ConsentRecord> = raw.and_then(|r| serde_json::from_str(&r).ok());
    Ok(rec.filter(|r| r.accepted && Some(r.host_key_sha256.as_str()) == pin_sha))
}

fn store_consent(
    store: &Store,
    server_id: &str,
    kind: Kind,
    rec: &ConsentRecord,
) -> Result<(), IpcError> {
    let json = serde_json::to_string(rec).map_err(|_| IpcError::Internal)?;
    store
        .set_meta(&consent_meta(store, server_id, kind)?, &json)
        .map_err(|e| storage(&e))
}

// ---- Context from records ----------------------------------------------------

#[cfg(feature = "records")]
fn text_list(v: Option<&Value>, field: &str) -> Vec<String> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let x = if field.is_empty() {
                x.as_str()
            } else {
                x.get(field).and_then(Value::as_str)
            }?;
            Some(x.to_owned())
        })
        .collect()
}

/// Only non-secret fields: no host, user, key path, plan commands or stdin.
#[cfg(feature = "records")]
fn operation_context(rec: &OperationRecord, steps: &[StepRecord]) -> OperationContext {
    let plan: Option<Value> = serde_json::from_str(&rec.plan_json).ok();
    let verification: Option<Value> = rec
        .verification_json
        .as_deref()
        .and_then(|v| serde_json::from_str(v).ok());
    let checks = verification
        .as_ref()
        .and_then(|v| v.get("checks"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|c| VerificationCheck {
                    name: c
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    status: c
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    detail: c.get("detail").and_then(Value::as_str).map(str::to_owned),
                })
                .collect()
        })
        .unwrap_or_default();
    OperationContext {
        kind: rec.kind.clone(),
        status: state_name(rec.state).to_owned(),
        error: rec.error.clone(),
        created_at: rec.created_at.clone(),
        finished_at: rec.finished_at.clone(),
        plan: plan.as_ref().map(|p| PlanSummary {
            component_ids: text_list(p.get("components"), ""),
            step_titles: text_list(p.get("steps"), "title"),
        }),
        steps: steps
            .iter()
            .map(|s| StepContext {
                title: s.title.clone(),
                status: s.status.clone(),
                exit_code: s.exit_code,
                output: s.output.clone(),
            })
            .collect(),
        verification: checks,
    }
}

fn release_context(r: &ReleaseRecord) -> ReleaseContext {
    ReleaseContext {
        id: r.id.clone(),
        status: Some(r.status.clone()),
        commit: r.commit_sha.clone(),
        branch: Some(r.branch.clone()),
        created_at: Some(r.created_at.clone()),
    }
}

/// Only non-secret fields: no repository URL, linux user, paths, database
/// name or user, and no environment.
fn app_context(
    app: &AppRecord,
    releases: &[ReleaseRecord],
    last_operation: Option<OperationSummary>,
) -> AppContext {
    AppContext {
        app_type: app.app_type.clone(),
        slug: app.slug.clone(),
        domain: app.domain.clone(),
        state: app.state.clone(),
        entry_file: Some(app.entry_file.clone()).filter(|e| !e.is_empty()),
        has_database: app.db_enabled,
        current_release: releases
            .iter()
            .find(|r| Some(&r.id) == app.current_release_id.as_ref())
            .map(release_context),
        recent_releases: releases
            .iter()
            .take(MAX_RELEASES)
            .map(release_context)
            .collect(),
        last_operation,
    }
}

#[cfg(feature = "records")]
fn operation_summary(o: &OperationRecord) -> OperationSummary {
    OperationSummary {
        kind: o.kind.clone(),
        status: state_name(o.state).to_owned(),
        error: o.error.clone(),
        created_at: o.created_at.clone(),
        finished_at: o.finished_at.clone(),
    }
}

/// The app's last operation, when this build has operation records.
#[cfg(feature = "records")]
fn last_operation(
    store: &Store,
    server_id: &str,
    releases: &[ReleaseRecord],
) -> Option<OperationSummary> {
    releases
        .iter()
        .find_map(|r| r.operation_id.as_deref())
        .and_then(|id| store.get_operation(id).ok())
        .filter(|o| o.server_id.as_deref() == Some(server_id))
        .map(|o| operation_summary(&o))
}

#[cfg(not(feature = "records"))]
fn last_operation(_: &Store, _: &str, _: &[ReleaseRecord]) -> Option<OperationSummary> {
    None
}

fn mismatch() -> IpcError {
    ai(
        AiReason::ContextMismatch,
        "that record belongs to a different server",
    )
}

fn not_found_or_storage(e: &StoreError) -> IpcError {
    match e {
        StoreError::NotFound => IpcError::NotFound,
        other => storage(other),
    }
}

/// Loads the context. Operation and app records must belong to `server_id`.
fn load_context(store: &Store, server_id: &str, input: ContextInput) -> Result<Context, IpcError> {
    Ok(match input {
        ContextInput::Server => Context::Server,
        ContextInput::AuditReport { steps } => Context::AuditReport { steps },
        ContextInput::Finding { check } => Context::Finding { check: *check },
        #[cfg(not(feature = "records"))]
        ContextInput::Operation { .. } => {
            let _ = server_id;
            return Err(IpcError::NotFound);
        }
        #[cfg(feature = "records")]
        ContextInput::Operation { operation_id } => {
            let rec = store
                .get_operation(&operation_id)
                .map_err(|e| not_found_or_storage(&e))?;
            if rec.server_id.as_deref() != Some(server_id) {
                return Err(mismatch());
            }
            let steps = store.get_steps(&rec.id).map_err(|e| storage(&e))?;
            Context::Operation(operation_context(&rec, &steps))
        }
        ContextInput::Logs { source, lines } => Context::Logs { source, lines },
        ContextInput::App { app_id } => {
            let app = store
                .get_app(&app_id)
                .map_err(|e| not_found_or_storage(&e))?;
            if app.server_id != server_id {
                return Err(mismatch());
            }
            let releases = store.list_releases(&app.id).map_err(|e| storage(&e))?;
            let last = last_operation(store, server_id, &releases);
            Context::App(app_context(&app, &releases, last))
        }
    })
}

// ---- The request path ----------------------------------------------------------

enum Mode {
    Start(ContextInput),
    Ask(String),
}

/// Removes the server's busy marker when a request ends.
struct Busy<'a> {
    map: &'a Mutex<HashMap<String, CancelToken>>,
    id: String,
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        lock(self.map).remove(&self.id);
    }
}

fn redactor_for(host: &str, enabled: bool) -> Redactor {
    Redactor {
        host: Some(host.to_owned()),
        hostname: None,
        ips: host
            .parse::<IpAddr>()
            .map(|ip| vec![ip.to_string()])
            .unwrap_or_default(),
        enabled,
    }
}

impl Copilot {
    pub fn new(tools: ToolSet, client: reqwest::Client, vault: Arc<dyn SecretVault>) -> Self {
        Self {
            tools,
            client,
            vault,
            conversations: Mutex::default(),
            cancels: Mutex::default(),
        }
    }

    fn provider(&self, kind: Kind, cfg: ProviderConfig) -> Box<dyn Provider> {
        let (client, model) = (self.client.clone(), Some(cfg.model));
        match kind {
            Kind::Anthropic => Box::new(Anthropic::new(client, model)),
            Kind::OpenAi => Box::new(OpenAi::new(client, model)),
            Kind::Bedrock => Box::new(Bedrock::new(client, model, cfg.region)),
        }
    }

    fn clear_server(&self, server_id: &str) {
        lock(&self.conversations).retain(|k, _| k.0 != server_id);
    }

    fn clear_server_provider(&self, server_id: &str, kind: Kind) {
        lock(&self.conversations).retain(|k, _| !(k.0 == server_id && k.2 == kind));
    }

    /// Stores a consent. When it differs from the stored one in `accepted`,
    /// `redact` or `allow_logs`, the server's active request is cancelled and
    /// every conversation for this server and provider is dropped.
    fn apply_consent(
        &self,
        store: &Store,
        server_id: &str,
        kind: Kind,
        rec: &ConsentRecord,
    ) -> Result<(), IpcError> {
        let prev: Option<ConsentRecord> = store
            .get_meta(&consent_meta(store, server_id, kind)?)
            .map_err(|e| storage(&e))?
            .and_then(|r| serde_json::from_str(&r).ok());
        store_consent(store, server_id, kind, rec)?;
        let changed = prev.is_none_or(|p| {
            p.accepted != rec.accepted || p.redact != rec.redact || p.allow_logs != rec.allow_logs
        });
        if changed {
            if let Some(token) = lock(&self.cancels).get(server_id) {
                token.cancel();
            }
            self.clear_server_provider(server_id, kind);
        }
        Ok(())
    }

    /// A user-clicked check of the saved provider, model, region and key. It sends one fixed
    /// question and no server data, so it needs no server and no consent. It runs no tool and
    /// keeps no conversation.
    async fn test_connection(
        &self,
        store: &Store,
        make_provider: &(dyn Fn(Kind, ProviderConfig) -> Box<dyn Provider> + Sync),
    ) -> Result<TestDto, IpcError> {
        let kind = current_provider(store)?
            .ok_or_else(|| ai(AiReason::NoProvider, "choose a provider first"))?;
        let key = self
            .vault
            .load(&kind.key_entry())
            .map_err(|e| keychain(&e))?
            .filter(|k| !k.is_empty())
            .map(|k| ApiKey::new(k.expose().to_owned()))
            .ok_or_else(|| ai(AiReason::NoKey, "no API key is saved for this provider"))?;
        let provider = make_provider(kind, provider_config(store, kind)?);
        let turn = crate::provider::Turn {
            model: provider.model().to_owned(),
            system: "Answer with the single word OK.".to_owned(),
            messages: vec![crate::provider::Message::User("Are you there?".to_owned())],
            tools: Vec::new(),
            max_output_tokens: 16,
        };
        let body = provider.build_request(&turn);
        Ok(match provider.send(&key, &body, TEST_TIMEOUT).await {
            Ok(_) => TestDto {
                ok: true,
                message: format!("{} answered with this key and model.", provider_label(kind)),
            },
            Err(e) => TestDto {
                ok: false,
                message: e.to_string(),
            },
        })
    }

    /// One turn. Checks, in order: input, provider, key, consent, connection.
    /// Nothing reaches `make_provider` before all of them pass.
    #[allow(clippy::too_many_arguments)]
    async fn run_turn(
        &self,
        store: &Store,
        server_id: &str,
        facts: &ServerFacts,
        mode: Mode,
        make_provider: &(dyn Fn(Kind, ProviderConfig) -> Box<dyn Provider> + Sync),
        runner: &dyn ToolRunner,
        recheck: &(dyn Fn() -> Option<ServerFacts> + Sync),
    ) -> Result<AnswerDto, IpcError> {
        match &mode {
            Mode::Ask(q) => {
                valid_question(q)?;
            }
            Mode::Start(c) => check_context(c)?,
        }
        let kind = current_provider(store)?
            .ok_or_else(|| ai(AiReason::NoProvider, "choose a provider first"))?;
        let key = self
            .vault
            .load(&kind.key_entry())
            .map_err(|e| keychain(&e))?
            .filter(|k| !k.is_empty())
            .map(|k| ApiKey::new(k.expose().to_owned()))
            .ok_or_else(|| ai(AiReason::NoKey, "no API key is saved for this provider"))?;
        let consent =
            valid_consent(store, server_id, kind, facts.pin_sha.as_deref())?.ok_or_else(|| {
                ai(
                    AiReason::NoConsent,
                    "consent is needed for this server and provider",
                )
            })?;
        if matches!(&mode, Mode::Start(ContextInput::Logs { .. })) && !consent.allow_logs {
            return Err(ai(
                AiReason::NoConsent,
                "Logs are not allowed in AI consent for this server",
            ));
        }
        if !facts.connected {
            return Err(ai(AiReason::NotConnected, "connect to the server first"));
        }
        let pin = facts.pin_sha.clone().unwrap_or_default();
        let conv_key: ConvKey = (server_id.to_owned(), pin, kind);

        let (mut conv, question, bundle) = {
            let redactor = redactor_for(&facts.host, consent.redact);
            match mode {
                Mode::Start(input) => {
                    let ctx = load_context(store, server_id, input)?;
                    let conv = Conversation::new(Some(&ctx));
                    (
                        conv,
                        ctx.first_question().to_owned(),
                        Some(ctx.bundle(&redactor, consent.allow_logs)),
                    )
                }
                Mode::Ask(q) => {
                    let existing = lock(&self.conversations).remove(&conv_key);
                    (existing.unwrap_or_else(|| Conversation::new(None)), q, None)
                }
            }
        };

        let cancel = CancelToken::new();
        let busy = {
            let mut map = lock(&self.cancels);
            if map.contains_key(server_id) {
                drop(map);
                if !conv.is_empty() {
                    lock(&self.conversations).insert(conv_key, conv);
                }
                return Err(ai(AiReason::Limit, "a request is already running"));
            }
            map.insert(server_id.to_owned(), cancel.clone());
            Busy {
                map: &self.cancels,
                id: server_id.to_owned(),
            }
        };

        let provider = make_provider(kind, provider_config(store, kind)?);
        let redactor = redactor_for(&facts.host, consent.redact);
        let guard = GuardedRunner {
            inner: runner,
            recheck,
            pin: facts.pin_sha.as_deref().unwrap_or_default(),
            cancel: &cancel,
            tripped: AtomicBool::new(false),
        };
        let result = agent::run(
            &*provider,
            &key,
            &self.tools,
            consent.allow_logs,
            &guard,
            &mut conv,
            &question,
            bundle,
            &redactor,
            &cancel,
        )
        .await;
        drop(key);
        drop(busy);
        if guard.tripped.load(Ordering::SeqCst) {
            // Identity changed mid-request: no provider call after it, and
            // the conversation is dropped.
            self.clear_server_provider(server_id, kind);
            return Ok(AnswerDto {
                text: format!("No answer: {IDENTITY_STOP}."),
                sections: None,
                tools_used: Vec::new(),
                data_sent: Vec::new(),
                usage: UsageDto {
                    input: 0,
                    output: 0,
                },
                stopped: Some(format!("stopped: {IDENTITY_STOP}")),
            });
        }
        match result {
            Ok(answer) => {
                lock(&self.conversations).insert(conv_key, conv);
                Ok(answer.into())
            }
            Err(agent::AgentError::Cancelled) => {
                Err(ai(AiReason::Cancelled, "the request was cancelled"))
            }
            Err(agent::AgentError::Provider(e)) => {
                // Keep the conversation so the user can retry the question.
                if !conv.is_empty() {
                    lock(&self.conversations).insert(conv_key, conv);
                }
                Err(ai(AiReason::Provider, &cap(&e.to_string())))
            }
        }
    }
}

const IDENTITY_STOP: &str = "server identity changed; start again";

/// Re-reads the server before every tool call. Runs nothing unless the server
/// is still connected with the pinned host key of this conversation; otherwise
/// it trips and cancels the request so the provider is not called again.
struct GuardedRunner<'a> {
    inner: &'a dyn ToolRunner,
    recheck: &'a (dyn Fn() -> Option<ServerFacts> + Sync),
    pin: &'a str,
    cancel: &'a CancelToken,
    tripped: AtomicBool,
}

#[async_trait]
impl ToolRunner for GuardedRunner<'_> {
    async fn run(&self, module: &str, operation: &str, args: Value) -> Result<Value, String> {
        let same =
            (self.recheck)().is_some_and(|f| f.connected && f.pin_sha.as_deref() == Some(self.pin));
        if !same {
            self.tripped.store(true, Ordering::SeqCst);
            self.cancel.cancel();
            return Err(IDENTITY_STOP.to_owned());
        }
        self.inner.run(module, operation, args).await
    }
}

/// Runs the module operations behind the offered tools, read-only.
struct DispatchRunner<'a> {
    service: &'a ServerService,
    registry: &'a Registry,
    server_id: &'a str,
}

#[async_trait]
impl ToolRunner for DispatchRunner<'_> {
    async fn run(&self, module: &str, operation: &str, args: Value) -> Result<Value, String> {
        ossiframe_desktop::dispatch::run_operation(
            self.service,
            self.registry,
            self.server_id,
            module,
            operation,
            args,
        )
        .await
        .map_err(|e| cap(&e.to_string()))
    }
}

fn facts(service: &ServerService, server_id: &str) -> Result<ServerFacts, IpcError> {
    let view = service.get(server_id)?;
    Ok(ServerFacts {
        host: view.record.host.to_string(),
        pin_sha: view.pin.map(|p| p.sha256),
        connected: view.state == ConnState::Connected,
    })
}

// ---- Setup -----------------------------------------------------------------------

/// Builds the tool set from the managed registry and manages the [`Copilot`].
/// Call after `ossiframe_desktop::tauri_support::setup`.
pub fn setup<R: Runtime>(
    app: &mut tauri::App<R>,
    tools: Vec<ToolSpec>,
) -> Result<(), Box<dyn std::error::Error>> {
    let registry = app
        .try_state::<Arc<Registry>>()
        .ok_or("the module registry is not managed yet; call tauri_support::setup first")?
        .inner()
        .clone();
    let toolset = ToolSet::new(&registry, tools).map_err(|e| format!("assistant tools: {e}"))?;
    let client = reqwest::Client::builder()
        .build()
        .map_err(|e| format!("assistant HTTP client: {e}"))?;
    let vault = Arc::new(KeychainVault::new(&app.config().identifier));
    app.manage(Copilot::new(toolset, client, vault));
    Ok(())
}

// ---- Commands --------------------------------------------------------------------

type Svc<'a> = State<'a, ServerService>;
type Cop<'a> = State<'a, Copilot>;

#[tauri::command]
pub async fn ai_get_settings(svc: Svc<'_>, cop: Cop<'_>) -> Result<SettingsDto, IpcError> {
    settings(&svc.store(), &*cop.vault)
}

#[tauri::command]
pub async fn ai_set_provider(
    svc: Svc<'_>,
    provider: Kind,
    model: String,
    region: Option<String>,
) -> Result<(), IpcError> {
    set_provider(&svc.store(), provider, &model, region.as_deref())
}

#[tauri::command]
pub async fn ai_set_key(cop: Cop<'_>, provider: Kind, key: SecretString) -> Result<(), IpcError> {
    set_key(&*cop.vault, provider, &key)
}

#[tauri::command]
pub async fn ai_delete_key(cop: Cop<'_>, provider: Kind) -> Result<(), IpcError> {
    cop.vault
        .delete(&provider.key_entry())
        .map_err(|e| keychain(&e))
}

#[tauri::command]
pub async fn ai_get_consent(svc: Svc<'_>, server_id: String) -> Result<ConsentDto, IpcError> {
    let id = check_server_id(&server_id)?;
    let store = svc.store();
    let provider = current_provider(&store)?;
    let pin = svc.get(id)?.pin.map(|p| p.sha256);
    let rec = match provider {
        Some(k) => valid_consent(&store, id, k, pin.as_deref())?,
        None => None,
    };
    Ok(ConsentDto {
        accepted: rec.is_some(),
        redact: rec.as_ref().is_none_or(|r| r.redact),
        allow_logs: rec.as_ref().is_some_and(|r| r.allow_logs),
        provider,
    })
}

#[tauri::command]
pub async fn ai_set_consent(
    svc: Svc<'_>,
    cop: Cop<'_>,
    server_id: String,
    accepted: bool,
    redact: bool,
    allow_logs: bool,
) -> Result<(), IpcError> {
    let id = check_server_id(&server_id)?;
    let store = svc.store();
    let kind = current_provider(&store)?
        .ok_or_else(|| ai(AiReason::NoProvider, "choose a provider first"))?;
    let pin = svc
        .get(id)?
        .pin
        .map(|p| p.sha256)
        .ok_or_else(|| ai(AiReason::NotConnected, "connect to the server once first"))?;
    cop.apply_consent(
        &store,
        id,
        kind,
        &ConsentRecord {
            accepted,
            redact,
            allow_logs,
            host_key_sha256: pin,
        },
    )
}

#[tauri::command]
pub async fn ai_start(
    svc: Svc<'_>,
    cop: Cop<'_>,
    registry: State<'_, Arc<Registry>>,
    server_id: String,
    context: ContextInput,
) -> Result<AnswerDto, IpcError> {
    turn(&svc, &cop, &registry, &server_id, Mode::Start(context)).await
}

#[tauri::command]
pub async fn ai_ask(
    svc: Svc<'_>,
    cop: Cop<'_>,
    registry: State<'_, Arc<Registry>>,
    server_id: String,
    question: String,
) -> Result<AnswerDto, IpcError> {
    turn(&svc, &cop, &registry, &server_id, Mode::Ask(question)).await
}

async fn turn(
    svc: &ServerService,
    cop: &Copilot,
    registry: &Registry,
    server_id: &str,
    mode: Mode,
) -> Result<AnswerDto, IpcError> {
    let id = check_server_id(server_id)?;
    let now = facts(svc, id)?;
    let runner = DispatchRunner {
        service: svc,
        registry,
        server_id: id,
    };
    cop.run_turn(
        &svc.store(),
        id,
        &now,
        mode,
        &|kind, cfg| cop.provider(kind, cfg),
        &runner,
        &|| facts(svc, id).ok(),
    )
    .await
}

#[tauri::command]
pub async fn ai_cancel(cop: Cop<'_>, server_id: String) -> Result<(), IpcError> {
    let id = check_server_id(&server_id)?;
    if let Some(token) = lock(&cop.cancels).get(id) {
        token.cancel();
    }
    Ok(())
}

#[tauri::command]
pub async fn ai_test_connection(svc: Svc<'_>, cop: Cop<'_>) -> Result<TestDto, IpcError> {
    cop.test_connection(&svc.store(), &|kind, cfg| cop.provider(kind, cfg))
        .await
}

#[tauri::command]
pub async fn ai_clear(cop: Cop<'_>, server_id: String) -> Result<(), IpcError> {
    cop.clear_server(check_server_id(&server_id)?);
    Ok(())
}

// ---- Tests -----------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderError, Reply, Stop, Turn, Usage};
    use ossiframe_core::{Hostname, Port, ServerName, SshUser};
    use ossiframe_desktop::store::{AuthConfig, ServerRecord};
    #[cfg(feature = "records")]
    use ossiframe_desktop::store::{NewOperation, OperationIdentity};
    use ossiframe_desktop::vault::MemoryVault;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    const SID: &str = "3f2a7b1c-0000-4000-8000-000000000001";
    const OTHER: &str = "3f2a7b1c-0000-4000-8000-000000000002";
    #[cfg(feature = "records")]
    const OP: &str = "3f2a7b1c-0000-4000-8000-0000000000aa";
    const SECRET_KEY: &str = "sk-test-SECRET-123";

    struct Fake {
        calls: Arc<AtomicUsize>,
        offered: Arc<Mutex<Vec<String>>>,
    }

    #[async_trait]
    impl Provider for Fake {
        fn model(&self) -> &str {
            "m"
        }
        fn build_request(&self, turn: &Turn) -> Value {
            *lock(&self.offered) = turn.tools.iter().map(|t| t.name.clone()).collect();
            serde_json::json!({})
        }
        async fn send(&self, _: &ApiKey, _: &Value, _: Duration) -> Result<Reply, ProviderError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(Reply {
                text: vec!["ok".into()],
                tool_calls: Vec::new(),
                stop: Stop::End,
                usage: Usage::default(),
                raw: None,
            })
        }
    }

    struct NoRun;
    #[async_trait]
    impl ToolRunner for NoRun {
        async fn run(&self, _: &str, _: &str, _: Value) -> Result<Value, String> {
            Err("no".into())
        }
    }

    struct Rig {
        store: Store,
        vault: Arc<MemoryVault>,
        cop: Copilot,
        calls: Arc<AtomicUsize>,
        offered: Arc<Mutex<Vec<String>>>,
    }

    fn rig() -> Rig {
        let registry = crate::testutil::registry();
        let tools = ToolSet::new(
            &registry,
            vec![
                crate::tools::inventory::server_info(),
                crate::tools::inventory::service_logs(),
            ],
        )
        .unwrap();
        let vault = Arc::new(MemoryVault::default());
        let store = Store::open_in_memory().unwrap();
        for id in [SID, OTHER] {
            store
                .insert(&ServerRecord {
                    id: id.into(),
                    name: ServerName::parse("web").unwrap(),
                    host: Hostname::parse("example.com").unwrap(),
                    port: Port::new(22).unwrap(),
                    username: SshUser::parse("root").unwrap(),
                    auth: AuthConfig::Password,
                    secret_ref: None,
                    created_at: "t".into(),
                    updated_at: "t".into(),
                })
                .unwrap();
        }
        Rig {
            store,
            cop: Copilot::new(tools, reqwest::Client::new(), vault.clone()),
            vault,
            calls: Arc::default(),
            offered: Arc::default(),
        }
    }

    impl Rig {
        fn configure(&self, kind: Kind) {
            set_provider(&self.store, kind, "model-x", None).unwrap();
            set_key(&*self.vault, kind, &SecretString::new(SECRET_KEY.into())).unwrap();
        }
        fn consent(&self, kind: Kind, pin: &str, logs: bool) {
            store_consent(
                &self.store,
                SID,
                kind,
                &ConsentRecord {
                    accepted: true,
                    redact: true,
                    allow_logs: logs,
                    host_key_sha256: pin.into(),
                },
            )
            .unwrap();
        }
        async fn go(
            &self,
            pin: Option<&str>,
            connected: bool,
            mode: Mode,
        ) -> Result<AnswerDto, IpcError> {
            let f = ServerFacts {
                host: "example.com".into(),
                pin_sha: pin.map(Into::into),
                connected,
            };
            let (calls, offered) = (self.calls.clone(), self.offered.clone());
            self.cop
                .run_turn(
                    &self.store,
                    SID,
                    &f,
                    mode,
                    &move |_, _| {
                        Box::new(Fake {
                            calls: calls.clone(),
                            offered: offered.clone(),
                        })
                    },
                    &NoRun,
                    &|| Some(f.clone()),
                )
                .await
        }
    }

    fn reason(e: IpcError) -> AiReason {
        match e {
            IpcError::Ai { reason, .. } => reason,
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn command_names_are_unique() {
        let set: std::collections::BTreeSet<_> = COMMAND_NAMES.iter().collect();
        assert_eq!(set.len(), COMMAND_NAMES.len());
    }

    #[test]
    fn key_is_write_only_and_validated() {
        let r = rig();
        r.configure(Kind::Anthropic);
        let s = settings(&r.store, &*r.vault).unwrap();
        assert!(s.has_key["anthropic"] && !s.has_key["openai"] && !s.has_key["bedrock"]);
        assert_eq!(s.provider, Some(Kind::Anthropic));
        assert_eq!(s.models["anthropic"], "model-x");
        assert_eq!(s.models["openai"], openai::DEFAULT_MODEL);
        assert_eq!(s.models["bedrock"], bedrock::DEFAULT_MODEL);
        assert_eq!(s.bedrock_region, bedrock::DEFAULT_REGION);
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains(SECRET_KEY));
        assert!(
            !format!(
                "{:?} {s:?} {:?}",
                r.cop,
                ModelsDto::from([("anthropic", "a".to_owned()), ("openai", "b".to_owned())])
            )
            .contains(SECRET_KEY)
        );
        // The key is not in the store either.
        assert_eq!(
            r.store.get_meta("ai.provider").unwrap().as_deref(),
            Some("anthropic")
        );
        for bad in ["", "has space", "tab\t", "ünï", &"a".repeat(513)] {
            let e = set_key(&*r.vault, Kind::OpenAi, &SecretString::new(bad.into()));
            assert!(e.is_err(), "{bad:?}");
        }
        assert!(set_provider(&r.store, Kind::OpenAi, "bad model!", None).is_err());
        assert!(set_provider(&r.store, Kind::OpenAi, "", None).is_err());
        r.vault.delete(&Kind::Anthropic.key_entry()).unwrap();
        assert!(!settings(&r.store, &*r.vault).unwrap().has_key["anthropic"]);
    }

    #[test]
    fn bedrock_has_a_validated_region_and_the_other_providers_have_none() {
        let r = rig();
        for bad in ["", "us-east-1.evil.com", "US-EAST-1", "us-east", "../x"] {
            let e = set_provider(&r.store, Kind::Bedrock, "m", Some(bad));
            assert!(e.is_err(), "{bad:?}");
        }
        assert!(set_provider(&r.store, Kind::Bedrock, "..", None).is_err());
        assert!(set_provider(&r.store, Kind::Bedrock, ".hidden", None).is_err());
        assert!(
            set_provider(&r.store, Kind::OpenAi, "m", Some("us-east-1")).is_err(),
            "only Bedrock has a region"
        );
        // Nothing was saved by the refused calls.
        assert_eq!(settings(&r.store, &*r.vault).unwrap().provider, None);
        set_provider(
            &r.store,
            Kind::Bedrock,
            "us.anthropic.claude-x:0",
            Some("eu-west-1"),
        )
        .unwrap();
        let s = settings(&r.store, &*r.vault).unwrap();
        assert_eq!(s.provider, Some(Kind::Bedrock));
        assert_eq!(s.bedrock_region, "eu-west-1");
        assert_eq!(s.models["bedrock"], "us.anthropic.claude-x:0");
        let cfg = provider_config(&r.store, Kind::Bedrock).unwrap();
        assert_eq!(cfg.region.as_deref(), Some("eu-west-1"));
        assert_eq!(
            provider_config(&r.store, Kind::OpenAi).unwrap().region,
            None
        );
        // A stored region that is not valid is ignored, not used to build a host.
        r.store.set_meta(BEDROCK_REGION_META, "evil.com").unwrap();
        assert_eq!(bedrock_region(&r.store).unwrap(), bedrock::DEFAULT_REGION);
    }

    struct Answers(
        Result<(), ProviderError>,
        Arc<AtomicUsize>,
        Arc<Mutex<Option<Turn>>>,
    );

    #[async_trait]
    impl Provider for Answers {
        fn model(&self) -> &str {
            "m"
        }
        fn build_request(&self, turn: &Turn) -> Value {
            *lock(&self.2) = Some(turn.clone());
            serde_json::json!({})
        }
        async fn send(&self, _: &ApiKey, _: &Value, _: Duration) -> Result<Reply, ProviderError> {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.clone().map(|()| Reply {
                text: vec!["OK".into()],
                tool_calls: Vec::new(),
                stop: Stop::End,
                usage: Usage::default(),
                raw: None,
            })
        }
    }

    #[tokio::test]
    async fn the_connection_test_sends_one_fixed_question_and_nothing_else() {
        let r = rig();
        let test = |result: Result<(), ProviderError>| {
            let (n, seen) = (Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(None)));
            (n.clone(), seen.clone(), result, n, seen)
        };
        // No provider and no key are named, not sent.
        let (n, _, res, n2, seen2) = test(Ok(()));
        let make = move |_: Kind, _: ProviderConfig| -> Box<dyn Provider> {
            Box::new(Answers(res.clone(), n2.clone(), seen2.clone()))
        };
        let e = r.cop.test_connection(&r.store, &make).await.unwrap_err();
        assert_eq!(reason(e), AiReason::NoProvider);
        set_provider(&r.store, Kind::Anthropic, "m", None).unwrap();
        let e = r.cop.test_connection(&r.store, &make).await.unwrap_err();
        assert_eq!(reason(e), AiReason::NoKey);
        assert_eq!(n.load(Ordering::SeqCst), 0, "nothing was sent");

        r.configure(Kind::Anthropic);
        let dto = r.cop.test_connection(&r.store, &make).await.unwrap();
        assert!(dto.ok, "{dto:?}");
        assert_eq!(n.load(Ordering::SeqCst), 1);

        // A failure is reported in words, without the key.
        let (n, seen, res, n2, seen2) = test(Err(ProviderError::KeyRejected));
        let make = move |_: Kind, _: ProviderConfig| -> Box<dyn Provider> {
            Box::new(Answers(res.clone(), n2.clone(), seen2.clone()))
        };
        let dto = r.cop.test_connection(&r.store, &make).await.unwrap();
        assert!(!dto.ok);
        assert!(dto.message.contains("rejected") && !dto.message.contains(SECRET_KEY));
        let turn = lock(&seen).clone().unwrap();
        assert!(turn.tools.is_empty(), "no tool is offered");
        assert_eq!(turn.messages.len(), 1);
        assert!(turn.max_output_tokens <= 16);
        assert_eq!(n.load(Ordering::SeqCst), 1);
        // It starts no conversation and takes no server lock.
        assert!(lock(&r.cop.conversations).is_empty());
        assert!(lock(&r.cop.cancels).is_empty());
    }

    #[test]
    fn suggestions_are_offered_per_provider() {
        let r = rig();
        let s = settings(&r.store, &*r.vault).unwrap();
        assert_eq!(s.suggested_models.len(), Kind::ALL.len());
        assert!(s.suggested_models["anthropic"].contains(&anthropic::DEFAULT_MODEL));
        assert_eq!(s.suggested_models["bedrock"], vec![bedrock::DEFAULT_MODEL]);
    }

    #[test]
    fn bedrock_consent_is_per_region() {
        let r = rig();
        set_provider(&r.store, Kind::Bedrock, "m", Some("us-east-1")).unwrap();
        let rec = ConsentRecord {
            accepted: true,
            redact: true,
            allow_logs: false,
            host_key_sha256: "P1".into(),
        };
        store_consent(&r.store, SID, Kind::Bedrock, &rec).unwrap();
        assert!(
            valid_consent(&r.store, SID, Kind::Bedrock, Some("P1"))
                .unwrap()
                .is_some()
        );
        set_provider(&r.store, Kind::Bedrock, "m", Some("eu-west-1")).unwrap();
        assert!(
            valid_consent(&r.store, SID, Kind::Bedrock, Some("P1"))
                .unwrap()
                .is_none(),
            "another region asks again"
        );
        set_provider(&r.store, Kind::Bedrock, "m", Some("us-east-1")).unwrap();
        assert!(
            valid_consent(&r.store, SID, Kind::Bedrock, Some("P1"))
                .unwrap()
                .is_some()
        );
    }

    #[tokio::test]
    async fn no_provider_request_without_every_precondition() {
        let r = rig();
        let ask = || Mode::Ask("why?".into());
        assert_eq!(
            reason(r.go(Some("P1"), true, ask()).await.unwrap_err()),
            AiReason::NoProvider
        );
        set_provider(&r.store, Kind::Anthropic, "m", None).unwrap();
        assert_eq!(
            reason(r.go(Some("P1"), true, ask()).await.unwrap_err()),
            AiReason::NoKey
        );
        r.configure(Kind::Anthropic);
        assert_eq!(
            reason(r.go(Some("P1"), true, ask()).await.unwrap_err()),
            AiReason::NoConsent
        );
        r.consent(Kind::Anthropic, "P1", false);
        assert_eq!(
            reason(r.go(Some("P1"), false, ask()).await.unwrap_err()),
            AiReason::NotConnected
        );
        // Withdrawn consent.
        store_consent(
            &r.store,
            SID,
            Kind::Anthropic,
            &ConsentRecord {
                accepted: false,
                redact: true,
                allow_logs: false,
                host_key_sha256: "P1".into(),
            },
        )
        .unwrap();
        assert_eq!(
            reason(r.go(Some("P1"), true, ask()).await.unwrap_err()),
            AiReason::NoConsent
        );
        assert_eq!(r.calls.load(Ordering::SeqCst), 0);
        // Bad question is refused before anything else.
        assert!(
            r.go(Some("P1"), true, Mode::Ask(String::new()))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn consent_is_invalid_after_host_key_change() {
        let r = rig();
        r.configure(Kind::Anthropic);
        r.consent(Kind::Anthropic, "P1", false);
        assert!(
            valid_consent(&r.store, SID, Kind::Anthropic, Some("P1"))
                .unwrap()
                .is_some()
        );
        assert!(
            valid_consent(&r.store, SID, Kind::Anthropic, Some("P2"))
                .unwrap()
                .is_none()
        );
        assert!(
            valid_consent(&r.store, SID, Kind::Anthropic, None)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            reason(
                r.go(Some("P2"), true, Mode::Ask("x".into()))
                    .await
                    .unwrap_err()
            ),
            AiReason::NoConsent
        );
        assert_eq!(r.calls.load(Ordering::SeqCst), 0);
        r.go(Some("P1"), true, Mode::Ask("x".into())).await.unwrap();
        assert_eq!(r.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn log_tools_need_allow_logs() {
        let r = rig();
        r.configure(Kind::Anthropic);
        r.consent(Kind::Anthropic, "P1", false);
        r.go(Some("P1"), true, Mode::Start(ContextInput::Server))
            .await
            .unwrap();
        let names = lock(&r.offered).clone();
        assert!(names.contains(&"linux_inventory__server_info".to_owned()));
        assert!(!names.iter().any(|n| n.contains("logs")), "{names:?}");
        r.consent(Kind::Anthropic, "P1", true);
        r.go(Some("P1"), true, Mode::Start(ContextInput::Server))
            .await
            .unwrap();
        assert!(lock(&r.offered).iter().any(|n| n.contains("logs")));
    }

    fn logs_input(lines: Vec<String>) -> ContextInput {
        ContextInput::Logs {
            source: "nginx-error".into(),
            lines,
        }
    }
    #[tokio::test]
    async fn logs_context_is_refused_without_allow_logs() {
        let r = rig();
        r.configure(Kind::Anthropic);
        r.consent(Kind::Anthropic, "P1", false);
        let e = r
            .go(
                Some("P1"),
                true,
                Mode::Start(logs_input(vec!["error x".into()])),
            )
            .await
            .unwrap_err();
        match e {
            IpcError::Ai { reason, message } => {
                assert_eq!(reason, AiReason::NoConsent);
                assert_eq!(
                    message,
                    "Logs are not allowed in AI consent for this server"
                );
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(r.calls.load(Ordering::SeqCst), 0);
        r.consent(Kind::Anthropic, "P1", true);
        r.go(
            Some("P1"),
            true,
            Mode::Start(logs_input(vec!["error x".into()])),
        )
        .await
        .unwrap();
        assert_eq!(r.calls.load(Ordering::SeqCst), 1);
    }
    #[test]
    fn logs_context_caps_are_enforced() {
        assert!(check_context(&logs_input(vec!["a".into()])).is_ok());
        let many = vec!["a".to_owned(); 501];
        let long = vec!["a".repeat(1_001)];
        let total = vec!["a".repeat(1_000); 40];
        for bad in [Vec::new(), many, long, total] {
            assert!(check_context(&logs_input(bad)).is_err());
        }
        let bad_source = ContextInput::Logs {
            source: "Bad Source".into(),
            lines: vec!["a".into()],
        };
        assert!(check_context(&bad_source).is_err());
        let ok: ContextInput =
            serde_json::from_str(r#"{"kind":"logs","source":"journal","lines":["x"]}"#).unwrap();
        assert!(check_context(&ok).is_ok());
    }
    #[tokio::test]
    async fn conversation_key_follows_provider_and_host_key() {
        let r = rig();
        r.configure(Kind::Anthropic);
        r.consent(Kind::Anthropic, "P1", false);
        r.go(Some("P1"), true, Mode::Start(ContextInput::Server))
            .await
            .unwrap();
        assert_eq!(lock(&r.cop.conversations).len(), 1);
        // Same key: continues the same conversation.
        r.go(Some("P1"), true, Mode::Ask("more".into()))
            .await
            .unwrap();
        assert_eq!(lock(&r.cop.conversations).len(), 1);
        // Another host key (with fresh consent): a new conversation.
        r.consent(Kind::Anthropic, "P2", false);
        r.go(Some("P2"), true, Mode::Ask("more".into()))
            .await
            .unwrap();
        // Another provider: a new conversation.
        r.configure(Kind::OpenAi);
        r.consent(Kind::OpenAi, "P2", false);
        r.go(Some("P2"), true, Mode::Ask("more".into()))
            .await
            .unwrap();
        let keys: Vec<_> = lock(&r.cop.conversations).keys().cloned().collect();
        assert_eq!(keys.len(), 3, "{keys:?}");
        r.cop.clear_server_provider(SID, Kind::OpenAi);
        assert_eq!(lock(&r.cop.conversations).len(), 2);
        r.cop.clear_server(SID);
        assert!(lock(&r.cop.conversations).is_empty());
    }

    #[cfg(feature = "records")]
    fn new_op(r: &Rig, server: &str) {
        r.store
            .insert_operation(&NewOperation {
                id: OP.into(),
                identity: OperationIdentity {
                    server_id: server.into(),
                    name: "web".into(),
                    host: "secret-host.example".into(),
                    port: 22,
                    user: "deployer".into(),
                    host_key_sha256: "P1".into(),
                },
                kind: "provision".into(),
                plan_digest: "d".into(),
                plan_json: serde_json::json!({
                    "components": ["nginx"],
                    "steps": [{"id": "s1", "title": "Install nginx", "command": {"program": "secret-program"}}]
                })
                .to_string(),
            })
            .unwrap();
    }

    #[cfg(feature = "records")]
    #[test]
    fn operation_from_another_server_is_refused_and_context_is_non_secret() {
        let r = rig();
        new_op(&r, OTHER);
        let e = load_context(
            &r.store,
            SID,
            ContextInput::Operation {
                operation_id: OP.into(),
            },
        )
        .unwrap_err();
        assert_eq!(reason(e), AiReason::ContextMismatch);
        let e = load_context(
            &r.store,
            SID,
            ContextInput::Operation {
                operation_id: "3f2a7b1c-0000-4000-8000-0000000000bb".into(),
            },
        )
        .unwrap_err();
        assert_eq!(e, IpcError::NotFound);

        let r = rig();
        new_op(&r, SID);
        let ctx = load_context(
            &r.store,
            SID,
            ContextInput::Operation {
                operation_id: OP.into(),
            },
        )
        .unwrap();
        let text = ctx.bundle(&redactor_for("example.com", true), false);
        assert!(text.contains("Install nginx") && text.contains("nginx"));
        for secret in ["secret-host.example", "deployer", "secret-program", "P1"] {
            assert!(!text.contains(secret), "{secret}");
        }
    }

    #[test]
    fn app_from_another_server_is_refused_and_context_is_non_secret() {
        let r = rig();
        let app = AppRecord {
            id: "3f2a7b1c-0000-4000-8000-0000000000cc".into(),
            server_id: OTHER.into(),
            slug: "shop".into(),
            app_type: "laravel".into(),
            domain: "shop.example.org".into(),
            repo_url: "git@secret-git.example:org/repo.git".into(),
            repo_branch: "main".into(),
            entry_file: "public/index.php".into(),
            linux_user: "secret-linux-user".into(),
            app_root: "/srv/secret-root".into(),
            db_enabled: true,
            db_name: Some("secretdb".into()),
            db_user: Some("secretdbuser".into()),
            disable_default_site: false,
            state: "active".into(),
            current_release_id: None,
            created_at: "t".into(),
            updated_at: "t".into(),
        };
        r.store.insert_app(&app).unwrap();
        let input = || ContextInput::App {
            app_id: app.id.clone(),
        };
        assert_eq!(
            reason(load_context(&r.store, SID, input()).unwrap_err()),
            AiReason::ContextMismatch
        );
        let ctx = load_context(&r.store, OTHER, input()).unwrap();
        let text = ctx.bundle(&redactor_for("example.com", true), false);
        assert!(text.contains("shop.example.org") && text.contains("laravel"));
        for secret in ["secret-git", "secret-linux-user", "secret-root", "secretdb"] {
            assert!(!text.contains(secret), "{secret}");
        }
    }

    fn consent_rec(accepted: bool, redact: bool, logs: bool) -> ConsentRecord {
        ConsentRecord {
            accepted,
            redact,
            allow_logs: logs,
            host_key_sha256: "P1".into(),
        }
    }

    #[tokio::test]
    async fn changed_consent_clears_history_and_unchanged_keeps_it() {
        let r = rig();
        r.configure(Kind::Anthropic);
        let k = Kind::Anthropic;
        r.cop
            .apply_consent(&r.store, SID, k, &consent_rec(true, true, false))
            .unwrap();
        r.go(Some("P1"), true, Mode::Start(ContextInput::Server))
            .await
            .unwrap();
        assert_eq!(lock(&r.cop.conversations).len(), 1);
        r.cop
            .apply_consent(&r.store, SID, k, &consent_rec(true, true, false))
            .unwrap();
        assert_eq!(lock(&r.cop.conversations).len(), 1);
        for next in [
            consent_rec(true, false, false),
            consent_rec(true, false, true),
            consent_rec(false, false, true),
        ] {
            r.cop.apply_consent(&r.store, SID, k, &next).unwrap();
            assert!(lock(&r.cop.conversations).is_empty());
            r.cop
                .apply_consent(&r.store, SID, k, &consent_rec(true, true, false))
                .unwrap();
            r.go(Some("P1"), true, Mode::Start(ContextInput::Server))
                .await
                .unwrap();
            assert_eq!(lock(&r.cop.conversations).len(), 1);
        }
    }

    struct OneToolCall(AtomicUsize);
    #[async_trait]
    impl Provider for OneToolCall {
        fn model(&self) -> &str {
            "m"
        }
        fn build_request(&self, _: &Turn) -> Value {
            serde_json::json!({})
        }
        async fn send(&self, _: &ApiKey, _: &Value, _: Duration) -> Result<Reply, ProviderError> {
            let first = self.0.fetch_add(1, Ordering::SeqCst) == 0;
            Ok(Reply {
                text: vec!["ok".into()],
                tool_calls: if first {
                    vec![crate::provider::ToolCall {
                        id: "c1".into(),
                        name: "linux_inventory__server_info".into(),
                        arguments: serde_json::json!({}),
                    }]
                } else {
                    Vec::new()
                },
                stop: Stop::End,
                usage: Usage::default(),
                raw: None,
            })
        }
    }

    struct CountRun(Arc<AtomicUsize>);
    #[async_trait]
    impl ToolRunner for CountRun {
        async fn run(&self, _: &str, _: &str, _: Value) -> Result<Value, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(serde_json::json!({}))
        }
    }

    #[tokio::test]
    async fn tool_call_after_identity_change_runs_nothing_and_stops() {
        for (live_pin, connected) in [("P2", true), ("P1", false)] {
            let r = rig();
            r.configure(Kind::Anthropic);
            r.consent(Kind::Anthropic, "P1", false);
            let f = ServerFacts {
                host: "example.com".into(),
                pin_sha: Some("P1".into()),
                connected: true,
            };
            let ran = Arc::new(AtomicUsize::new(0));
            let provider_calls = Arc::new(AtomicUsize::new(0));
            let pc = provider_calls.clone();
            let live = ServerFacts {
                pin_sha: Some(live_pin.into()),
                connected,
                ..f.clone()
            };
            let a = r
                .cop
                .run_turn(
                    &r.store,
                    SID,
                    &f,
                    Mode::Start(ContextInput::Server),
                    &move |_, _| {
                        let _ = &pc;
                        Box::new(OneToolCall(AtomicUsize::new(0)))
                    },
                    &CountRun(ran.clone()),
                    &|| Some(live.clone()),
                )
                .await
                .unwrap();
            assert_eq!(ran.load(Ordering::SeqCst), 0);
            assert!(a.stopped.unwrap().contains("server identity changed"));
            assert!(a.tools_used.is_empty());
            assert!(lock(&r.cop.conversations).is_empty());
            assert!(lock(&r.cop.cancels).is_empty());
        }
        // Control: the same server still pinned and connected runs the tool.
        let r = rig();
        r.configure(Kind::Anthropic);
        r.consent(Kind::Anthropic, "P1", false);
        let f = ServerFacts {
            host: "example.com".into(),
            pin_sha: Some("P1".into()),
            connected: true,
        };
        let ran = Arc::new(AtomicUsize::new(0));
        let a = r
            .cop
            .run_turn(
                &r.store,
                SID,
                &f,
                Mode::Start(ContextInput::Server),
                &|_, _| Box::new(OneToolCall(AtomicUsize::new(0))),
                &CountRun(ran.clone()),
                &|| Some(f.clone()),
            )
            .await
            .unwrap();
        assert_eq!(ran.load(Ordering::SeqCst), 1);
        assert_eq!(a.stopped, None);
    }

    struct Hang;
    #[async_trait]
    impl Provider for Hang {
        fn model(&self) -> &str {
            "m"
        }
        fn build_request(&self, _: &Turn) -> Value {
            serde_json::json!({})
        }
        async fn send(&self, _: &ApiKey, _: &Value, _: Duration) -> Result<Reply, ProviderError> {
            std::future::pending().await
        }
    }

    #[tokio::test]
    async fn withdrawing_consent_cancels_the_active_request_and_stores_nothing() {
        let r = rig();
        r.configure(Kind::Anthropic);
        r.consent(Kind::Anthropic, "P1", false);
        r.go(Some("P1"), true, Mode::Start(ContextInput::Server))
            .await
            .unwrap();
        assert_eq!(lock(&r.cop.conversations).len(), 1);
        let f = ServerFacts {
            host: "example.com".into(),
            pin_sha: Some("P1".into()),
            connected: true,
        };
        let live = || Some(f.clone());
        let turn = r.cop.run_turn(
            &r.store,
            SID,
            &f,
            Mode::Ask("more".into()),
            &|_, _| Box::new(Hang),
            &NoRun,
            &live,
        );
        let withdraw = async {
            while !lock(&r.cop.cancels).contains_key(SID) {
                tokio::task::yield_now().await;
            }
            r.cop
                .apply_consent(
                    &r.store,
                    SID,
                    Kind::Anthropic,
                    &consent_rec(false, true, false),
                )
                .unwrap();
        };
        let (res, ()) = tokio::join!(turn, withdraw);
        assert_eq!(reason(res.unwrap_err()), AiReason::Cancelled);
        assert!(lock(&r.cop.conversations).is_empty());
        assert!(lock(&r.cop.cancels).is_empty());
    }

    #[test]
    fn context_input_is_typed() {
        let ok: ContextInput =
            serde_json::from_str(r#"{"kind":"operation","operationId":"x"}"#).unwrap();
        assert!(check_context(&ok).is_err());
        assert!(serde_json::from_str::<ContextInput>(r#"{"kind":"shell","cmd":"id"}"#).is_err());
        assert!(check_context(&ContextInput::AuditReport { steps: Vec::new() }).is_err());
    }
}
