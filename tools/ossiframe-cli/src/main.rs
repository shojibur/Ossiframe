//! Repository-local project generator for Ossiframe apps.
//!
//! `new` validates inputs, resolves modules and the Ossiframe source, renders
//! the starter template into a temporary sibling directory, writes the
//! project record `ossiframe.json` and moves it into place. `add`, `remove`
//! and `new-module` change a generated project through its record (see
//! `project.rs`); `recover` finishes or discards an interrupted change.
mod interactive;
mod plan;
mod project;
mod record;
mod render;
mod validate;
mod write;
use clap::{Args, Parser, Subcommand};
use ossiframe_core::ModuleId;
use std::path::PathBuf;
use std::process::ExitCode;
use validate::{AppIdentifier, InputError, ProductName};
#[derive(Parser)]
#[command(name = "ossiframe-cli", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Generate a new Ossiframe app in <DIR> (absent or empty directory).
    New(NewArgs),
    /// List the modules and presets.
    List {
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Add catalog modules to a generated project.
    Add(ChangeArgs),
    /// Remove modules from a generated project (local modules are only unregistered).
    Remove(ChangeArgs),
    /// Create a local module in a generated project and register it.
    NewModule(NewModuleArgs),
    /// Finish or discard an interrupted add, remove or new-module.
    Recover {
        project: PathBuf,
        /// Remove a leftover lock. Only when no ossiframe-cli runs on this project.
        #[arg(long)]
        release_lock: bool,
    },
}
#[derive(Args, Clone, Debug, Default)]
struct OptInArgs {
    /// Allow modules that run commands as root on servers (`ubuntu-provisioning`).
    #[arg(long)]
    enable_provisioning: bool,
    /// Allow modules that open an interactive shell on servers (`ssh-terminal`).
    #[arg(long)]
    enable_terminal: bool,
    /// Allow modules that browse and transfer files over SFTP (`ssh-filesystem`).
    #[arg(long)]
    enable_files: bool,
    /// Allow modules that forward local TCP ports over SSH (`ssh-tunnel`).
    #[arg(long)]
    enable_tunnels: bool,
    /// Also generate the file write commands (upload, new folder, rename, delete). Needs --enable-files.
    #[arg(long)]
    enable_file_write: bool,
    /// Allow the application deployment module (`app-deploy`). Needs --enable-provisioning too.
    #[arg(long)]
    enable_app_deploy: bool,
}
impl OptInArgs {
    fn opt_ins(&self) -> record::OptIns {
        record::OptIns {
            provisioning: self.enable_provisioning,
            terminal: self.enable_terminal,
            files: self.enable_files,
            file_write: self.enable_file_write,
            tunnels: self.enable_tunnels,
            app_deploy: self.enable_app_deploy,
        }
    }
}
#[derive(Args, Clone, Debug, Default)]
struct NewArgs {
    /// Target directory. Must be absent or empty.
    dir: Option<PathBuf>,
    /// Product name, for example "Acme Ops".
    #[arg(long)]
    name: Option<String>,
    /// Reverse-DNS app identifier, for example dev.example.acme.
    #[arg(long)]
    identifier: Option<String>,
    /// A module preset (see `list`). It never enables an opt-in flag.
    #[arg(long)]
    preset: Option<String>,
    /// Optional modules to include (comma separated), added to the preset.
    #[arg(long, value_delimiter = ',')]
    modules: Vec<String>,
    /// Include the example `ports` module as a local module crate.
    #[arg(long)]
    with_example_module: bool,
    /// Ossiframe commit to pin (40-hex). Defaults to the local HEAD.
    #[arg(long, conflicts_with = "ossiframe_local")]
    rev: Option<String>,
    /// Use plain `path` dependencies on a local Ossiframe checkout (testing only).
    #[arg(long, value_name = "PATH")]
    ossiframe_local: Option<PathBuf>,
    #[command(flatten)]
    opt_in: OptInArgs,
    /// Allow identifiers under dev.ossiframe.*.
    #[arg(long)]
    allow_ossiframe_namespace: bool,
    /// Ask for every input in the terminal.
    #[arg(long)]
    interactive: bool,
    /// Show what would be generated; write nothing.
    #[arg(long)]
    dry_run: bool,
}
#[derive(Args)]
struct ChangeArgs {
    /// The generated project (the folder with ossiframe.json).
    project: PathBuf,
    /// Module ids.
    #[arg(required = true, value_delimiter = ',')]
    modules: Vec<String>,
    #[command(flatten)]
    opt_in: OptInArgs,
    /// A managed file you merged by hand after a conflict (repeatable).
    #[arg(long, value_name = "PATH")]
    accept_merged: Vec<String>,
    /// Show what would change; write nothing.
    #[arg(long)]
    dry_run: bool,
}
#[derive(Args)]
struct NewModuleArgs {
    project: PathBuf,
    /// Module id, for example acme-disk.
    #[arg(long)]
    id: String,
    /// Display name. Defaults to the id.
    #[arg(long)]
    name: Option<String>,
    /// Show what would change; write nothing.
    #[arg(long)]
    dry_run: bool,
}
/// Validated inputs of `new`. Nothing here has touched the file system yet,
/// except the read-only check of the target directory.
#[derive(Debug)]
struct NewRequest {
    dir: PathBuf,
    name: ProductName,
    identifier: AppIdentifier,
    modules: Vec<ModuleId>,
    with_example_module: bool,
    opt_ins: record::OptIns,
    rev: Option<String>,
    ossiframe_local: Option<PathBuf>,
    dry_run: bool,
}
fn missing(what: &'static str) -> InputError {
    InputError::new(what, "is required (or use --interactive)")
}
fn validate_new(a: NewArgs) -> Result<NewRequest, InputError> {
    let name = ProductName::parse(a.name.as_deref().ok_or_else(|| missing("--name"))?)?;
    name.package_name()?;
    name.lib_name()?;
    let identifier = AppIdentifier::parse(
        a.identifier
            .as_deref()
            .ok_or_else(|| missing("--identifier"))?,
        a.allow_ossiframe_namespace,
    )?;
    let mut modules = match &a.preset {
        Some(p) => plan::preset(p).map_err(|e| InputError::new("--preset", &e.to_string()))?,
        None => Vec::new(),
    };
    for id in validate::parse_modules(&a.modules)? {
        if !modules.contains(&id) {
            modules.push(id);
        }
    }
    let rev = a.rev.as_deref().map(validate::parse_rev).transpose()?;
    let dir = validate::check_target_dir(&a.dir.ok_or_else(|| missing("<DIR>"))?)?;
    Ok(NewRequest {
        dir,
        name,
        identifier,
        modules,
        with_example_module: a.with_example_module,
        opt_ins: a.opt_in.opt_ins(),
        rev,
        ossiframe_local: a.ossiframe_local,
        dry_run: a.dry_run,
    })
}
fn repo_root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn next_steps(dir: &std::path::Path, source: &plan::OssiframeSource) -> String {
    let mut s = format!(
        "Generated {}\n\nNext:\n  cd {}\n  pnpm install\n  pnpm tauri dev\n",
        dir.display(),
        shell_quote(&dir.to_string_lossy())
    );
    match source {
        plan::OssiframeSource::Local { .. } => s.push_str(
            "\nWarning: generated with --ossiframe-local (Local_Mode). Cargo.toml has path\ndependencies into your checkout: local testing only, remove before sharing.\n",
        ),
        plan::OssiframeSource::Git { rev } => s.push_str(&format!(
            "\nOssiframe is pinned to {rev}. Standalone builds need that commit to be\npublished at {}.\n",
            plan::GIT_URL
        )),
    }
    s
}
/// Single-quotes a path for display in a copy-paste command.
fn shell_quote(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-~".contains(c))
    {
        s.to_owned()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}
/// The record of a new project (managed hashes are filled in by `generate`).
fn new_record(req: &NewRequest) -> Result<record::Record, String> {
    let repo = repo_root();
    let source = plan::pick_source(
        req.rev.as_deref(),
        req.ossiframe_local.as_deref(),
        &plan::RepoGit(repo),
    )
    .map_err(|e| e.to_string())?;
    Ok(record::Record {
        schema: record::SCHEMA,
        generator: env!("CARGO_PKG_VERSION").to_owned(),
        name: req.name.as_str().to_owned(),
        identifier: req.identifier.as_str().to_owned(),
        source: match source {
            plan::OssiframeSource::Git { rev } => record::SourceRecord::Git { rev },
            plan::OssiframeSource::Local { root } => record::SourceRecord::Local {
                path: root.to_string_lossy().into_owned(),
            },
        },
        modules: req.modules.iter().map(|m| m.to_string()).collect(),
        example_module: req.with_example_module,
        local_modules: Vec::new(),
        opt_ins: req.opt_ins,
        managed: Default::default(),
    })
}
fn run_new(req: NewRequest) -> Result<String, String> {
    let rec = new_record(&req)?;
    let checked = rec.check().map_err(|e| e.to_string())?;
    let (modules, tokens) = project::prepare(&rec, &checked)?;
    if req.dry_run {
        let mut s = format!(
            "Dry run: nothing was written.\nWould generate {}\nModules (dependencies included):\n",
            req.dir.display()
        );
        if modules.is_empty() {
            s.push_str("  none\n");
        }
        for m in &modules {
            s.push_str(&format!("  {}\n", m.id()));
        }
        return Ok(s);
    }
    let job = write::Job {
        repo_root: &repo_root(),
        target: &req.dir,
        source: &checked.source,
        modules: &modules,
        tokens: &tokens,
        record: Some(&rec),
    };
    write::generate(&job).map_err(|e| e.to_string())?;
    Ok(next_steps(&req.dir, &checked.source))
}
fn opt_in_flag(e: &plan::CatalogEntry) -> Option<&'static str> {
    if e.privileged {
        Some("--enable-provisioning")
    } else if e.terminal {
        Some("--enable-terminal")
    } else if e.files {
        Some("--enable-files")
    } else if e.tunnels {
        Some("--enable-tunnels")
    } else if e.app_deploy {
        Some("--enable-app-deploy (with --enable-provisioning)")
    } else {
        None
    }
}
fn capability(e: &plan::CatalogEntry) -> &'static str {
    match e.manifest.id.as_str() {
        _ if e.privileged => "runs commands as root through sudo -n",
        _ if e.terminal => "interactive shell on servers",
        _ if e.files => {
            "SFTP browsing and transfers as the SSH user (writes only with --enable-file-write)"
        }
        _ if e.tunnels => "local TCP port forwarding, 127.0.0.1 listeners (not read-only)",
        _ if e.app_deploy => {
            "creates, deploys, rolls back and removes applications through approved plans (root through sudo -n)"
        }
        "ai-assistant" => "sends minimized server data to an AI provider you configure",
        "linux-logs" => "read-only log reads; export through a save dialog",
        _ => "read-only commands as the SSH user",
    }
}
fn list(json: bool) -> String {
    let cat = plan::catalog();
    let items: Vec<serde_json::Value> = cat
        .iter()
        .map(|e| {
            serde_json::json!({
                "id": e.manifest.id.as_str(),
                "name": e.manifest.name,
                "description": e.manifest.description,
                "dependencies": e.manifest.dependencies.iter().map(|d| d.as_str()).collect::<Vec<_>>(),
                "optInFlag": opt_in_flag(e),
                "capability": capability(e),
                "commands": render::command_count(e.manifest.id.as_str(), e.privileged),
                "uiPage": e.ui_dir.is_some(),
                "example": e.is_example,
            })
        })
        .collect();
    let presets: Vec<serde_json::Value> = plan::PRESETS
        .iter()
        .map(|(n, d, ids)| serde_json::json!({ "name": n, "description": d, "modules": ids }))
        .collect();
    if json {
        return serde_json::to_string_pretty(
            &serde_json::json!({ "modules": items, "presets": presets }),
        )
        .expect("json");
    }
    let mut s = String::from("Modules:\n");
    for e in &cat {
        let deps: Vec<&str> = e.manifest.dependencies.iter().map(|d| d.as_str()).collect();
        s.push_str(&format!(
            "  {}  {}\n",
            e.manifest.id, e.manifest.description
        ));
        s.push_str(&format!("      can: {}\n", capability(e)));
        if !deps.is_empty() {
            s.push_str(&format!("      needs: {}\n", deps.join(", ")));
        }
        if let Some(f) = opt_in_flag(e) {
            s.push_str(&format!("      opt-in: {f}\n"));
        }
        if e.is_example {
            s.push_str("      example: use --with-example-module\n");
        }
        let n = render::command_count(e.manifest.id.as_str(), e.privileged);
        let extra = if e.files {
            format!(
                " (+{} with --enable-file-write)",
                render::FILES_WRITE_COMMAND_COUNT
            )
        } else {
            String::new()
        };
        s.push_str(&format!(
            "      commands: {n}{extra}; UI page: {}\n",
            if e.ui_dir.is_some() { "yes" } else { "no" }
        ));
    }
    s.push_str("\nPresets (module lists only; opt-in flags are never implied):\n");
    for (n, d, ids) in plan::PRESETS {
        let list = if ids.is_empty() {
            "none".to_owned()
        } else {
            ids.join(", ")
        };
        s.push_str(&format!("  {n}  {d}: {list}\n"));
    }
    s
}
fn change(args: ChangeArgs, add: bool) -> Result<String, String> {
    let ids = validate::parse_modules(&args.modules).map_err(|e| e.to_string())?;
    if !add && args.opt_in.opt_ins() != record::OptIns::default() {
        return Err(
            "remove takes no --enable-* flags; opt-ins are cleared when no module needs them"
                .into(),
        );
    }
    let c = if add {
        project::Change::Add {
            ids,
            flags: args.opt_in.opt_ins(),
        }
    } else {
        project::Change::Remove { ids }
    };
    project::change(
        &args.project,
        c,
        project::Options {
            dry_run: args.dry_run,
            accept_merged: args.accept_merged,
        },
        &plan::RepoGit(repo_root()),
    )
}
fn run(cli: Cli) -> Result<String, String> {
    match cli.command {
        Command::New(args) => {
            let args = if args.interactive {
                interactive::ask(args)?
            } else {
                args
            };
            run_new(validate_new(args).map_err(|e| e.to_string())?)
        }
        Command::List { json } => Ok(list(json)),
        Command::Add(a) => change(a, true),
        Command::Remove(a) => change(a, false),
        Command::NewModule(a) => {
            let id = ModuleId::parse(&a.id).map_err(|e| format!("--id: {e}"))?;
            let name = a.name.unwrap_or_else(|| a.id.clone());
            project::change(
                &a.project,
                project::Change::NewModule { id, name },
                project::Options {
                    dry_run: a.dry_run,
                    accept_merged: Vec::new(),
                },
                &plan::RepoGit(repo_root()),
            )
        }
        Command::Recover {
            project,
            release_lock,
        } => project::recover(&project, release_lock),
    }
}
fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("ossiframe-cli").chain(args.iter().copied()))
    }
    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }
    #[test]
    fn rev_and_local_are_mutually_exclusive() {
        let rev = "a".repeat(40);
        assert!(
            parse(&[
                "new",
                "d",
                "--name",
                "A",
                "--identifier",
                "a.b",
                "--rev",
                &rev,
                "--ossiframe-local",
                "/x"
            ])
            .is_err()
        );
    }
    #[test]
    fn zero_modules_is_valid_and_modules_split_on_comma() {
        let Command::New(a) = parse(&["new", "d", "--name", "A", "--identifier", "a.b"])
            .unwrap()
            .command
        else {
            panic!()
        };
        assert!(a.modules.is_empty());
        let Command::New(a) = parse(&[
            "new",
            "d",
            "--name",
            "A",
            "--identifier",
            "a.b",
            "--modules",
            "x,y",
        ])
        .unwrap()
        .command
        else {
            panic!()
        };
        assert_eq!(a.modules, ["x", "y"]);
    }
    fn args(d: &std::path::Path) -> NewArgs {
        NewArgs {
            dir: Some(d.to_path_buf()),
            name: Some("Acme Ops".into()),
            identifier: Some("dev.example.acme".into()),
            ..Default::default()
        }
    }
    #[test]
    fn validation_refuses_non_empty_dir() {
        let dir = std::env::temp_dir().join(format!("ossiframe-cli-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("f"), "x").unwrap();
        assert!(validate_new(args(&dir)).is_err());
        let fresh = dir.join("sub");
        let req = validate_new(args(&fresh)).unwrap();
        assert_eq!(req.name.package_name().unwrap(), "acme-ops");
        assert!(!fresh.exists(), "validation must not write");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn presets_add_modules_but_never_opt_ins() {
        let d = std::env::temp_dir().join(format!("ossiframe-cli-preset-{}", std::process::id()));
        for (preset, flag) in [
            ("connect", "--enable-terminal"),
            ("operator", "--enable-terminal"),
        ] {
            let mut a = args(&d);
            a.preset = Some(preset.into());
            a.ossiframe_local = Some(repo_root());
            let req = validate_new(a).unwrap();
            assert_eq!(req.opt_ins, record::OptIns::default(), "{preset}");
            let err = run_new(req).unwrap_err();
            assert!(err.contains(flag), "{preset}: {err}");
        }
        let mut a = args(&d);
        a.preset = Some("monitor".into());
        a.modules = vec!["linux-logs".into()];
        let req = validate_new(a).unwrap();
        let ids: Vec<&str> = req.modules.iter().map(|m| m.as_str()).collect();
        assert_eq!(ids, ["linux-monitoring", "linux-logs"]);
        let mut a = args(&d);
        a.preset = Some("everything".into());
        assert!(validate_new(a).is_err());
        assert!(!d.exists());
    }
    #[test]
    fn dry_run_new_writes_nothing() {
        let d = std::env::temp_dir().join(format!("ossiframe-cli-dry-new-{}", std::process::id()));
        let mut a = args(&d);
        a.preset = Some("audit".into());
        a.ossiframe_local = Some(repo_root());
        a.dry_run = true;
        let out = run_new(validate_new(a).unwrap()).unwrap();
        assert!(
            out.contains("linux-inventory") && out.contains("linux-audit"),
            "{out}"
        );
        assert!(!d.exists());
    }
    #[test]
    fn list_shows_dependencies_flags_and_presets() {
        let text = list(false);
        assert!(text.contains("linux-audit") && text.contains("needs: linux-inventory"));
        assert!(text.contains("opt-in: --enable-tunnels"));
        assert!(text.contains("connect") && text.contains("monitor"));
        let v: serde_json::Value = serde_json::from_str(&list(true)).unwrap();
        let tunnel = v["modules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == "ssh-tunnel")
            .unwrap();
        assert_eq!(tunnel["optInFlag"], "--enable-tunnels");
        assert_eq!(tunnel["commands"], 6);
        assert_eq!(v["presets"].as_array().unwrap().len(), plan::PRESETS.len());
    }
}
