//! Module catalog, module resolution and Ossiframe source (rev) selection.
//! Pure functions over manifests and an injected git probe; no file writes.
use ossiframe_core::{Module, ModuleId, ModuleManifest, RegistryBuilder, RegistryError};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const GIT_URL: &str = "https://github.com/shojibur/Ossiframe";

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("modules: {0}")]
    Modules(String),
    #[error("{0}")]
    Source(String),
}

/// A module the generator knows. The manifest is read from the module crate
/// itself, so ids, names and dependencies have one source of truth.
#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub manifest: ModuleManifest,
    pub crate_name: &'static str,
    /// Rust path of the unit struct that implements `Module`.
    pub type_path: &'static str,
    /// Crate directory relative to the Ossiframe repository root.
    pub crate_dir: &'static str,
    /// Optional `ui/` directory relative to the repository root.
    pub ui_dir: Option<&'static str>,
    /// Example modules are copied into the generated app instead of referenced.
    pub is_example: bool,
    /// Needs root on the server. Only generated with `--enable-provisioning`.
    pub privileged: bool,
    /// The app enables this crate's `tauri` feature (it ships Tauri commands).
    pub tauri_feature: bool,
    /// Opens an interactive shell on servers (ADR-0008). Only generated with `--enable-terminal`.
    pub terminal: bool,
    /// Opt-in SFTP Files page (ADR-0009). Only generated with `--enable-files`.
    pub files: bool,
    /// Opt-in local port forwarding (ADR-0010). Only generated with `--enable-tunnels`.
    pub tunnels: bool,
    /// Application deployment (S05, S13). Only generated with `--enable-app-deploy`.
    pub app_deploy: bool,
    /// A developer-owned module scaffolded into the project (`new-module`).
    /// Registered like the example module, but never copied or rendered.
    pub local: bool,
}

pub fn catalog() -> Vec<CatalogEntry> {
    vec![
        CatalogEntry {
            manifest: ossiframe_mod_linux_inventory::LinuxInventory.manifest(),
            crate_name: "ossiframe-mod-linux-inventory",
            type_path: "ossiframe_mod_linux_inventory::LinuxInventory",
            crate_dir: "modules/linux-inventory",
            ui_dir: Some("modules/linux-inventory/ui"),
            is_example: false,
            privileged: false,
            tauri_feature: false,
            terminal: false,
            files: false,
            tunnels: false,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_linux_audit::LinuxAudit.manifest(),
            crate_name: "ossiframe-mod-linux-audit",
            type_path: "ossiframe_mod_linux_audit::LinuxAudit",
            crate_dir: "modules/linux-audit",
            ui_dir: Some("modules/linux-audit/ui"),
            is_example: false,
            privileged: false,
            // The report commands (save dialog) need the `tauri` feature.
            tauri_feature: true,
            terminal: false,
            files: false,
            tunnels: false,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_ports_example::Ports.manifest(),
            crate_name: "ossiframe-mod-ports-example",
            type_path: "ossiframe_mod_ports_example::Ports",
            crate_dir: "examples/custom-module",
            ui_dir: Some("examples/custom-module/ui"),
            is_example: true,
            privileged: false,
            tauri_feature: false,
            terminal: false,
            files: false,
            tunnels: false,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_ubuntu_provisioning::UbuntuProvisioning.manifest(),
            crate_name: "ossiframe-mod-ubuntu-provisioning",
            type_path: "ossiframe_mod_ubuntu_provisioning::UbuntuProvisioning",
            crate_dir: "modules/ubuntu-provisioning",
            ui_dir: Some("modules/ubuntu-provisioning/ui"),
            is_example: false,
            privileged: true,
            tauri_feature: false,
            terminal: false,
            files: false,
            tunnels: false,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_ai_assistant::AiAssistant.manifest(),
            crate_name: "ossiframe-mod-ai-assistant",
            type_path: "ossiframe_mod_ai_assistant::AiAssistant",
            crate_dir: "modules/ai-assistant",
            ui_dir: Some("modules/ai-assistant/ui"),
            is_example: false,
            // Read-only tools only; it needs no root and no --enable-provisioning.
            privileged: false,
            tauri_feature: true,
            terminal: false,
            files: false,
            tunnels: false,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_linux_monitoring::LinuxMonitoring.manifest(),
            crate_name: "ossiframe-mod-linux-monitoring",
            type_path: "ossiframe_mod_linux_monitoring::LinuxMonitoring",
            crate_dir: "modules/linux-monitoring",
            ui_dir: Some("modules/linux-monitoring/ui"),
            is_example: false,
            privileged: false,
            tauri_feature: false,
            terminal: false,
            files: false,
            tunnels: false,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_linux_logs::LinuxLogs.manifest(),
            crate_name: "ossiframe-mod-linux-logs",
            type_path: "ossiframe_mod_linux_logs::LinuxLogs",
            crate_dir: "modules/linux-logs",
            ui_dir: Some("modules/linux-logs/ui"),
            is_example: false,
            privileged: false,
            // `logs_save` (save dialog) needs the `tauri` feature and the dialog plugin.
            tauri_feature: true,
            terminal: false,
            files: false,
            tunnels: false,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_ssh_terminal::SshTerminal.manifest(),
            crate_name: "ossiframe-mod-ssh-terminal",
            type_path: "ossiframe_mod_ssh_terminal::SshTerminal",
            crate_dir: "modules/ssh-terminal",
            ui_dir: Some("modules/ssh-terminal/ui"),
            is_example: false,
            privileged: false,
            tauri_feature: true,
            terminal: true,
            files: false,
            tunnels: false,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_ssh_filesystem::SshFilesystem.manifest(),
            crate_name: "ossiframe-mod-ssh-filesystem",
            type_path: "ossiframe_mod_ssh_filesystem::SshFilesystem",
            crate_dir: "modules/ssh-filesystem",
            ui_dir: Some("modules/ssh-filesystem/ui"),
            is_example: false,
            privileged: false,
            tauri_feature: true,
            terminal: false,
            files: true,
            tunnels: false,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_ssh_tunnel::SshTunnel.manifest(),
            crate_name: "ossiframe-mod-ssh-tunnel",
            type_path: "ossiframe_mod_ssh_tunnel::SshTunnel",
            crate_dir: "modules/ssh-tunnel",
            ui_dir: Some("modules/ssh-tunnel/ui"),
            is_example: false,
            privileged: false,
            tauri_feature: true,
            terminal: false,
            files: false,
            tunnels: true,
            app_deploy: false,
            local: false,
        },
        CatalogEntry {
            manifest: ossiframe_mod_app_deploy::AppDeploy.manifest(),
            crate_name: "ossiframe-mod-app-deploy",
            type_path: "ossiframe_mod_app_deploy::AppDeploy",
            crate_dir: "modules/app-deploy",
            ui_dir: Some("modules/app-deploy/ui"),
            is_example: false,
            // Root use comes through its `ubuntu-provisioning` dependency,
            // which `--enable-provisioning` gates.
            privileged: false,
            tauri_feature: true,
            terminal: false,
            files: false,
            tunnels: false,
            app_deploy: true,
            local: false,
        },
    ]
}

/// A selected module in resolved (dependencies first) order.
#[derive(Debug, Clone)]
pub struct ResolvedModule {
    pub entry: CatalogEntry,
    /// Valid TypeScript identifier for the UI import.
    pub ui_alias: String,
}

impl ResolvedModule {
    pub fn id(&self) -> &ModuleId {
        &self.entry.manifest.id
    }
}

/// Composition presets: module lists only. A preset never enables an
/// opt-in flag; the modules it includes still need their flags.
pub const PRESETS: &[(&str, &str, &[&str])] = &[
    ("minimal", "No modules (the default)", &[]),
    ("monitor", "Live metrics", &["linux-monitoring"]),
    (
        "observe",
        "Inventory, metrics and logs",
        &["linux-inventory", "linux-monitoring", "linux-logs"],
    ),
    (
        "audit",
        "observe plus the read-only security audit",
        &[
            "linux-inventory",
            "linux-monitoring",
            "linux-logs",
            "linux-audit",
        ],
    ),
    (
        "connect",
        "Terminal, files and tunnels (each needs its --enable-* flag)",
        &["ssh-terminal", "ssh-filesystem", "ssh-tunnel"],
    ),
    (
        "operator",
        "observe plus connect (each opt-in needs its flag)",
        &[
            "linux-inventory",
            "linux-monitoring",
            "linux-logs",
            "ssh-terminal",
            "ssh-filesystem",
            "ssh-tunnel",
        ],
    ),
];
/// The module ids of a preset.
pub fn preset(name: &str) -> Result<Vec<ModuleId>, PlanError> {
    let (_, _, ids) = PRESETS.iter().find(|(n, _, _)| *n == name).ok_or_else(|| {
        let names: Vec<&str> = PRESETS.iter().map(|(n, _, _)| *n).collect();
        PlanError::Modules(format!(
            "unknown preset '{name}' (known: {})",
            names.join(", ")
        ))
    })?;
    ids.iter()
        .map(|i| ModuleId::parse(i).map_err(|e| PlanError::Modules(e.to_string())))
        .collect()
}
/// A developer-owned module in a generated project, as recorded in
/// `ossiframe.json`. Validated by `record.rs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalModule {
    pub id: ModuleId,
    pub crate_name: String,
    pub type_path: String,
    pub ui: bool,
}
/// A catalog entry for a local module. Strings are leaked: the CLI is a
/// short-lived process and handles a few local modules at most.
pub fn local_entry(m: &LocalModule) -> CatalogEntry {
    let leak = |s: &str| -> &'static str { Box::leak(s.to_owned().into_boxed_str()) };
    CatalogEntry {
        manifest: ModuleManifest {
            id: m.id.clone(),
            name: m.id.as_str().to_owned(),
            version: "0.1.0".to_owned(),
            description: "Local module".to_owned(),
            dependencies: Vec::new(),
        },
        crate_name: leak(&m.crate_name),
        type_path: leak(&m.type_path),
        crate_dir: "",
        ui_dir: if m.ui { Some("") } else { None },
        is_example: true,
        privileged: false,
        tauri_feature: false,
        terminal: false,
        files: false,
        tunnels: false,
        app_deploy: false,
        local: true,
    }
}
/// [`resolve_modules`] over the catalog plus the project's local modules.
/// Local modules are always included; they cannot be requested by id.
pub fn resolve_with_local(
    requested: &[ModuleId],
    with_example: bool,
    local: &[LocalModule],
) -> Result<Vec<ResolvedModule>, PlanError> {
    let mut cat = catalog();
    cat.extend(local.iter().map(local_entry));
    let mut wanted: Vec<ModuleId> = Vec::new();
    for id in requested {
        if cat.iter().any(|e| &e.manifest.id == id && e.is_example) {
            return Err(PlanError::Modules(format!(
                "'{id}' is an example or local module and cannot be selected with --modules"
            )));
        }
        wanted.push(id.clone());
    }
    if with_example {
        wanted.extend(
            cat.iter()
                .filter(|e| e.is_example && !e.local)
                .map(|e| e.manifest.id.clone()),
        );
    }
    wanted.extend(local.iter().map(|m| m.id.clone()));
    let manifests: Vec<ModuleManifest> = cat.iter().map(|e| e.manifest.clone()).collect();
    let order = RegistryBuilder::resolve_selection(&manifests, &wanted)
        .map_err(|e: RegistryError| PlanError::Modules(e.to_string()))?;
    Ok(order
        .iter()
        .filter_map(|id| cat.iter().find(|e| &e.manifest.id == id))
        .map(|e| ResolvedModule {
            ui_alias: format!("ui_{}", e.manifest.id.as_str().replace('-', "_")),
            entry: e.clone(),
        })
        .collect())
}
/// Selects the requested modules (plus `ports` for the example flag) and their
/// required dependencies. No selection means no modules. Unknown ids,
/// unknown dependencies and cycles fail here, before anything is written.
pub fn resolve_modules(
    catalog: &[CatalogEntry],
    requested: &[ModuleId],
    with_example: bool,
) -> Result<Vec<ResolvedModule>, PlanError> {
    let mut wanted: Vec<ModuleId> = Vec::new();
    for id in requested {
        match catalog.iter().find(|e| &e.manifest.id == id) {
            Some(e) if e.is_example => {
                return Err(PlanError::Modules(format!(
                    "'{id}' is an example module; use --with-example-module"
                )));
            }
            _ => wanted.push(id.clone()),
        }
    }
    if with_example {
        wanted.extend(
            catalog
                .iter()
                .filter(|e| e.is_example)
                .map(|e| e.manifest.id.clone()),
        );
    }
    let manifests: Vec<ModuleManifest> = catalog.iter().map(|e| e.manifest.clone()).collect();
    let order = RegistryBuilder::resolve_selection(&manifests, &wanted)
        .map_err(|e: RegistryError| PlanError::Modules(e.to_string()))?;
    Ok(order
        .iter()
        .filter_map(|id| catalog.iter().find(|e| &e.manifest.id == id))
        .map(|e| ResolvedModule {
            ui_alias: format!("ui_{}", e.manifest.id.as_str().replace('-', "_")),
            entry: e.clone(),
        })
        .collect())
}

/// The generated app may run root commands only when the user opted in.
/// Checked on the resolved list, so a privileged module pulled in as a
/// dependency is covered too. The flag without such a module is also refused,
/// so it never silently does nothing.
pub fn check_privileged(
    modules: &[ResolvedModule],
    enable_provisioning: bool,
) -> Result<(), PlanError> {
    let privileged: Vec<&str> = modules
        .iter()
        .filter(|m| m.entry.privileged)
        .map(|m| m.id().as_str())
        .collect();
    if !privileged.is_empty() && !enable_provisioning {
        return Err(PlanError::Modules(format!(
            "'{}' runs commands as root on servers and is off by default; pass --enable-provisioning to generate an app that includes it",
            privileged.join("', '")
        )));
    }
    if privileged.is_empty() && enable_provisioning {
        return Err(PlanError::Modules(
            "--enable-provisioning needs --modules ubuntu-provisioning".to_owned(),
        ));
    }
    Ok(())
}

/// The generated app may open interactive shells only when the user opted in
/// (ADR-0008). Same shape as [`check_privileged`]: the module without the flag
/// is refused, and the flag without the module is refused.
pub fn check_terminal(modules: &[ResolvedModule], enable_terminal: bool) -> Result<(), PlanError> {
    let has = modules.iter().any(|m| m.entry.terminal);
    if has && !enable_terminal {
        return Err(PlanError::Modules(
            "'ssh-terminal' opens an interactive shell on servers and is off by default; pass --enable-terminal to generate an app that includes it"
                .to_owned(),
        ));
    }
    if !has && enable_terminal {
        return Err(PlanError::Modules(
            "--enable-terminal needs --modules ssh-terminal".to_owned(),
        ));
    }
    Ok(())
}
/// The generated app may browse and transfer files only when the user opted in
/// (ADR-0009). `--enable-files` and the module need each other; the write
/// commands need `--enable-file-write`, which needs `--enable-files`.
pub fn check_files(
    modules: &[ResolvedModule],
    enable_files: bool,
    enable_file_write: bool,
) -> Result<(), PlanError> {
    let has = modules.iter().any(|m| m.entry.files);
    if has && !enable_files {
        return Err(PlanError::Modules(
            "'ssh-filesystem' browses and transfers files on servers and is off by default; pass --enable-files to generate an app that includes it"
                .to_owned(),
        ));
    }
    if !has && enable_files {
        return Err(PlanError::Modules(
            "--enable-files needs --modules ssh-filesystem".to_owned(),
        ));
    }
    if enable_file_write && !enable_files {
        return Err(PlanError::Modules(
            "--enable-file-write needs --enable-files".to_owned(),
        ));
    }
    Ok(())
}
/// The generated app may forward local TCP ports only when the user opted in
/// (ADR-0010). `--enable-tunnels` and the module need each other.
/// Application deployment adds Git access with deploy keys, environment
/// secrets and site removal: its own opt-in, on top of `--enable-provisioning`
/// (required through its `ubuntu-provisioning` dependency). The flag without
/// the module is refused too.
pub fn check_app_deploy(
    modules: &[ResolvedModule],
    enable_app_deploy: bool,
) -> Result<(), PlanError> {
    let has = modules.iter().any(|m| m.entry.app_deploy);
    if has && !enable_app_deploy {
        return Err(PlanError::Modules(
            "'app-deploy' creates, deploys and removes applications on servers and is off by default; pass --enable-app-deploy (with --enable-provisioning) to generate an app that includes it".to_owned(),
        ));
    }
    if !has && enable_app_deploy {
        return Err(PlanError::Modules(
            "--enable-app-deploy needs --modules app-deploy".to_owned(),
        ));
    }
    Ok(())
}
pub fn check_tunnels(modules: &[ResolvedModule], enable_tunnels: bool) -> Result<(), PlanError> {
    let has = modules.iter().any(|m| m.entry.tunnels);
    if has && !enable_tunnels {
        return Err(PlanError::Modules(
            "'ssh-tunnel' forwards local TCP ports over SSH and is off by default; pass --enable-tunnels to generate an app that includes it"
                .to_owned(),
        ));
    }
    if !has && enable_tunnels {
        return Err(PlanError::Modules(
            "--enable-tunnels needs --modules ssh-tunnel".to_owned(),
        ));
    }
    Ok(())
}
/// Where the generated app gets Ossiframe crates from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OssiframeSource {
    /// Exact public git commit.
    Git { rev: String },
    /// Plain path dependencies on a local checkout (testing only).
    Local { root: PathBuf },
}

/// Read-only git queries about the Ossiframe checkout.
pub trait GitProbe {
    fn head(&self) -> Result<String, String>;
    /// Output of `git status --porcelain`; empty means a clean tree.
    fn status(&self) -> Result<String, String>;
}

/// Runs `git` (fixed argv, no shell, no network) in the repository root.
pub struct RepoGit(pub PathBuf);

impl RepoGit {
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.0)
            .args(args)
            .output()
            .map_err(|e| format!("could not run git: {e}"))?;
        if !out.status.success() {
            return Err(format!("git {} failed", args.join(" ")));
        }
        String::from_utf8(out.stdout).map_err(|_| "git printed non-UTF-8 output".to_owned())
    }
}

impl GitProbe for RepoGit {
    fn head(&self) -> Result<String, String> {
        Ok(self.run(&["rev-parse", "HEAD"])?.trim().to_owned())
    }
    fn status(&self) -> Result<String, String> {
        self.run(&["status", "--porcelain"])
    }
}

/// `--ossiframe-local` needs `<path>/crates/ossiframe-core/Cargo.toml`. The
/// path is canonicalized and must be valid UTF-8 without control characters.
pub fn local_source(path: &Path) -> Result<OssiframeSource, PlanError> {
    let bad = |why: &str| PlanError::Source(format!("--ossiframe-local: {why}"));
    let root = path
        .canonicalize()
        .map_err(|_| bad("path does not exist"))?;
    if !root.join("crates/ossiframe-core/Cargo.toml").is_file() {
        return Err(bad("crates/ossiframe-core/Cargo.toml not found there"));
    }
    match root.to_str() {
        Some(s) if !s.chars().any(char::is_control) => Ok(OssiframeSource::Local { root }),
        _ => Err(bad("path must be UTF-8 without control characters")),
    }
}

/// Picks the source. `--ossiframe-local` wins over git; `--rev` skips git
/// entirely; otherwise the pin is HEAD of a clean tree.
pub fn pick_source(
    rev: Option<&str>,
    local: Option<&Path>,
    git: &dyn GitProbe,
) -> Result<OssiframeSource, PlanError> {
    if let Some(p) = local {
        return local_source(p);
    }
    if let Some(r) = rev {
        return Ok(OssiframeSource::Git { rev: r.to_owned() });
    }
    let head = git.head().map_err(|e| {
        PlanError::Source(format!(
            "cannot determine the Ossiframe revision ({e}); pass --rev <40-hex commit>"
        ))
    })?;
    let status = git.status().map_err(|e| {
        PlanError::Source(format!(
            "cannot check the working tree ({e}); pass --rev <40-hex commit>"
        ))
    })?;
    if !status.trim().is_empty() {
        return Err(PlanError::Source(
            "the Ossiframe working tree has uncommitted changes; commit them, or pass --rev or --ossiframe-local"
                .to_owned(),
        ));
    }
    crate::validate::parse_rev(head.trim())
        .map(|rev| OssiframeSource::Git { rev })
        .map_err(|e| PlanError::Source(format!("git printed an unexpected HEAD: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> ModuleId {
        ModuleId::parse(s).unwrap()
    }
    fn entry(name: &str, deps: &[&str], example: bool) -> CatalogEntry {
        CatalogEntry {
            manifest: ModuleManifest {
                id: id(name),
                name: name.to_owned(),
                version: "0.1.0".to_owned(),
                description: String::new(),
                dependencies: deps.iter().map(|d| id(d)).collect(),
            },
            crate_name: "x",
            type_path: "x::X",
            crate_dir: "x",
            ui_dir: None,
            is_example: example,
            privileged: false,
            tauri_feature: false,
            terminal: false,
            files: false,
            tunnels: false,
            app_deploy: false,
            local: false,
        }
    }
    fn ids(v: &[ResolvedModule]) -> Vec<&str> {
        v.iter().map(|m| m.id().as_str()).collect()
    }

    #[test]
    fn zero_modules_is_valid() {
        assert!(resolve_modules(&catalog(), &[], false).unwrap().is_empty());
    }

    #[test]
    fn real_catalog_selection() {
        let m = resolve_modules(&catalog(), &[id("linux-inventory")], true).unwrap();
        assert_eq!(ids(&m), ["linux-inventory", "ports"]);
        assert_eq!(m[0].ui_alias, "ui_linux_inventory");
        let m = resolve_modules(&catalog(), &[], true).unwrap();
        assert_eq!(ids(&m), ["ports"]);
    }

    #[test]
    fn linux_audit_resolves_with_its_dependency_in_order() {
        let m = resolve_modules(&catalog(), &[id("linux-audit")], false).unwrap();
        assert_eq!(ids(&m), ["linux-inventory", "linux-audit"]);
        assert_eq!(m[1].entry.ui_dir, Some("modules/linux-audit/ui"));
        assert!(m[1].entry.tauri_feature, "report commands");
    }
    #[test]
    fn app_deploy_needs_both_flags_and_each_flag_needs_its_module() {
        let m = resolve_modules(&catalog(), &[id("app-deploy")], false).unwrap();
        assert_eq!(
            ids(&m),
            ["linux-inventory", "ubuntu-provisioning", "app-deploy"]
        );
        assert!(
            check_privileged(&m, false)
                .unwrap_err()
                .to_string()
                .contains("--enable-provisioning")
        );
        assert!(
            check_app_deploy(&m, false)
                .unwrap_err()
                .to_string()
                .contains("--enable-app-deploy")
        );
        check_privileged(&m, true).unwrap();
        check_app_deploy(&m, true).unwrap();
        let none = resolve_modules(&catalog(), &[id("ubuntu-provisioning")], false).unwrap();
        assert!(
            check_app_deploy(&none, true)
                .unwrap_err()
                .to_string()
                .contains("--modules app-deploy")
        );
        assert!(
            PRESETS
                .iter()
                .all(|(_, _, ids)| !ids.contains(&"app-deploy")),
            "no preset includes app-deploy"
        );
    }

    #[test]
    fn ai_assistant_resolves_with_inventory_and_needs_no_provisioning_flag() {
        let m = resolve_modules(&catalog(), &[id("ai-assistant")], false).unwrap();
        assert_eq!(ids(&m), ["linux-inventory", "ai-assistant"]);
        assert_eq!(m[1].ui_alias, "ui_ai_assistant");
        assert_eq!(m[1].entry.crate_dir, "modules/ai-assistant");
        assert_eq!(m[1].entry.ui_dir, Some("modules/ai-assistant/ui"));
        assert!(m[1].entry.tauri_feature && !m[0].entry.tauri_feature);
        assert!(check_privileged(&m, false).is_ok());
        // With linux-audit too: both resolve, inventory only once, dependencies first.
        let m =
            resolve_modules(&catalog(), &[id("ai-assistant"), id("linux-audit")], false).unwrap();
        assert_eq!(ids(&m), ["linux-inventory", "ai-assistant", "linux-audit"]);
    }
    #[test]
    fn privileged_module_needs_the_flag_and_the_flag_needs_the_module() {
        let m = resolve_modules(&catalog(), &[id("ubuntu-provisioning")], false).unwrap();
        assert_eq!(ids(&m), ["linux-inventory", "ubuntu-provisioning"]);
        let e = check_privileged(&m, false).unwrap_err().to_string();
        assert!(e.contains("--enable-provisioning"), "{e}");
        assert!(check_privileged(&m, true).is_ok());
        let plain = resolve_modules(&catalog(), &[id("linux-inventory")], false).unwrap();
        assert!(check_privileged(&plain, false).is_ok());
        assert!(check_privileged(&plain, true).is_err());
    }

    #[test]
    fn monitoring_and_logs_resolve_and_need_no_flag() {
        let m = resolve_modules(&catalog(), &[id("linux-monitoring")], false).unwrap();
        assert_eq!(ids(&m), ["linux-monitoring"]);
        assert_eq!(m[0].ui_alias, "ui_linux_monitoring");
        assert!(check_privileged(&m, false).is_ok() && check_terminal(&m, false).is_ok());
        let m = resolve_modules(&catalog(), &[id("linux-logs")], false).unwrap();
        // linux-logs reuses linux-inventory's parsers, so it pulls it in, first.
        assert_eq!(ids(&m), ["linux-inventory", "linux-logs"]);
        assert!(m[1].entry.tauri_feature && !m[1].entry.terminal);
        assert_eq!(m[1].entry.ui_dir, Some("modules/linux-logs/ui"));
        assert!(check_privileged(&m, false).is_ok() && check_terminal(&m, false).is_ok());
    }
    #[test]
    fn tunnel_module_and_flag_need_each_other() {
        let m = resolve_modules(&catalog(), &[id("ssh-tunnel")], false).unwrap();
        assert_eq!(ids(&m), ["ssh-tunnel"]);
        assert_eq!(m[0].ui_alias, "ui_ssh_tunnel");
        let e = check_tunnels(&m, false).unwrap_err().to_string();
        assert!(e.contains("--enable-tunnels"), "{e}");
        assert!(check_tunnels(&m, true).is_ok());
        let plain = resolve_modules(&catalog(), &[id("linux-inventory")], false).unwrap();
        assert!(check_tunnels(&plain, false).is_ok());
        let e = check_tunnels(&plain, true).unwrap_err().to_string();
        assert!(e.contains("--modules ssh-tunnel"), "{e}");
    }
    #[test]
    fn files_module_needs_its_flag_and_write_needs_files() {
        let m = resolve_modules(&catalog(), &[id("ssh-filesystem")], false).unwrap();
        assert_eq!(ids(&m), ["ssh-filesystem"]);
        assert_eq!(m[0].ui_alias, "ui_ssh_filesystem");
        let e = check_files(&m, false, false).unwrap_err().to_string();
        assert!(e.contains("--enable-files"), "{e}");
        assert!(check_files(&m, true, false).is_ok());
        assert!(check_files(&m, true, true).is_ok());
        let e = check_files(&m, false, true).unwrap_err().to_string();
        assert!(e.contains("--enable-files"), "{e}");
        let plain = resolve_modules(&catalog(), &[id("linux-inventory")], false).unwrap();
        assert!(check_files(&plain, false, false).is_ok());
        let e = check_files(&plain, true, false).unwrap_err().to_string();
        assert!(e.contains("--modules ssh-filesystem"), "{e}");
        let e = check_files(&plain, false, true).unwrap_err().to_string();
        assert!(
            e.contains("--enable-file-write needs --enable-files"),
            "{e}"
        );
        let e = check_files(&plain, true, true).unwrap_err().to_string();
        assert!(e.contains("--modules ssh-filesystem"), "{e}");
    }
    #[test]
    fn terminal_module_needs_the_flag_and_the_flag_needs_the_module() {
        let m = resolve_modules(&catalog(), &[id("ssh-terminal")], false).unwrap();
        assert_eq!(ids(&m), ["ssh-terminal"]);
        assert_eq!(m[0].ui_alias, "ui_ssh_terminal");
        let e = check_terminal(&m, false).unwrap_err().to_string();
        assert!(e.contains("--enable-terminal"), "{e}");
        assert!(check_terminal(&m, true).is_ok());
        // The terminal flag does not satisfy the provisioning flag, nor the reverse.
        assert!(check_privileged(&m, true).is_err());
        let plain = resolve_modules(&catalog(), &[id("linux-inventory")], false).unwrap();
        assert!(check_terminal(&plain, false).is_ok());
        let e = check_terminal(&plain, true).unwrap_err().to_string();
        assert!(e.contains("--modules ssh-terminal"), "{e}");
        let prov = resolve_modules(&catalog(), &[id("ubuntu-provisioning")], false).unwrap();
        assert!(check_terminal(&prov, false).is_ok());
        assert!(check_privileged(&prov, true).is_ok());
    }
    #[test]
    fn unknown_module_and_example_without_flag_are_rejected() {
        assert!(resolve_modules(&catalog(), &[id("nope")], false).is_err());
        let e = resolve_modules(&catalog(), &[id("ports")], false).unwrap_err();
        assert!(e.to_string().contains("--with-example-module"));
    }

    #[test]
    fn required_dependencies_are_included_and_unrelated_are_not() {
        let c = [
            entry("a", &["b"], false),
            entry("b", &[], false),
            entry("c", &[], false),
        ];
        let m = resolve_modules(&c, &[id("a")], false).unwrap();
        assert_eq!(ids(&m), ["b", "a"]);
    }

    #[test]
    fn unknown_dependency_and_cycle_are_rejected() {
        let c = [entry("a", &["ghost"], false)];
        assert!(resolve_modules(&c, &[id("a")], false).is_err());
        let c = [entry("a", &["b"], false), entry("b", &["a"], false)];
        let e = resolve_modules(&c, &[id("a")], false).unwrap_err();
        assert!(e.to_string().contains("cycle"), "{e}");
    }

    struct Fake(Result<String, String>, Result<String, String>);
    impl GitProbe for Fake {
        fn head(&self) -> Result<String, String> {
            self.0.clone()
        }
        fn status(&self) -> Result<String, String> {
            self.1.clone()
        }
    }
    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn clean_tree_pins_head() {
        let g = Fake(Ok(format!("{SHA}\n")), Ok(String::new()));
        assert_eq!(
            pick_source(None, None, &g).unwrap(),
            OssiframeSource::Git { rev: SHA.into() }
        );
    }

    #[test]
    fn dirty_tree_is_refused_unless_rev_or_local_given() {
        let g = Fake(Ok(SHA.into()), Ok(" M crates/x.rs\n".into()));
        assert!(pick_source(None, None, &g).is_err());
        let other = "f".repeat(40);
        assert_eq!(
            pick_source(Some(&other), None, &g).unwrap(),
            OssiframeSource::Git { rev: other }
        );
    }

    #[test]
    fn git_failure_asks_for_rev() {
        let g = Fake(Err("no git".into()), Ok(String::new()));
        let e = pick_source(None, None, &g).unwrap_err();
        assert!(e.to_string().contains("--rev"));
    }

    #[test]
    fn local_path_must_be_a_checkout() {
        let g = Fake(Err("unused".into()), Err("unused".into()));
        assert!(pick_source(None, Some(Path::new("/definitely/not/here")), &g).is_err());
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(matches!(
            pick_source(None, Some(&root), &g).unwrap(),
            OssiframeSource::Local { .. }
        ));
    }
}
