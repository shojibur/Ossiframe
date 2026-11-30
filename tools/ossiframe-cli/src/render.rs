//! Plain `{{key}}` token renderer for the starter template.
//!
//! Inline tokens are replaced in place. Whole-line tokens (alone on a line)
//! are replaced by value lines indented like the token; an empty value drops
//! the line. Unknown tokens and any `{{` left after substitution are errors.
use crate::plan::{GIT_URL, OssiframeSource, ResolvedModule};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    #[error("unknown template token '{{{{{0}}}}}'")]
    UnknownToken(String),
    #[error("leftover '{{{{' in rendered output")]
    Leftover,
}

#[derive(Debug, Default)]
pub struct Tokens {
    inline: BTreeMap<&'static str, String>,
    lines: BTreeMap<&'static str, Vec<String>>,
}

impl Tokens {
    pub fn inline(mut self, key: &'static str, value: impl Into<String>) -> Self {
        self.inline.insert(key, value.into());
        self
    }
    pub fn lines(mut self, key: &'static str, value: Vec<String>) -> Self {
        self.lines.insert(key, value);
        self
    }
}

pub fn render(text: &str, tokens: &Tokens) -> Result<String, RenderError> {
    let mut out = String::with_capacity(text.len());
    for raw in text.split_inclusive('\n') {
        let (line, eol) = match raw.strip_suffix("\r\n") {
            Some(l) => (l, "\r\n"),
            None => match raw.strip_suffix('\n') {
                Some(l) => (l, "\n"),
                None => (raw, ""),
            },
        };
        let trimmed = line.trim();
        let whole = trimmed
            .strip_prefix("{{")
            .and_then(|r| r.strip_suffix("}}"))
            .and_then(|k| tokens.lines.get(k));
        if let Some(values) = whole {
            let indent = &line[..line.len() - line.trim_start().len()];
            for v in values {
                out.push_str(indent);
                out.push_str(v);
                out.push_str(if eol.is_empty() { "\n" } else { eol });
            }
            continue;
        }
        out.push_str(&inline(line, tokens)?);
        out.push_str(eol);
    }
    if out.contains("{{") {
        return Err(RenderError::Leftover);
    }
    Ok(out)
}

fn inline(line: &str, tokens: &Tokens) -> Result<String, RenderError> {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err(RenderError::Leftover);
        };
        let key = &after[..end];
        match tokens.inline.get(key) {
            Some(v) => out.push_str(v),
            None => return Err(RenderError::UnknownToken(key.to_owned())),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Binary (non UTF-8) content is returned unchanged.
pub fn render_bytes(bytes: &[u8], tokens: &Tokens) -> Result<Vec<u8>, RenderError> {
    match std::str::from_utf8(bytes) {
        Ok(text) => render(text, tokens).map(String::into_bytes),
        Err(_) => Ok(bytes.to_vec()),
    }
}

/// TOML basic string. Callers guarantee no control characters.
fn toml_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A local path as it is written in a generated `Cargo.toml`.
///
/// On Windows, `canonicalize` returns a verbatim path (`\\?\C:\work`, or `\\?\UNC\host\share`), and
/// `join` adds backslashes. Cargo and Windows both accept plain forward slashes, so the manifest gets
/// `C:/work/crates/x` (or `//host/share/...`): no verbatim prefix, nothing to escape in TOML, and the
/// same text on every platform. On other platforms a backslash is a legal file name character and is
/// left alone.
pub fn cargo_path(p: &Path) -> String {
    to_cargo_path(&p.to_string_lossy(), cfg!(windows))
}

fn to_cargo_path(s: &str, windows: bool) -> String {
    if !windows {
        return s.to_owned();
    }
    let plain = if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        s.to_owned()
    };
    plain.replace('\\', "/")
}

pub fn dep_line(name: &str, source: &OssiframeSource, repo_dir: &str, extra: &str) -> String {
    let src = match source {
        OssiframeSource::Git { rev } => {
            format!("git = {}, rev = {}", toml_str(GIT_URL), toml_str(rev))
        }
        OssiframeSource::Local { root } => {
            let p = root.join(repo_dir);
            format!("path = {}", toml_str(&cargo_path(&p)))
        }
    };
    format!("{name} = {{ {src}{extra} }}")
}

/// Command names the provisioning opt-in adds (kept equal to
/// `ossiframe_desktop::provisioning::PROVISION_COMMAND_NAMES` by a test).
const PROVISION_COMMANDS: [&str; 10] = [
    "provision_components",
    "provision_preflight",
    "provision_create_plan",
    "provision_approve_plan",
    "provision_cancel",
    "provision_reconcile",
    "provision_mark_resolved",
    "provision_release_stale_lock",
    "provision_get_operation",
    "provision_list_operations",
];

/// Command names the `ai-assistant` module adds (kept equal to
/// `ossiframe_mod_ai_assistant::commands::COMMAND_NAMES` by a test).
const AI_COMMANDS: [&str; 11] = [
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
/// Report commands of `linux-audit` (kept equal to its `COMMAND_NAMES` by a test).
const AUDIT_COMMANDS: [&str; 2] = ["audit_build_report", "audit_save_report"];
/// Commands of `app-deploy` (kept equal to its `APP_COMMAND_NAMES` by a test).
const APP_COMMANDS: [&str; 19] = [
    "app_types",
    "app_list",
    "app_get",
    "app_create_plan",
    "app_redeploy_plan",
    "app_rollback_plan",
    "app_remove_plan",
    "app_enable_https_plan",
    "app_disable_https_plan",
    "app_https_status",
    "app_open_site",
    "app_forget",
    "app_approve_plan",
    "app_get_env",
    "app_set_env",
    "app_list_releases",
    "app_deploy_key_status",
    "app_check_access",
    "app_update_repo",
];
/// Command names of `linux-logs` (kept equal to its `COMMAND_NAMES` by a test).
const LOGS_COMMANDS: [&str; 1] = ["logs_save"];
/// Command names of `ssh-terminal` (kept equal to its `COMMAND_NAMES` by a test).
const TERMINAL_COMMANDS: [&str; 6] = [
    "terminal_open",
    "terminal_write",
    "terminal_ack",
    "terminal_resize",
    "terminal_close",
    "terminal_list",
];
/// Command names of `ssh-filesystem` (kept equal to its `READ_COMMAND_NAMES`
/// and `WRITE_COMMAND_NAMES` by a test). The write names exist only with
/// `--enable-file-write`.
const FILES_READ_COMMANDS: [&str; 8] = [
    "files_info",
    "files_list",
    "files_stat",
    "files_preview",
    "files_download",
    "files_transfers",
    "files_cancel",
    "files_set_mode",
];
const FILES_WRITE_COMMANDS: [&str; 5] = [
    "files_pick_upload",
    "files_upload",
    "files_mkdir",
    "files_rename",
    "files_delete",
];
/// Command names of `ssh-tunnel` (kept equal to its `COMMAND_NAMES` by a test).
const TUNNEL_COMMANDS: [&str; 6] = [
    "tunnel_list",
    "tunnel_save",
    "tunnel_delete",
    "tunnel_start",
    "tunnel_stop",
    "tunnel_suggest_port",
];
/// The end of the capability description. Without logs, the terminal, files or
/// tunnels it is the starter's original sentence, so those apps are unchanged.
fn capability_note(
    logs: bool,
    term: bool,
    files: bool,
    tunnels: bool,
    audit: bool,
    app: bool,
) -> String {
    if !logs && !term && !files && !tunnels && !audit && !app {
        return "No fs, shell, http, opener or dialog plugins.".to_owned();
    }
    let mut s = "No fs, shell, http, opener or dialog plugin permissions.".to_owned();
    if logs {
        s.push_str(" The log export save dialog is opened from Rust only.");
    }
    if audit {
        s.push_str(" The audit report save dialog is opened from Rust only.");
    }
    if app {
        s.push_str(" The app_* commands deploy applications through approved plans and the provisioning engine, with root through sudo -n (S05).");
    }
    if term {
        s.push_str(" The terminal_* commands open an interactive shell on the server, typed by the user only (ADR-0008).");
    }
    if files {
        s.push_str(" The file transfer dialogs are opened from Rust only. The files_* commands run SFTP as the SSH user, driven by the user only (ADR-0009).");
    }
    if tunnels {
        s.push_str(" The tunnel_* commands forward local TCP ports over SSH, listening on 127.0.0.1 only (ADR-0010).");
    }
    s
}

/// Tauri commands a catalog module adds to a generated app (for `list`).
/// `ssh-filesystem` counts its read commands; `--enable-file-write` adds 5.
pub fn command_count(id: &str, privileged: bool) -> usize {
    match id {
        AI_MODULE => AI_COMMANDS.len(),
        LOGS_MODULE => LOGS_COMMANDS.len(),
        AUDIT_MODULE => AUDIT_COMMANDS.len(),
        APP_MODULE => APP_COMMANDS.len(),
        TERMINAL_MODULE => TERMINAL_COMMANDS.len(),
        FILES_MODULE => FILES_READ_COMMANDS.len(),
        TUNNEL_MODULE => TUNNEL_COMMANDS.len(),
        _ if privileged => PROVISION_COMMANDS.len(),
        _ => 0,
    }
}
/// Write commands `--enable-file-write` adds to `ssh-filesystem`.
pub const FILES_WRITE_COMMAND_COUNT: usize = FILES_WRITE_COMMANDS.len();
const AI_MODULE: &str = "ai-assistant";
const LOGS_MODULE: &str = "linux-logs";
const AUDIT_MODULE: &str = "linux-audit";
const AUDIT_PATH: &str = "ossiframe_mod_linux_audit";
const APP_MODULE: &str = "app-deploy";
const APP_PATH: &str = "ossiframe_mod_app_deploy";
const TERMINAL_MODULE: &str = "ssh-terminal";
const LOGS_PATH: &str = "ossiframe_mod_linux_logs";
const TERMINAL_PATH: &str = "ossiframe_mod_ssh_terminal";
const FILES_MODULE: &str = "ssh-filesystem";
const FILES_PATH: &str = "ossiframe_mod_ssh_filesystem";
const TUNNEL_MODULE: &str = "ssh-tunnel";
const TUNNEL_PATH: &str = "ossiframe_mod_ssh_tunnel";
fn perm(name: &str) -> String {
    format!("\"allow-{}\"", name.replace('_', "-"))
}
/// Permission lines of the optional groups, in file order. Every entry has a
/// trailing comma except the very last one of the whole list.
fn permission_groups(groups: &[Vec<&str>]) -> Vec<Vec<String>> {
    let total: usize = groups.iter().map(Vec::len).sum();
    let mut seen = 0;
    groups
        .iter()
        .map(|g| {
            g.iter()
                .map(|n| {
                    seen += 1;
                    format!("{}{}", perm(n), if seen == total { "" } else { "," })
                })
                .collect()
        })
        .collect()
}
const AI_PATH: &str = "ossiframe_mod_ai_assistant";

/// The template tokens, filled from validated inputs. The provisioning tokens
/// are empty unless a privileged module is selected (the caller has already
/// checked `--enable-provisioning`), so the default output has none of them.
#[allow(clippy::too_many_lines)]
pub fn starter_tokens(
    product_name: &str,
    identifier: &str,
    package_name: &str,
    lib_name: &str,
    source: &OssiframeSource,
    modules: &[ResolvedModule],
    file_write: bool,
) -> Tokens {
    let prov = modules.iter().find(|m| m.entry.privileged);
    let on = prov.is_some();
    let ai = modules.iter().any(|m| m.id().as_str() == AI_MODULE);
    let audit = modules.iter().any(|m| m.id().as_str() == AUDIT_MODULE);
    let app = modules.iter().any(|m| m.id().as_str() == APP_MODULE);
    let logs = modules.iter().any(|m| m.id().as_str() == LOGS_MODULE);
    let term = modules.iter().any(|m| m.id().as_str() == TERMINAL_MODULE);
    let files = modules.iter().any(|m| m.id().as_str() == FILES_MODULE);
    let tunnels = modules.iter().any(|m| m.id().as_str() == TUNNEL_MODULE);
    let any_extra = on || ai || logs || term || files || tunnels || audit || app;
    let when_ai = |lines: Vec<String>| if ai { lines } else { Vec::new() };
    let when_logs = |lines: Vec<String>| if logs { lines } else { Vec::new() };
    let when_term = |lines: Vec<String>| if term { lines } else { Vec::new() };
    let when_files = |lines: Vec<String>| if files { lines } else { Vec::new() };
    let when_tunnels = |lines: Vec<String>| if tunnels { lines } else { Vec::new() };
    let when_audit = |lines: Vec<String>| if audit { lines } else { Vec::new() };
    let when_app = |lines: Vec<String>| if app { lines } else { Vec::new() };
    // `?;` after a setup step that is followed by another one.
    let semi_ai = if term { "?;" } else { "" };
    // Extra `.chain(..)` calls for the test lists, in a fixed order.
    let mut chain = String::from("COMMAND_NAMES.iter()");
    let mut extra_len = String::from("COMMAND_NAMES.len()");
    if on {
        chain.push_str(".chain(PROVISION_COMMAND_NAMES)");
        extra_len.push_str(" + PROVISION_COMMAND_NAMES.len()");
    }
    if ai {
        chain.push_str(".chain(&AI_COMMAND_NAMES)");
        extra_len.push_str(" + AI_COMMAND_NAMES.len()");
    }
    if logs {
        chain.push_str(".chain(&LOGS_COMMAND_NAMES)");
        extra_len.push_str(" + LOGS_COMMAND_NAMES.len()");
    }
    if term {
        chain.push_str(".chain(&TERMINAL_COMMAND_NAMES)");
        extra_len.push_str(" + TERMINAL_COMMAND_NAMES.len()");
    }
    if files {
        chain.push_str(".chain(&FILES_READ_COMMAND_NAMES)");
        extra_len.push_str(" + FILES_READ_COMMAND_NAMES.len()");
        if file_write {
            chain.push_str(".chain(&FILES_WRITE_COMMAND_NAMES)");
            extra_len.push_str(" + FILES_WRITE_COMMAND_NAMES.len()");
        }
    }
    if tunnels {
        chain.push_str(".chain(&TUNNEL_COMMAND_NAMES)");
        extra_len.push_str(" + TUNNEL_COMMAND_NAMES.len()");
    }
    if audit {
        chain.push_str(".chain(&AUDIT_COMMAND_NAMES)");
        extra_len.push_str(" + AUDIT_COMMAND_NAMES.len()");
    }
    if app {
        chain.push_str(".chain(APP_COMMAND_NAMES)");
        extra_len.push_str(" + APP_COMMAND_NAMES.len()");
    }
    let loop_expr = if any_extra {
        chain.clone()
    } else {
        "COMMAND_NAMES".to_owned()
    };
    let ossiframe_deps = vec![
        dep_line("ossiframe-core", source, "crates/ossiframe-core", ""),
        dep_line(
            "ossiframe-desktop",
            source,
            "crates/ossiframe-desktop",
            if on {
                ", features = [\"tauri\", \"provisioning\"]"
            } else {
                ", features = [\"tauri\"]"
            },
        ),
    ];
    let module_deps = modules
        .iter()
        .map(|m| {
            if m.entry.is_example {
                // Copied into the generated app, in both modes.
                format!(
                    "{} = {{ path = \"../modules/{}\" }}",
                    m.entry.crate_name,
                    m.id()
                )
            } else {
                // `records` (operation records for "Diagnose failure") needs
                // the desktop operation engine, so only provisioning apps get it.
                let extra = match (m.entry.tauri_feature, on && m.id().as_str() == AI_MODULE) {
                    (true, true) => ", features = [\"records\"]",
                    // File write commands exist only in builds with `write`.
                    (true, false) if m.entry.files && file_write => ", features = [\"write\"]",
                    (true, false) => ", features = [\"tauri\"]",
                    (false, _) => "",
                };
                dep_line(m.entry.crate_name, source, m.entry.crate_dir, extra)
            }
        })
        .collect();
    let with_ui = || modules.iter().filter(|m| m.entry.ui_dir.is_some());
    let when = |lines: Vec<String>| if on { lines } else { Vec::new() };
    let names = || PROVISION_COMMANDS.iter();
    let last = PROVISION_COMMANDS.len() - 1;
    let ai_names: Vec<&str> = if ai { AI_COMMANDS.to_vec() } else { Vec::new() };
    let logs_names: Vec<&str> = if logs {
        LOGS_COMMANDS.to_vec()
    } else {
        Vec::new()
    };
    let term_names: Vec<&str> = if term {
        TERMINAL_COMMANDS.to_vec()
    } else {
        Vec::new()
    };
    let mut files_names: Vec<&str> = if files {
        FILES_READ_COMMANDS.to_vec()
    } else {
        Vec::new()
    };
    if files && file_write {
        files_names.extend(FILES_WRITE_COMMANDS);
    }
    let tunnel_names: Vec<&str> = if tunnels {
        TUNNEL_COMMANDS.to_vec()
    } else {
        Vec::new()
    };
    let audit_names: Vec<&str> = if audit {
        AUDIT_COMMANDS.to_vec()
    } else {
        Vec::new()
    };
    let app_names: Vec<&str> = if app {
        APP_COMMANDS.to_vec()
    } else {
        Vec::new()
    };
    let mut later = permission_groups(&[
        ai_names,
        logs_names,
        term_names,
        files_names.clone(),
        tunnel_names,
        audit_names,
        app_names,
    ])
    .into_iter();
    let ai_perms = later.next().unwrap_or_default();
    let logs_perms = later.next().unwrap_or_default();
    let term_perms = later.next().unwrap_or_default();
    let files_perms = later.next().unwrap_or_default();
    let tunnel_perms = later.next().unwrap_or_default();
    let audit_perms = later.next().unwrap_or_default();
    let app_perms = later.next().unwrap_or_default();
    Tokens::default()
        .inline("product_name", product_name)
        .inline("identifier", identifier)
        .inline("package_name", package_name)
        .inline("lib_name", lib_name)
        .inline("setup_try", if on || ai || term { "?;" } else { "" })
        .inline("capability_note", capability_note(logs, term, files, tunnels, audit, app))
        .inline("command_names_iter", chain)
        .inline("command_names_loop", loop_expr)
        .inline("command_names_len", extra_len)
        .inline("permissions_comma", if any_extra { "," } else { "" })
        .lines(
            "provision_uses",
            // Only the plain provisioning setup names `provisioning` and `Arc`.
            // With application deployment the app crate's setup does both, so
            // importing them would be unused.
            when(if app {
                vec!["use ossiframe_desktop::provisioning::commands as provision;".to_owned()]
            } else {
                vec![
                    "use ossiframe_desktop::provisioning::{self, commands as provision};"
                        .to_owned(),
                    "use std::sync::Arc;".to_owned(),
                ]
            }),
        )
        .lines(
            "provision_setup",
            when(vec![if app {
                // One engine: app deployment's setup registers provisioning
                // with the application-aware provisioner.
                format!("{APP_PATH}::commands::setup(app){}", if ai || term { "?;" } else { "" })
            } else {
                format!(
                    "provisioning::setup(app, Arc::new({})){}",
                    prov.map_or("", |m| m.entry.type_path),
                    if ai || term { "?;" } else { "" }
                )
            }]),
        )
        .lines(
            "provision_handlers",
            when(names().map(|n| format!("provision::{n},")).collect()),
        )
        .lines(
            "provision_build_names",
            when(names().map(|n| format!("\"{n}\",")).collect()),
        )
        .lines(
            "provision_permissions",
            when(
                names()
                    .enumerate()
                    .map(|(i, n)| {
                        let sep = if i == last && !(ai || logs || term || files || tunnels || audit || app) { "" } else { "," };
                        format!("\"allow-{}\"{sep}", n.replace('_', "-"))
                    })
                    .collect(),
            ),
        )
        .lines(
            "provision_test_uses",
            when(vec![
                "use ossiframe_desktop::provisioning::PROVISION_COMMAND_NAMES;".to_owned(),
            ]),
        )
        .lines(
            "ai_setup",
            when_ai(if audit {
                vec![
                    format!("{AI_PATH}::commands::setup(app, {{"),
                    "    // Explicit read-only tool allowlist. Nothing else is a tool.".to_owned(),
                    format!("    let mut tools = {AI_PATH}::tools::inventory::all();"),
                    format!("    tools.extend({AI_PATH}::tools::audit::all());"),
                    "    tools".to_owned(),
                    format!("}}){semi_ai}"),
                ]
            } else {
                vec![
                    "// Explicit read-only tool allowlist. Nothing else is a tool.".to_owned(),
                    format!(
                        "{AI_PATH}::commands::setup(app, {AI_PATH}::tools::inventory::all()){semi_ai}"
                    ),
                ]
            }),
        )
        .lines(
            "ai_handlers",
            when_ai(
                AI_COMMANDS
                    .iter()
                    .map(|n| format!("{AI_PATH}::commands::{n},"))
                    .collect(),
            ),
        )
        .lines(
            "ai_build_names",
            when_ai(AI_COMMANDS.iter().map(|n| format!("\"{n}\",")).collect()),
        )
        .lines("ai_permissions", ai_perms)
        .lines(
            "ai_test_uses",
            when_ai(vec![format!(
                "use {AI_PATH}::commands::COMMAND_NAMES as AI_COMMAND_NAMES;"
            )]),
        )
        .lines(
            "terminal_setup",
            when_term(vec![format!("{TERMINAL_PATH}::commands::setup(app)")]),
        )
        // xterm adds <style> elements at run time; the release policy blocks them (no monospace font, no
        // colours). Only apps with the terminal allow inline style elements, and nothing else: style
        // attributes, scripts and eval stay blocked.
        .inline(
            "terminal_csp",
            if term {
                "; style-src-elem 'self' 'unsafe-inline'"
            } else {
                ""
            },
        )
        .lines(
            "dialog_plugin",
            if logs || files || audit {
                vec![
                "// Rust API only (log and report export, file transfers). No window is granted `dialog:` permissions.".to_owned(),
                ".plugin(tauri_plugin_dialog::init())".to_owned(),
                ]
            } else {
                Vec::new()
            },
        )
        .lines("dialog_dep", if logs || files || audit { vec!["tauri-plugin-dialog = \"2\"".to_owned()] } else { Vec::new() })
        .lines(
            "logs_handlers",
            when_logs(LOGS_COMMANDS.iter().map(|n| format!("{LOGS_PATH}::commands::{n},")).collect()),
        )
        .lines(
            "logs_build_names",
            when_logs(LOGS_COMMANDS.iter().map(|n| format!("\"{n}\",")).collect()),
        )
        .lines("logs_permissions", logs_perms)
        .lines(
            "logs_test_uses",
            when_logs(vec![format!(
                "use {LOGS_PATH}::commands::COMMAND_NAMES as LOGS_COMMAND_NAMES;"
            )]),
        )
        .lines(
            "terminal_handlers",
            when_term(
                TERMINAL_COMMANDS
                    .iter()
                    .map(|n| format!("{TERMINAL_PATH}::commands::{n},"))
                    .collect(),
            ),
        )
        .lines(
            "terminal_build_names",
            when_term(TERMINAL_COMMANDS.iter().map(|n| format!("\"{n}\",")).collect()),
        )
        .lines("terminal_permissions", term_perms)
        .lines(
            "terminal_test_uses",
            when_term(vec![format!(
                "use {TERMINAL_PATH}::commands::COMMAND_NAMES as TERMINAL_COMMAND_NAMES;"
            )]),
        )
        .lines(
            "files_handlers",
            when_files(
                files_names
                    .iter()
                    .map(|n| format!("{FILES_PATH}::commands::{n},"))
                    .collect(),
            ),
        )
        .lines(
            "files_build_names",
            when_files(files_names.iter().map(|n| format!("\"{n}\",")).collect()),
        )
        .lines("files_permissions", files_perms)
        .lines(
            "files_test_uses",
            when_files({
                let mut v = vec![format!(
                    "use {FILES_PATH}::commands::READ_COMMAND_NAMES as FILES_READ_COMMAND_NAMES;"
                )];
                if file_write {
                    v.push(format!(
                        "use {FILES_PATH}::commands::WRITE_COMMAND_NAMES as FILES_WRITE_COMMAND_NAMES;"
                    ));
                }
                v
            }),
        )
        .lines(
            "tunnel_handlers",
            when_tunnels(
                TUNNEL_COMMANDS
                    .iter()
                    .map(|n| format!("{TUNNEL_PATH}::commands::{n},"))
                    .collect(),
            ),
        )
        .lines(
            "tunnel_build_names",
            when_tunnels(TUNNEL_COMMANDS.iter().map(|n| format!("\"{n}\",")).collect()),
        )
        .lines("tunnel_permissions", tunnel_perms)
        .lines(
            "tunnel_test_uses",
            when_tunnels(vec![format!(
                "use {TUNNEL_PATH}::commands::COMMAND_NAMES as TUNNEL_COMMAND_NAMES;"
            )]),
        )
        .lines(
            "audit_handlers",
            when_audit(AUDIT_COMMANDS.iter().map(|n| format!("{AUDIT_PATH}::commands::{n},")).collect()),
        )
        .lines(
            "audit_build_names",
            when_audit(AUDIT_COMMANDS.iter().map(|n| format!("\"{n}\",")).collect()),
        )
        .lines("audit_permissions", audit_perms)
        .lines(
            "audit_test_uses",
            when_audit(vec![format!(
                "use {AUDIT_PATH}::commands::COMMAND_NAMES as AUDIT_COMMAND_NAMES;"
            )]),
        )
        .lines(
            "app_handlers",
            when_app(APP_COMMANDS.iter().map(|n| format!("{APP_PATH}::commands::{n},")).collect()),
        )
        .lines(
            "app_build_names",
            when_app(APP_COMMANDS.iter().map(|n| format!("\"{n}\",")).collect()),
        )
        .lines("app_permissions", app_perms)
        .lines(
            "app_test_uses",
            when_app(vec![format!("use {APP_PATH}::commands::APP_COMMAND_NAMES;")]),
        )
        .lines(
            "terminal_npm_deps",
            when_term(vec![
                "\"@xterm/addon-fit\": \"^0.11.0\",".to_owned(),
                "\"@xterm/xterm\": \"^6.0.0\",".to_owned(),
            ]),
        )
        .lines(
            "copilot_import",
            when_ai(vec![
                "import { CopilotProvider } from \"./modules/ai-assistant\";".to_owned(),
            ]),
        )
        .lines(
            "copilot_open",
            when_ai(vec!["<CopilotProvider>".to_owned()]),
        )
        .lines(
            "copilot_close",
            when_ai(vec!["</CopilotProvider>".to_owned()]),
        )
        .lines("ossiframe_deps", ossiframe_deps)
        .lines("module_deps", module_deps)
        .lines(
            "module_registrations",
            modules
                .iter()
                .map(|m| format!(".register({})", m.entry.type_path))
                .collect(),
        )
        .lines(
            "module_ui_imports",
            with_ui()
                .map(|m| format!("import * as {} from \"./modules/{}\";", m.ui_alias, m.id()))
                .collect(),
        )
        .lines(
            "module_ui_list",
            with_ui().map(|m| format!("{},", m.ui_alias)).collect(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{catalog, resolve_modules};
    use ossiframe_core::ModuleId;
    use std::path::PathBuf;

    fn t() -> Tokens {
        Tokens::default()
            .inline("a", "X")
            .lines("many", vec!["l1".into(), "l2".into()])
            .lines("none", vec![])
    }

    #[test]
    fn inline_replaces_all_occurrences() {
        assert_eq!(render("{{a}}-{{a}}\n", &t()).unwrap(), "X-X\n");
    }

    #[test]
    fn whole_line_is_indented_and_empty_drops_line() {
        let src = "k {\n    {{many}}\n  {{none}}\n}\n";
        assert_eq!(render(src, &t()).unwrap(), "k {\n    l1\n    l2\n}\n");
    }

    #[test]
    fn crlf_is_preserved() {
        assert_eq!(render("  {{many}}\r\n", &t()).unwrap(), "  l1\r\n  l2\r\n");
    }

    #[test]
    fn unknown_and_leftover_tokens_are_rejected() {
        assert_eq!(
            render("{{nope}}", &t()).unwrap_err(),
            RenderError::UnknownToken("nope".into())
        );
        assert_eq!(render("a {{ b", &t()).unwrap_err(), RenderError::Leftover);
        // A whole-line key used inline is not an inline token.
        assert!(render("x {{many}}", &t()).is_err());
        // Values are not re-scanned, but a value that brings `{{` is caught.
        let bad = Tokens::default().inline("a", "{{b");
        assert_eq!(render("{{a}}", &bad).unwrap_err(), RenderError::Leftover);
    }

    #[test]
    fn provisioning_tokens_are_empty_without_the_module_and_filled_with_it() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        let probe = "{{ossiframe_deps}}\n{{provision_uses}}\n{{provision_setup}}\n{{provision_handlers}}\n{{provision_build_names}}\n{{provision_permissions}}\n{{provision_test_uses}}\n[{{setup_try}}{{permissions_comma}}{{command_names_len}}]\n";
        let off = render(probe, &tokens_for(&src, &["linux-inventory"], false)).unwrap();
        assert!(!off.contains("provision"), "{off}");
        assert!(off.contains("features = [\"tauri\"]") && off.ends_with("[COMMAND_NAMES.len()]\n"));
        let on = render(probe, &tokens_for(&src, &["ubuntu-provisioning"], false)).unwrap();
        assert!(
            on.contains("features = [\"tauri\", \"provisioning\"]"),
            "{on}"
        );
        assert!(on.contains("provisioning::setup(app, Arc::new(ossiframe_mod_ubuntu_provisioning::UbuntuProvisioning))"));
        for n in PROVISION_COMMANDS {
            let perm = format!("\"allow-{}\"", n.replace('_', "-"));
            for needle in [format!("provision::{n},"), format!("\"{n}\","), perm] {
                assert!(on.contains(&needle), "missing {needle}");
            }
        }
        assert!(
            on.contains("\"allow-provision-list-operations\"\n"),
            "last has no comma"
        );
    }

    #[test]
    fn ai_tokens_are_empty_without_the_module_and_filled_with_it() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        let probe = "{{module_deps}}\n{{ai_setup}}\n{{ai_handlers}}\n{{ai_build_names}}\n{{ai_permissions}}\n{{ai_test_uses}}\n{{copilot_import}}\n{{copilot_open}}\n{{copilot_close}}\n[{{setup_try}}{{permissions_comma}}{{command_names_iter}}|{{command_names_loop}}|{{command_names_len}}]\n";
        let off = render(probe, &tokens_for(&src, &["linux-inventory"], false)).unwrap();
        assert!(
            !off.contains("ai_") && !off.contains("ai-assistant") && !off.contains("Copilot"),
            "{off}"
        );
        assert!(
            off.ends_with("[COMMAND_NAMES.iter()|COMMAND_NAMES|COMMAND_NAMES.len()]\n"),
            "{off}"
        );
        // Inventory only: no audit tools.
        let on = render(probe, &tokens_for(&src, &["ai-assistant"], false)).unwrap();
        assert!(on.contains("ossiframe-mod-ai-assistant = { git = "));
        assert!(on.contains("features = [\"tauri\"] }"), "{on}");
        assert!(on.contains("tools::inventory::all())"), "{on}");
        assert!(!on.contains("tools::audit"), "{on}");
        for n in AI_COMMANDS {
            let perm = format!("\"allow-{}\"", n.replace('_', "-"));
            for needle in [
                format!("ossiframe_mod_ai_assistant::commands::{n},"),
                format!("\"{n}\","),
                perm,
            ] {
                assert!(on.contains(&needle), "missing {needle}");
            }
        }
        assert!(
            on.contains("\"allow-ai-test-connection\"\n"),
            "last has no comma"
        );
        assert!(on.contains("[?;,COMMAND_NAMES.iter().chain(&AI_COMMAND_NAMES)|"));
        assert!(on.ends_with("COMMAND_NAMES.len() + AI_COMMAND_NAMES.len()]\n"));
        assert!(on.contains("<CopilotProvider>") && on.contains("</CopilotProvider>"));
        // With linux-audit the allowlist adds the audit tools.
        let both = render(
            probe,
            &tokens_for(&src, &["ai-assistant", "linux-audit"], false),
        )
        .unwrap();
        assert!(both.contains("tools.extend(ossiframe_mod_ai_assistant::tools::audit::all());"));
    }

    #[test]
    fn provisioning_imports_are_only_the_ones_the_setup_uses() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        let probe = "{{provision_uses}}\n{{provision_setup}}\n";
        let plain = render(probe, &tokens_for(&src, &["ubuntu-provisioning"], false)).unwrap();
        assert!(
            plain.contains("provisioning::{self, commands as provision}"),
            "{plain}"
        );
        assert!(plain.contains("use std::sync::Arc;") && plain.contains("Arc::new("));
        let with_app = render(
            probe,
            &tokens_for(&src, &["ubuntu-provisioning", "app-deploy"], false),
        )
        .unwrap();
        assert!(with_app.contains("use ossiframe_desktop::provisioning::commands as provision;"));
        assert!(
            !with_app.contains("Arc") && !with_app.contains("{self,"),
            "{with_app}"
        );
    }

    #[test]
    fn ai_command_list_equals_the_module_source() {
        let src = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../modules/ai-assistant/src/commands.rs"),
        )
        .unwrap();
        let block = src
            .split("pub const COMMAND_NAMES: [&str; 11] = [")
            .nth(1)
            .expect("COMMAND_NAMES");
        let names: Vec<&str> = block
            .split("];")
            .next()
            .unwrap()
            .split('"')
            .skip(1)
            .step_by(2)
            .collect();
        assert_eq!(names, AI_COMMANDS);
    }

    #[test]
    fn ai_with_provisioning_keeps_commas_valid() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        let probe = "{{provision_setup}}\n{{provision_permissions}}\n{{ai_permissions}}\n";
        let out = render(
            probe,
            &tokens_for(&src, &["ubuntu-provisioning", "ai-assistant"], false),
        )
        .unwrap();
        assert!(
            out.contains("Arc::new(ossiframe_mod_ubuntu_provisioning::UbuntuProvisioning))?;"),
            "{out}"
        );
        assert!(
            out.contains("\"allow-provision-list-operations\",\n"),
            "{out}"
        );
    }

    const EXT_PROBE: &str = "{{dialog_plugin}}\n{{dialog_dep}}\n{{terminal_setup}}\n{{logs_handlers}}\n{{terminal_handlers}}\n{{logs_build_names}}\n{{terminal_build_names}}\n{{logs_permissions}}\n{{terminal_permissions}}\n{{ai_permissions}}\n{{logs_test_uses}}\n{{terminal_test_uses}}\n{{terminal_npm_deps}}\n[{{setup_try}}{{permissions_comma}}{{command_names_iter}}|{{command_names_loop}}|{{command_names_len}}]\n";
    #[test]
    fn new_module_tokens_are_empty_without_the_modules() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        for mods in [
            &["linux-inventory"][..],
            &["linux-monitoring"],
            &["ai-assistant"],
        ] {
            let out = render(EXT_PROBE, &tokens_for(&src, mods, false)).unwrap();
            for needle in ["logs", "terminal", "dialog", "xterm", "LOGS_", "TERMINAL_"] {
                assert!(!out.contains(needle), "{mods:?}: {needle} in {out}");
            }
        }
        // Monitoring has no commands and no setup at all.
        let out = render(EXT_PROBE, &tokens_for(&src, &["linux-monitoring"], false)).unwrap();
        assert_eq!(
            out,
            "[COMMAND_NAMES.iter()|COMMAND_NAMES|COMMAND_NAMES.len()]\n"
        );
    }
    #[test]
    fn logs_tokens_add_save_command_and_dialog_plugin_only() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        let out = render(EXT_PROBE, &tokens_for(&src, &["linux-logs"], false)).unwrap();
        assert!(
            out.contains(".plugin(tauri_plugin_dialog::init())"),
            "{out}"
        );
        assert!(out.contains("tauri-plugin-dialog = \"2\""));
        assert!(out.contains("ossiframe_mod_linux_logs::commands::logs_save,"));
        assert!(out.contains("\"logs_save\","));
        assert!(
            out.contains("\"allow-logs-save\"\n"),
            "last permission has no comma: {out}"
        );
        assert!(!out.contains("terminal") && !out.contains("xterm"), "{out}");
        assert!(out.ends_with("[,COMMAND_NAMES.iter().chain(&LOGS_COMMAND_NAMES)|COMMAND_NAMES.iter().chain(&LOGS_COMMAND_NAMES)|COMMAND_NAMES.len() + LOGS_COMMAND_NAMES.len()]\n"), "{out}");
        // No dialog permission is ever granted.
        assert!(!out.contains("\"dialog:"));
    }
    #[test]
    fn terminal_tokens_add_commands_setup_and_xterm_but_no_dialog() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        let out = render(EXT_PROBE, &tokens_for(&src, &["ssh-terminal"], false)).unwrap();
        assert!(
            out.contains("ossiframe_mod_ssh_terminal::commands::setup(app)\n"),
            "{out}"
        );
        for n in TERMINAL_COMMANDS {
            for needle in [
                format!("ossiframe_mod_ssh_terminal::commands::{n},"),
                format!("\"{n}\","),
                perm(n),
            ] {
                assert!(out.contains(&needle), "missing {needle}");
            }
        }
        assert!(
            out.contains("\"allow-terminal-list\"\n"),
            "last permission has no comma"
        );
        assert!(out.contains("\"@xterm/xterm\": \"^6.0.0\",") && out.contains("@xterm/addon-fit"));
        assert!(!out.contains("dialog") && !out.contains("logs"), "{out}");
        assert!(out.contains("TERMINAL_COMMAND_NAMES.len()]"), "{out}");
        // The terminal needs inline style elements; nothing else is relaxed.
        let csp = render(
            "style-src 'self'{{terminal_csp}}; img-src",
            &tokens_for(&src, &["ssh-terminal"], false),
        )
        .unwrap();
        assert_eq!(
            csp,
            "style-src 'self'; style-src-elem 'self' 'unsafe-inline'; img-src"
        );
    }
    #[test]
    fn the_style_policy_is_only_relaxed_for_apps_with_the_terminal() {
        let src = OssiframeSource::Git {
            rev: "f".repeat(40),
        };
        for mods in [
            &["linux-inventory"][..],
            &["linux-logs"],
            &["ssh-filesystem"],
            &["ssh-tunnel"],
        ] {
            let csp = render(
                "style-src 'self'{{terminal_csp}}; img-src",
                &tokens_for(&src, mods, false),
            )
            .unwrap();
            assert_eq!(csp, "style-src 'self'; img-src", "{mods:?}");
        }
    }
    #[test]
    fn capability_description_matches_logs_and_terminal() {
        // Apps without logs or the terminal keep the starter's sentence.
        assert_eq!(
            capability_note(false, false, false, false, false, false),
            "No fs, shell, http, opener or dialog plugins."
        );
        let logs = capability_note(true, false, false, false, false, false);
        assert!(logs.contains("save dialog is opened from Rust only"));
        assert!(!logs.contains("dialog plugins.") && !logs.contains("terminal"));
        let term = capability_note(false, true, false, false, false, false);
        assert!(term.contains("interactive shell") && term.contains("ADR-0008"));
        assert!(!term.contains("save dialog"));
        let both = capability_note(true, true, false, false, false, false);
        assert!(both.contains("save dialog") && both.contains("ADR-0008"));
        // No JSON-breaking characters in the description.
        assert!(!both.contains('"') && !both.contains('\\'));
    }
    #[test]
    fn all_optional_groups_keep_setup_and_permission_commas_valid() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        let probe = "{{provision_setup}}\n{{ai_setup}}\n{{terminal_setup}}\n{{provision_permissions}}\n{{ai_permissions}}\n{{logs_permissions}}\n{{terminal_permissions}}\n";
        let out = render(
            probe,
            &tokens_for(
                &src,
                &[
                    "ubuntu-provisioning",
                    "ai-assistant",
                    "linux-logs",
                    "ssh-terminal",
                ],
                false,
            ),
        )
        .unwrap();
        // Every setup step but the last ends in `?;`; the last is the tail expression.
        assert!(out.contains("UbuntuProvisioning))?;\n"), "{out}");
        assert!(out.contains("inventory::all())?;\n"), "{out}");
        assert!(out.contains("commands::setup(app)\n") && !out.contains("setup(app)?;"));
        // Exactly one permission without a trailing comma: the last.
        let bare: Vec<&str> = out
            .lines()
            .filter(|l| l.starts_with('"') && !l.ends_with(','))
            .collect();
        assert_eq!(bare, ["\"allow-terminal-list\""], "{out}");
        // Audit variant ends its block with `})?;` when the terminal follows.
        let out = render(
            probe,
            &tokens_for(
                &src,
                &["ai-assistant", "linux-audit", "ssh-terminal"],
                false,
            ),
        )
        .unwrap();
        assert!(out.contains("})?;\n"), "{out}");
    }
    #[test]
    fn files_tokens_have_read_commands_and_write_only_with_the_flag() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        let ids = [ModuleId::parse("ssh-filesystem").unwrap()];
        let m = resolve_modules(&catalog(), &ids, false).unwrap();
        let probe = "{{dialog_plugin}}\n{{dialog_dep}}\n{{module_deps}}\n{{files_handlers}}\n{{files_build_names}}\n{{files_permissions}}\n{{files_test_uses}}\n[{{command_names_iter}}]\n{{capability_note}}\n";
        let tk = |w| {
            starter_tokens(
                "Acme Ops",
                "dev.example.acme",
                "acme-ops",
                "acme_ops",
                &src,
                &m,
                w,
            )
        };
        let ro = render(probe, &tk(false)).unwrap();
        assert!(
            ro.contains("tauri_plugin_dialog::init()")
                && ro.contains("tauri-plugin-dialog = \"2\"")
        );
        assert!(
            ro.contains("features = [\"tauri\"]") && !ro.contains("write"),
            "{ro}"
        );
        assert!(ro.contains("ossiframe_mod_ssh_filesystem::commands::files_set_mode,"));
        assert!(
            ro.contains("\"allow-files-set-mode\"\n"),
            "last permission has no comma: {ro}"
        );
        assert!(
            !ro.contains("WRITE") && !ro.contains("files_upload") && !ro.contains("files_delete"),
            "{ro}"
        );
        let rw = render(probe, &tk(true)).unwrap();
        assert!(rw.contains("features = [\"write\"]"), "{rw}");
        for n in FILES_READ_COMMANDS.iter().chain(&FILES_WRITE_COMMANDS) {
            assert!(rw.contains(&format!("commands::{n},")), "{n}");
            assert!(rw.contains(&format!("\"{n}\",")), "{n}");
        }
        assert!(rw.contains("\"allow-files-delete\"\n"), "{rw}");
        assert!(
            rw.contains("FILES_WRITE_COMMAND_NAMES.len()")
                || rw.contains(".chain(&FILES_WRITE_COMMAND_NAMES)")
        );
        assert!(rw.contains("ADR-0009"));
    }
    #[test]
    fn tunnel_tokens_fill_with_the_module_and_stay_empty_without() {
        let src = OssiframeSource::Git {
            rev: "e".repeat(40),
        };
        let probe = "{{module_deps}}\n{{tunnel_handlers}}\n{{tunnel_build_names}}\n{{tunnel_permissions}}\n{{tunnel_test_uses}}\n[{{command_names_iter}}]\n{{capability_note}}\n";
        let on = render(probe, &tokens_for(&src, &["ssh-tunnel"], false)).unwrap();
        assert!(on.contains("features = [\"tauri\"] }"), "{on}");
        for n in TUNNEL_COMMANDS {
            assert!(on.contains(&format!("ossiframe_mod_ssh_tunnel::commands::{n},")));
            assert!(on.contains(&format!("\"{n}\",")));
            assert!(on.contains(&format!("\"allow-{}\"", n.replace('_', "-"))));
        }
        assert!(
            on.contains("\"allow-tunnel-suggest-port\"\n"),
            "last has no comma"
        );
        assert!(
            on.contains("TUNNEL_COMMAND_NAMES.len()")
                || on.contains(".chain(&TUNNEL_COMMAND_NAMES)")
        );
        assert!(on.contains("The tunnel_* commands forward local TCP ports over SSH, listening on 127.0.0.1 only (ADR-0010)."));
        let off = render(probe, &tokens_for(&src, &["linux-monitoring"], false)).unwrap();
        assert!(!off.contains("tunnel") && !off.contains("TUNNEL"), "{off}");
    }
    #[test]
    fn files_command_lists_equal_the_module_source() {
        let src = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../modules/ssh-filesystem/src/commands.rs"),
        )
        .unwrap();
        for (marker, expected) in [
            (
                "pub const READ_COMMAND_NAMES: [&str; 8] = [",
                FILES_READ_COMMANDS.to_vec(),
            ),
            (
                "pub const WRITE_COMMAND_NAMES: [&str; 5] = [",
                FILES_WRITE_COMMANDS.to_vec(),
            ),
        ] {
            let block = src.split(marker).nth(1).expect(marker);
            let names: Vec<&str> = block
                .split("];")
                .next()
                .unwrap()
                .split('"')
                .skip(1)
                .step_by(2)
                .collect();
            assert_eq!(names, expected, "{marker}");
        }
    }
    #[test]
    fn audit_and_app_deploy_tokens_add_their_commands_and_one_setup() {
        let src = OssiframeSource::Git {
            rev: "f".repeat(40),
        };
        let probe = "{{provision_setup}}\n{{dialog_plugin}}\n{{audit_handlers}}\n{{audit_permissions}}\n{{app_handlers}}\n{{app_build_names}}\n{{app_permissions}}\n{{app_test_uses}}\n{{capability_note}}\n";
        let audit = render(probe, &tokens_for(&src, &["linux-audit"], false)).unwrap();
        assert!(audit.contains("ossiframe_mod_linux_audit::commands::audit_save_report,"));
        assert!(audit.contains("\"allow-audit-build-report\""));
        assert!(
            audit.contains("tauri_plugin_dialog::init()") && audit.contains("report save dialog")
        );
        assert!(
            !audit.contains("app_") && !audit.contains("provisioning::setup"),
            "{audit}"
        );
        let app = render(probe, &tokens_for(&src, &["app-deploy"], false)).unwrap();
        assert!(
            app.contains("ossiframe_mod_app_deploy::commands::setup(app)"),
            "{app}"
        );
        assert!(
            !app.contains("provisioning::setup(app"),
            "one engine: {app}"
        );
        assert_eq!(
            app.matches("ossiframe_mod_app_deploy::commands::app_")
                .count(),
            APP_COMMANDS.len()
        );
        assert_eq!(app.matches("\"allow-app-").count(), APP_COMMANDS.len());
        assert!(app.contains("use ossiframe_mod_app_deploy::commands::APP_COMMAND_NAMES;"));
        assert!(app.contains("approved plans"));
    }
    #[test]
    fn app_and_audit_command_lists_equal_the_module_sources() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules");
        let names = |text: &str, start: &str| -> Vec<String> {
            let block = text.split(start).nth(1).expect(start);
            block
                .split("];")
                .next()
                .unwrap()
                .split('"')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect()
        };
        let app = std::fs::read_to_string(root.join("app-deploy/src/commands.rs")).unwrap();
        assert_eq!(
            names(&app, "pub const APP_COMMAND_NAMES: &[&str] = &["),
            APP_COMMANDS
        );
        let audit = std::fs::read_to_string(root.join("linux-audit/src/commands.rs")).unwrap();
        assert_eq!(
            names(&audit, "pub const COMMAND_NAMES: [&str; 2] = ["),
            AUDIT_COMMANDS
        );
    }
    #[test]
    fn logs_and_terminal_command_lists_equal_the_module_sources() {
        for (file, count, expected) in [
            ("linux-logs", 1, LOGS_COMMANDS.to_vec()),
            ("ssh-terminal", 6, TERMINAL_COMMANDS.to_vec()),
            ("ssh-tunnel", 6, TUNNEL_COMMANDS.to_vec()),
        ] {
            let src = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../../modules/{file}/src/commands.rs")),
            )
            .unwrap();
            let block = src
                .split(&format!("pub const COMMAND_NAMES: [&str; {count}] = ["))
                .nth(1)
                .expect("COMMAND_NAMES");
            let names: Vec<&str> = block
                .split("];")
                .next()
                .unwrap()
                .split('"')
                .skip(1)
                .step_by(2)
                .collect();
            assert_eq!(names, expected, "{file}");
        }
    }
    #[test]
    fn binary_is_copied_unchanged() {
        let b = [0xff, 0xfe, b'{', b'{'];
        assert_eq!(render_bytes(&b, &t()).unwrap(), b);
    }

    fn tokens_for(source: &OssiframeSource, req: &[&str], example: bool) -> Tokens {
        let ids: Vec<ModuleId> = req.iter().map(|s| ModuleId::parse(s).unwrap()).collect();
        let m = resolve_modules(&catalog(), &ids, example).unwrap();
        starter_tokens(
            "Acme Ops",
            "dev.example.acme",
            "acme-ops",
            "acme_ops",
            source,
            &m,
            false,
        )
    }

    #[test]
    fn git_mode_uses_one_rev_and_no_paths_outside_the_app() {
        let rev = "a".repeat(40);
        let src = OssiframeSource::Git { rev: rev.clone() };
        let tk = tokens_for(&src, &["linux-inventory"], true);
        let out = render(
            "{{ossiframe_deps}}\n{{module_deps}}\n{{module_registrations}}\n",
            &tk,
        )
        .unwrap();
        assert_eq!(out.matches(&format!("rev = \"{rev}\"")).count(), 3);
        assert!(out.contains(
            "ossiframe-desktop = { git = \"https://github.com/shojibur/Ossiframe\", rev"
        ));
        assert!(out.contains("features = [\"tauri\"]"));
        assert!(out.contains("ossiframe-mod-ports-example = { path = \"../modules/ports\" }"));
        assert_eq!(out.matches("path =").count(), 1, "{out}");
    }

    #[test]
    fn linux_audit_deps_in_both_modes_and_no_ui_tokens() {
        let git = OssiframeSource::Git {
            rev: "d".repeat(40),
        };
        let out = render(
            "{{module_deps}}\n{{module_ui_list}}\n",
            &tokens_for(&git, &["linux-audit"], false),
        )
        .unwrap();
        assert!(
            out.contains("ossiframe-mod-linux-inventory = { git = "),
            "{out}"
        );
        assert!(
            out.contains("ossiframe-mod-linux-audit = { git = "),
            "{out}"
        );
        assert!(out.find("linux-inventory").unwrap() < out.find("linux-audit").unwrap());
        assert!(out.contains("ui_linux_inventory,") && out.contains("ui_linux_audit,"));
        let local = OssiframeSource::Local {
            root: PathBuf::from("/work/Ossiframe"),
        };
        let out = render(
            "{{module_deps}}\n",
            &tokens_for(&local, &["linux-audit"], false),
        )
        .unwrap();
        assert!(out.contains("ossiframe-mod-linux-inventory = { path = \"/work/Ossiframe/modules/linux-inventory\" }"), "{out}");
        assert!(
            out.contains(
                "ossiframe-mod-linux-audit = { path = \"/work/Ossiframe/modules/linux-audit\", features = [\"tauri\"] }"
            ),
            "{out}"
        );
    }

    #[test]
    fn cargo_paths_are_plain_forward_slash_paths_on_windows() {
        // Verbatim drive path from `canonicalize`, joined the way `dep_line` joins it.
        assert_eq!(
            to_cargo_path(r"\\?\C:\Users\me\Ossiframe\crates/ossiframe-core", true),
            "C:/Users/me/Ossiframe/crates/ossiframe-core"
        );
        assert_eq!(
            to_cargo_path(r"C:\Users\me\Ossiframe\modules\ssh-tunnel", true),
            "C:/Users/me/Ossiframe/modules/ssh-tunnel"
        );
        assert_eq!(
            to_cargo_path(r"\\?\UNC\build\share\Ossiframe\crates/x", true),
            "//build/share/Ossiframe/crates/x"
        );
        assert_eq!(
            to_cargo_path("/work/Ossiframe/crates/x", true),
            "/work/Ossiframe/crates/x"
        );
        for p in [r"\\?\C:\a\b", r"C:\a\b", r"\\?\UNC\h\s\b", "/a/b"] {
            let out = to_cargo_path(p, true);
            assert!(!out.contains('\\') && !out.contains("?"), "{out}");
            // The TOML string needs no escapes, so what Cargo reads is exactly what is shown.
            assert_eq!(toml_str(&out), format!("\"{out}\""));
        }
    }

    #[test]
    fn other_platforms_leave_backslashes_in_paths_alone() {
        assert_eq!(
            to_cargo_path(r"/work/odd\name/x", false),
            r"/work/odd\name/x"
        );
    }

    #[test]
    fn local_mode_uses_paths_and_no_git_or_patch() {
        let src = OssiframeSource::Local {
            root: PathBuf::from("/work/Ossiframe"),
        };
        let tk = tokens_for(&src, &["linux-inventory"], false);
        let out = render("{{ossiframe_deps}}\n{{module_deps}}\n", &tk).unwrap();
        assert!(
            out.contains("ossiframe-core = { path = \"/work/Ossiframe/crates/ossiframe-core\" }")
        );
        assert!(out.contains(
            "ossiframe-mod-linux-inventory = { path = \"/work/Ossiframe/modules/linux-inventory\" }"
        ));
        assert!(!out.contains("git") && !out.contains("patch"), "{out}");
    }

    #[test]
    fn module_ui_tokens_follow_resolved_order_and_zero_modules_render_empty() {
        let src = OssiframeSource::Git {
            rev: "b".repeat(40),
        };
        let tk = tokens_for(&src, &["linux-inventory"], true);
        let out = render("  {{module_ui_imports}}\n[\n  {{module_ui_list}}\n]\n", &tk).unwrap();
        assert_eq!(
            out,
            "  import * as ui_linux_inventory from \"./modules/linux-inventory\";\n  import * as ui_ports from \"./modules/ports\";\n[\n  ui_linux_inventory,\n  ui_ports,\n]\n"
        );
        let tk = tokens_for(&src, &[], false);
        assert_eq!(
            render("a\n  {{module_registrations}}\n  {{module_deps}}\nb\n", &tk).unwrap(),
            "a\nb\n"
        );
    }

    #[test]
    fn real_starter_renders_with_no_leftover_tokens() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter");
        let src = OssiframeSource::Git {
            rev: "c".repeat(40),
        };
        let tk = tokens_for(&src, &["linux-inventory"], true);
        for rel in [
            "src-tauri/Cargo.toml.tmpl",
            "src-tauri/src/lib.rs",
            "src/modules.ts",
            "src/App.tsx",
            "src-tauri/build.rs",
            "src-tauri/capabilities/main.json",
            "src-tauri/tauri.conf.json",
            "README.md",
            "package.json",
            "index.html",
        ] {
            let text = std::fs::read_to_string(root.join(rel)).unwrap();
            render(&text, &tk).unwrap_or_else(|e| panic!("{rel}: {e}"));
        }
    }
}
