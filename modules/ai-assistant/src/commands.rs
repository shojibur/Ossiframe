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
    AppContext, AuditCheck, AuditStep, Context, OperationSummary, ReleaseContext,
};
#[cfg(feature = "records")]
use crate::context::{OperationContext, PlanSummary, StepContext, VerificationCheck};
use crate::provider::anthropic::{self, Anthropic};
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
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{Manager, Runtime, State};

/// Bare names of the commands, for `AppManifest::commands` and capability
/// `allow-` entries.
pub const COMMAND_NAMES: [&str; 10] = [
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
];

const MAX_QUESTION_CHARS: usize = 2000;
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
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Anthropic => "anthropic",
            Kind::OpenAi => "openai",
        }
    }
    fn default_model(self) -> &'static str {
        match self {
            Kind::Anthropic => anthropic::DEFAULT_MODEL,
            Kind::OpenAi => openai::DEFAULT_MODEL,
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
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelsDto {
    pub anthropic: String,
    pub openai: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HasKeyDto {
    pub anthropic: bool,
    pub openai: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub provider: Option<Kind>,
    pub models: ModelsDto,
    pub has_key: HasKeyDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentDto {
    pub accepted: bool,
    pub redact: bool,
    pub allow_logs: bool,
    pub provider: Option<Kind>,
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
    AuditReport { steps: Vec<AuditStep> },
    Finding { check: Box<AuditCheck> },
    Operation { operation_id: String },
    App { app_id: String },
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
        models: ModelsDto {
            anthropic: model_for(store, Kind::Anthropic)?,
            openai: model_for(store, Kind::OpenAi)?,
        },
        has_key: HasKeyDto {
            anthropic: has_key(vault, Kind::Anthropic)?,
            openai: has_key(vault, Kind::OpenAi)?,
        },
    })
}

fn set_provider(store: &Store, kind: Kind, model: &str) -> Result<(), IpcError> {
    if !valid_model(model) {
        return Err(validation(
            "model",
            "use letters, digits and . _ : - (1 to 100)",
        ));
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

fn consent_meta(server_id: &str, kind: Kind) -> String {
    format!("ai.consent.{server_id}.{}", kind.as_str())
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
        .get_meta(&consent_meta(server_id, kind))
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
        .set_meta(&consent_meta(server_id, kind), &json)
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

    fn provider(&self, kind: Kind, model: String) -> Box<dyn Provider> {
        match kind {
            Kind::Anthropic => Box::new(Anthropic::new(self.client.clone(), Some(model))),
            Kind::OpenAi => Box::new(OpenAi::new(self.client.clone(), Some(model))),
        }
    }

    fn clear_server(&self, server_id: &str) {
        lock(&self.conversations).retain(|k, _| k.0 != server_id);
    }

    fn clear_server_provider(&self, server_id: &str, kind: Kind) {
        lock(&self.conversations).retain(|k, _| !(k.0 == server_id && k.2 == kind));
    }

    /// One turn. Checks, in order: input, provider, key, consent, connection.
    /// Nothing reaches `make_provider` before all of them pass.
    async fn run_turn(
        &self,
        store: &Store,
        server_id: &str,
        facts: &ServerFacts,
        mode: Mode,
        make_provider: &(dyn Fn(Kind, String) -> Box<dyn Provider> + Sync),
        runner: &dyn ToolRunner,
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
                        Some(ctx.bundle(&redactor)),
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

        let provider = make_provider(kind, model_for(store, kind)?);
        let redactor = redactor_for(&facts.host, consent.redact);
        let result = agent::run(
            &*provider,
            &key,
            &self.tools,
            consent.allow_logs,
            runner,
            &mut conv,
            &question,
            bundle,
            &redactor,
            &cancel,
        )
        .await;
        drop(key);
        drop(busy);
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
pub async fn ai_set_provider(svc: Svc<'_>, provider: Kind, model: String) -> Result<(), IpcError> {
    set_provider(&svc.store(), provider, &model)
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
    store_consent(
        &store,
        id,
        kind,
        &ConsentRecord {
            accepted,
            redact,
            allow_logs,
            host_key_sha256: pin,
        },
    )?;
    if !accepted {
        cop.clear_server_provider(id, kind);
    }
    Ok(())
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
    let facts = facts(svc, id)?;
    let runner = DispatchRunner {
        service: svc,
        registry,
        server_id: id,
    };
    cop.run_turn(
        &svc.store(),
        id,
        &facts,
        mode,
        &|kind, model| cop.provider(kind, model),
        &runner,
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
    use std::sync::atomic::{AtomicUsize, Ordering};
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
            set_provider(&self.store, kind, "model-x").unwrap();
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
        assert!(s.has_key.anthropic && !s.has_key.openai);
        assert_eq!(s.provider, Some(Kind::Anthropic));
        assert_eq!(s.models.anthropic, "model-x");
        assert_eq!(s.models.openai, openai::DEFAULT_MODEL);
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains(SECRET_KEY));
        assert!(
            !format!(
                "{:?} {s:?} {:?}",
                r.cop,
                ModelsDto {
                    anthropic: "a".into(),
                    openai: "b".into()
                }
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
        assert!(set_provider(&r.store, Kind::OpenAi, "bad model!").is_err());
        assert!(set_provider(&r.store, Kind::OpenAi, "").is_err());
        r.vault.delete(&Kind::Anthropic.key_entry()).unwrap();
        assert!(!settings(&r.store, &*r.vault).unwrap().has_key.anthropic);
    }

    #[tokio::test]
    async fn no_provider_request_without_every_precondition() {
        let r = rig();
        let ask = || Mode::Ask("why?".into());
        assert_eq!(
            reason(r.go(Some("P1"), true, ask()).await.unwrap_err()),
            AiReason::NoProvider
        );
        set_provider(&r.store, Kind::Anthropic, "m").unwrap();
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
        let text = ctx.bundle(&redactor_for("example.com", true));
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
        let text = ctx.bundle(&redactor_for("example.com", true));
        assert!(text.contains("shop.example.org") && text.contains("laravel"));
        for secret in ["secret-git", "secret-linux-user", "secret-root", "secretdb"] {
            assert!(!text.contains(secret), "{secret}");
        }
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
