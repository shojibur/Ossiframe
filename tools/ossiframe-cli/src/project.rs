//! Changes to an existing generated project: `add`, `remove`, `new-module`
//! and `recover`.
//!
//! A change renders the project's old selection and its new selection into
//! staging and touches only managed paths whose output differs. A path whose
//! project copy is neither the old nor the new output is a conflict: nothing
//! is written except a proposal `<file>.ossiframe-new`.
//!
//! Updates hold an exclusive lock, stage every file with a journal before
//! applying it, apply idempotent steps, and write `ossiframe.json` last.
//! `recover` finishes an update whose staging is complete, or discards one
//! that is not.
use crate::plan::{self, GitProbe, OssiframeSource, ResolvedModule};
use crate::record::{
    self, Checked, LocalModuleRecord, OptIns, RECORD_FILE, Record, RecordError, SECURITY_FILES,
    hash_file, hash_managed, hash_tree, safe_path,
};
use crate::render::{self, Tokens};
use crate::write::{self, Job};
use ossiframe_core::ModuleId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
pub const LOCK_FILE: &str = ".ossiframe.lock";
pub const STAGING_DIR: &str = ".ossiframe-staging";
const READY: &str = "READY";
const JOURNAL: &str = "journal.json";
pub const PROPOSAL_SUFFIX: &str = ".ossiframe-new";
type R<T> = Result<T, String>;
/// New developer-owned files: relative path and content.
type NewFiles = Vec<(String, Vec<u8>)>;
fn rec_err(e: RecordError) -> String {
    e.to_string()
}
fn io(p: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {}", p.display(), e.kind())
}
// ---- rendering a record ---------------------------------------------------------------
/// Resolves a record's selection, enforces the opt-in flags exactly as `new`
/// does, and builds the rendering tokens.
pub fn prepare(rec: &Record, c: &Checked) -> R<(Vec<ResolvedModule>, Tokens)> {
    let modules = plan::resolve_with_local(&c.modules, rec.example_module, &c.local)
        .map_err(|e| e.to_string())?;
    let o = rec.opt_ins;
    plan::check_privileged(&modules, o.provisioning).map_err(|e| e.to_string())?;
    plan::check_terminal(&modules, o.terminal).map_err(|e| e.to_string())?;
    plan::check_files(&modules, o.files, o.file_write).map_err(|e| e.to_string())?;
    plan::check_tunnels(&modules, o.tunnels).map_err(|e| e.to_string())?;
    let tokens = render::starter_tokens(
        c.name.as_str(),
        c.identifier.as_str(),
        &c.name.package_name().map_err(|e| e.to_string())?,
        &c.name.lib_name().map_err(|e| e.to_string())?,
        &c.source,
        &modules,
        o.file_write,
    );
    Ok((modules, tokens))
}
fn render_record(repo: &Path, rec: &Record, dir: &Path) -> R<()> {
    let c = rec.check().map_err(rec_err)?;
    let (modules, tokens) = prepare(rec, &c)?;
    let job = Job {
        repo_root: repo,
        target: dir,
        source: &c.source,
        modules: &modules,
        tokens: &tokens,
        record: None,
    };
    write::render_to(&job, dir).map_err(|e| e.to_string())
}
/// The CLI's templates must match the project's pinned Ossiframe: a clean
/// checkout at the recorded rev, or this checkout for Local_Mode.
pub fn check_checkout(source: &OssiframeSource, repo: &Path, git: &dyn GitProbe) -> R<()> {
    match source {
        OssiframeSource::Git { rev } => {
            let status = git
                .status()
                .map_err(|e| format!("cannot check the Ossiframe checkout: {e}"))?;
            if !status.trim().is_empty() {
                return Err("the Ossiframe checkout has uncommitted changes; commit or stash them, so the templates match the project's pinned revision".into());
            }
            let head = git
                .head()
                .map_err(|e| format!("cannot read the Ossiframe revision: {e}"))?;
            if &head != rev {
                return Err(format!(
                    "the project is pinned to {rev}, but this Ossiframe checkout is at {head}; check out {rev} first (changing the pin is not supported)"
                ));
            }
            Ok(())
        }
        OssiframeSource::Local { root } => {
            let a = root
                .canonicalize()
                .map_err(|_| "the project's local Ossiframe path no longer exists".to_owned())?;
            let b = repo.canonicalize().map_err(|e| e.to_string())?;
            if a != b {
                return Err(format!(
                    "the project uses the local Ossiframe at {}, not this checkout",
                    a.display()
                ));
            }
            Ok(())
        }
    }
}
// ---- security declarations -------------------------------------------------------------
/// What a security file declares, as comparable strings.
pub fn declarations(rel: &str, text: &str) -> R<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    match rel {
        "src-tauri/capabilities/main.json" => {
            let v: serde_json::Value =
                serde_json::from_str(text).map_err(|e| format!("{rel}: {e}"))?;
            for key in ["permissions", "windows"] {
                for p in v[key].as_array().into_iter().flatten() {
                    out.insert(format!("{key}: {}", p.as_str().unwrap_or("<not a string>")));
                }
            }
        }
        "src-tauri/build.rs" => {
            let start = text.find("&[").ok_or(format!("{rel}: no command list"))?;
            let end = text[start..]
                .find("];")
                .ok_or(format!("{rel}: no command list end"))?
                + start;
            for part in text[start..end].split('"').skip(1).step_by(2) {
                out.insert(format!("command: {part}"));
            }
        }
        "src-tauri/src/lib.rs" => {
            let prod = text.split("#[cfg(test)]").next().unwrap_or(text);
            if let Some(start) = prod.find("generate_handler![") {
                let end = prod[start..].find(']').map_or(prod.len(), |e| e + start);
                for item in prod[start + 18..end].split(',') {
                    let name = item.trim().rsplit("::").next().unwrap_or("").trim();
                    if !name.is_empty() {
                        out.insert(format!("handler: {name}"));
                    }
                }
            }
            for line in prod.lines().map(str::trim).filter(|l| !l.starts_with("//")) {
                for key in [".register(", ".plugin("] {
                    if let Some(i) = line.find(key) {
                        out.insert(format!("{}: {}", &key[1..key.len() - 1], &line[i..]));
                    }
                }
            }
        }
        "src-tauri/Cargo.toml" => {
            for line in text.lines().map(str::trim) {
                if line.starts_with("ossiframe-")
                    || line.starts_with("tauri-plugin-")
                    || line.starts_with("tauri ")
                    || line.starts_with("tauri=")
                {
                    out.insert(format!(
                        "dependency: {}",
                        line.split_whitespace().collect::<String>()
                    ));
                }
            }
        }
        _ => {}
    }
    Ok(out)
}
fn compare_declarations(rel: &str, merged: &str, expected: &str) -> R<()> {
    let have = declarations(rel, merged)?;
    let want = declarations(rel, expected)?;
    if have == want {
        return Ok(());
    }
    let missing: Vec<_> = want.difference(&have).cloned().collect();
    let extra: Vec<_> = have.difference(&want).cloned().collect();
    Err(format!(
        "{rel}: the merged security declarations differ from the generator's.\n  missing: {}\n  extra: {}\nMake them match the proposal, then rerun with --accept-merged {rel}.",
        if missing.is_empty() {
            "none".into()
        } else {
            missing.join("; ")
        },
        if extra.is_empty() {
            "none".into()
        } else {
            extra.join("; ")
        },
    ))
}
// ---- lock, staging, journal -------------------------------------------------------------
struct Lock(PathBuf);
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn take_lock(project: &Path) -> R<Lock> {
    let p = safe_path(project, LOCK_FILE).map_err(rec_err)?;
    match fs::OpenOptions::new().write(true).create_new(true).open(&p) {
        Ok(mut f) => {
            let _ = writeln!(f, "pid {}", std::process::id());
            Ok(Lock(p))
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(format!(
            "{LOCK_FILE} exists: another ossiframe-cli is changing this project, or a run was interrupted. If none is running, run `ossiframe-cli recover {} --release-lock`.",
            project.display()
        )),
        Err(e) => Err(io(&p)(e)),
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Step {
    /// Moves `apply/<path>` into place; `sha` is the expected result.
    Write { path: String, sha: String },
    /// Moves the folder `apply/<path>` into place (the path must be absent).
    PutDir { path: String, sha: String },
    /// Moves the path into `trash/<n>` if it still has the expected old
    /// content `sha`, so replaying a journal never removes a new entry.
    Remove { path: String, sha: String },
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Journal {
    steps: Vec<Step>,
    record: Record,
}
fn copy_dir(from: &Path, to: &Path) -> R<()> {
    fs::create_dir_all(to).map_err(io(to))?;
    for e in fs::read_dir(from).map_err(io(from))? {
        let e = e.map_err(io(from))?;
        let ft = e.file_type().map_err(io(&e.path()))?;
        let dst = to.join(e.file_name());
        if ft.is_symlink() {
            return Err(format!("{}: symlink refused", e.path().display()));
        } else if ft.is_dir() {
            copy_dir(&e.path(), &dst)?;
        } else {
            fs::copy(e.path(), &dst).map_err(io(&dst))?;
        }
    }
    Ok(())
}
fn path_str(path: &str) -> &str {
    path.trim_end_matches('/')
}
fn apply_step(project: &Path, staging: &Path, i: usize, step: &Step) -> R<()> {
    match step {
        Step::Write { path, sha } => {
            let staged = staging.join("apply").join(path);
            let target = safe_path(project, path).map_err(rec_err)?;
            if staged.is_file() {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(io(parent))?;
                    safe_path(project, path).map_err(rec_err)?;
                }
                fs::rename(&staged, &target).map_err(io(&target))
            } else if hash_file(&target).map_err(rec_err)?.as_deref() == Some(sha) {
                Ok(())
            } else {
                Err(format!("{path}: neither staged nor in its expected state"))
            }
        }
        Step::PutDir { path, sha } => {
            let staged = staging.join("apply").join(path_str(path));
            let target = safe_path(project, path).map_err(rec_err)?;
            let current = hash_tree(&target).map_err(rec_err)?;
            if staged.is_dir() {
                match current {
                    None => {
                        if let Some(parent) = target.parent() {
                            fs::create_dir_all(parent).map_err(io(parent))?;
                        }
                        fs::rename(&staged, &target).map_err(io(&target))
                    }
                    Some(h) if &h == sha => Ok(()),
                    Some(_) => Err(format!("{path}: exists with other content")),
                }
            } else if current.as_deref() == Some(sha) {
                Ok(())
            } else {
                Err(format!("{path}: neither staged nor in its expected state"))
            }
        }
        Step::Remove { path, sha } => {
            let target = safe_path(project, path).map_err(rec_err)?;
            if hash_managed(project, path).map_err(rec_err)?.as_deref() == Some(sha) {
                let trash = staging.join("trash");
                fs::create_dir_all(&trash).map_err(io(&trash))?;
                fs::rename(&target, trash.join(i.to_string())).map_err(io(&target))?;
            }
            Ok(())
        }
    }
}
/// Applies a staged journal, writes the record last and removes staging.
fn finish(project: &Path, staging: &Path, journal: &Journal) -> R<()> {
    for (i, step) in journal.steps.iter().enumerate() {
        apply_step(project, staging, i, step)?;
    }
    let tmp = staging.join("record.tmp");
    fs::write(&tmp, journal.record.to_json()).map_err(io(&tmp))?;
    let target = safe_path(project, RECORD_FILE).map_err(rec_err)?;
    fs::rename(&tmp, &target).map_err(io(&target))?;
    fs::remove_dir_all(staging).map_err(io(staging))
}
/// Finishes or discards an interrupted update.
pub fn recover(project: &Path, release_lock: bool) -> R<String> {
    let project = project
        .canonicalize()
        .map_err(|e| format!("{}: {}", project.display(), e.kind()))?;
    let lock_path = safe_path(&project, LOCK_FILE).map_err(rec_err)?;
    if lock_path.exists() {
        if !release_lock {
            return Err(format!(
                "{LOCK_FILE} exists. Make sure no ossiframe-cli is running on this project, then rerun with --release-lock."
            ));
        }
        fs::remove_file(&lock_path).map_err(io(&lock_path))?;
    }
    let _lock = take_lock(&project)?;
    let staging = safe_path(&project, STAGING_DIR).map_err(rec_err)?;
    if !staging.exists() {
        return Ok("Nothing to recover.".into());
    }
    if !staging.join(READY).is_file() {
        fs::remove_dir_all(&staging).map_err(io(&staging))?;
        return Ok("Discarded an incomplete update. The project was not changed.".into());
    }
    let text = fs::read_to_string(staging.join(JOURNAL)).map_err(io(&staging))?;
    let journal: Journal = serde_json::from_str(&text).map_err(|e| format!("{JOURNAL}: {e}"))?;
    journal.record.check().map_err(rec_err)?;
    for s in &journal.steps {
        let (Step::Write { path, .. } | Step::PutDir { path, .. } | Step::Remove { path, .. }) = s;
        if !record::is_managed_path(path) && !is_local_module_path(&journal.record, path) {
            return Err(format!("{JOURNAL}: '{path}' is not a path the CLI manages"));
        }
    }
    finish(&project, &staging, &journal)?;
    Ok(format!(
        "Finished the interrupted update ({} steps).",
        journal.steps.len()
    ))
}
fn is_local_module_path(rec: &Record, path: &str) -> bool {
    rec.local_modules.iter().any(|m| {
        path.starts_with(&format!("modules/{}/", m.id))
            || path.starts_with(&format!("src/modules/{}/", m.id))
    })
}
// ---- changes ---------------------------------------------------------------------------
pub enum Change {
    Add { ids: Vec<ModuleId>, flags: OptIns },
    Remove { ids: Vec<ModuleId> },
    NewModule { id: ModuleId, name: String },
}
pub struct Options {
    pub dry_run: bool,
    /// Managed files the developer merged by hand.
    pub accept_merged: Vec<String>,
}
fn opt_ins_for(modules: &[ResolvedModule], o: OptIns) -> OptIns {
    let has = |f: fn(&plan::CatalogEntry) -> bool| modules.iter().any(|m| f(&m.entry));
    let files = o.files && has(|e| e.files);
    OptIns {
        provisioning: o.provisioning && has(|e| e.privileged),
        terminal: o.terminal && has(|e| e.terminal),
        files,
        file_write: files && o.file_write,
        tunnels: o.tunnels && has(|e| e.tunnels),
    }
}
fn pascal(id: &str) -> String {
    id.split('-')
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}
/// A local module's display name: 1 to 64 of `A-Z a-z 0-9 space _ -`.
fn check_module_name(s: &str) -> R<()> {
    if (1..=64).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || " _-".contains(c))
    {
        Ok(())
    } else {
        Err("--name must be 1 to 64 characters of A-Z a-z 0-9 space _ -".into())
    }
}
/// The new record and, for `new-module`, the new developer-owned files.
fn next_record(rec: &Record, c: &Checked, change: &Change) -> R<(Record, NewFiles, Vec<String>)> {
    let mut next = rec.clone();
    let mut files = Vec::new();
    let mut notes = Vec::new();
    match change {
        Change::Add { ids, flags } => {
            for id in ids {
                if c.modules.contains(id) {
                    return Err(format!("'{id}' is already selected"));
                }
                next.modules.push(id.to_string());
            }
            let o = &mut next.opt_ins;
            o.provisioning |= flags.provisioning;
            o.terminal |= flags.terminal;
            o.files |= flags.files;
            o.file_write |= flags.file_write;
            o.tunnels |= flags.tunnels;
        }
        Change::Remove { ids } => {
            for id in ids {
                if let Some(i) = next.modules.iter().position(|m| m == id.as_str()) {
                    next.modules.remove(i);
                } else if let Some(i) = next.local_modules.iter().position(|m| m.id == id.as_str())
                {
                    next.local_modules.remove(i);
                    notes.push(format!(
                        "Unregistered the local module '{id}'. Its source is yours and was kept: modules/{id}/ and src/modules/{id}/."
                    ));
                } else if id.as_str() == "ports" && next.example_module {
                    next.example_module = false;
                    notes.push("Unregistered the example module 'ports'. Its copied source was kept in modules/ports/ and src/modules/ports/; OSSIFRAME-LICENSE no longer lists it, so keep the notice if you keep the code.".into());
                } else {
                    return Err(format!("'{id}' is not selected explicitly in this project"));
                }
            }
            // A module still pulled in as a dependency cannot be removed.
            let check = next.check().map_err(rec_err)?;
            let remaining =
                plan::resolve_with_local(&check.modules, next.example_module, &check.local)
                    .map_err(|e| e.to_string())?;
            for id in ids {
                if let Some(user) = remaining
                    .iter()
                    .find(|m| m.entry.manifest.dependencies.contains(id))
                {
                    return Err(format!(
                        "'{id}' is needed by '{}'; remove that first",
                        user.id()
                    ));
                }
            }
            next.opt_ins = opt_ins_for(&remaining, next.opt_ins);
        }
        Change::NewModule { id, name } => {
            check_module_name(name)?;
            let taken = plan::catalog().iter().any(|e| &e.manifest.id == id)
                || c.local.iter().any(|m| &m.id == id)
                || c.name
                    .package_name()
                    .map(|p| p == id.as_str())
                    .unwrap_or(false);
            if taken {
                return Err(format!("'{id}' is already a module or package name"));
            }
            let crate_name = id.to_string();
            let lib = crate_name.replace('-', "_");
            let ty = pascal(id.as_str());
            next.local_modules.push(LocalModuleRecord {
                id: id.to_string(),
                crate_name: crate_name.clone(),
                type_path: format!("{lib}::{ty}"),
                ui: true,
            });
            files = scaffold(id.as_str(), name, &crate_name, &ty, &c.source)?;
            notes.push(format!(
                "Created the local module '{id}' in modules/{id}/ and src/modules/{id}/. It is yours: the CLI never changes it again."
            ));
        }
    }
    next.generator = env!("CARGO_PKG_VERSION").to_owned();
    next.check().map_err(rec_err)?;
    Ok((next, files, notes))
}
/// Files of a new local module from `templates/module`.
fn scaffold(
    id: &str,
    name: &str,
    crate_name: &str,
    ty: &str,
    source: &OssiframeSource,
) -> R<Vec<(String, Vec<u8>)>> {
    let root = crate::repo_root().join("templates/module");
    let tokens = Tokens::default()
        .inline("module_id", id)
        .inline("module_name", name)
        .inline("crate_name", crate_name)
        .inline("type_name", ty)
        .inline(
            "ossiframe_core_dep",
            render::dep_line("ossiframe-core", source, "crates/ossiframe-core", ""),
        );
    let mut out = Vec::new();
    for (from, to) in [
        ("Cargo.toml.tmpl", format!("modules/{id}/Cargo.toml")),
        ("src/lib.rs", format!("modules/{id}/src/lib.rs")),
        ("ui/index.ts", format!("src/modules/{id}/index.ts")),
        ("ui/Page.tsx", format!("src/modules/{id}/{ty}Page.tsx")),
    ] {
        let p = root.join(from);
        let bytes = fs::read(&p).map_err(io(&p))?;
        let rendered = render::render_bytes(&bytes, &tokens).map_err(|e| format!("{from}: {e}"))?;
        out.push((to, rendered));
    }
    Ok(out)
}
/// Applies a change. Returns a report of what was done (or would be done).
pub fn change(project: &Path, change: Change, opts: Options, git: &dyn GitProbe) -> R<String> {
    let project = project
        .canonicalize()
        .map_err(|e| format!("{}: {}", project.display(), e.kind()))?;
    let _lock = if opts.dry_run {
        None
    } else {
        Some(take_lock(&project)?)
    };
    let staging_path = safe_path(&project, STAGING_DIR).map_err(rec_err)?;
    if staging_path.exists() {
        return Err(format!(
            "an interrupted update is pending in {STAGING_DIR}; run `ossiframe-cli recover {}` first",
            project.display()
        ));
    }
    let (rec, checked) = record::read(&project).map_err(rec_err)?;
    let repo = crate::repo_root();
    check_checkout(&checked.source, &repo, git)?;
    if let Change::NewModule { id, .. } = &change {
        for dir in [format!("modules/{id}"), format!("src/modules/{id}")] {
            let p = safe_path(&project, &dir).map_err(rec_err)?;
            if fs::symlink_metadata(&p).is_ok() {
                return Err(format!("{dir} already exists"));
            }
        }
    }
    let (next, new_files, notes) = next_record(&rec, &checked, &change)?;
    // Render into staging (or a temporary folder for a dry run).
    let work = if opts.dry_run {
        std::env::temp_dir().join(format!("ossiframe-cli-dry-{}", std::process::id()))
    } else {
        staging_path.clone()
    };
    let _ = fs::remove_dir_all(&work);
    let result = plan_and_apply(&project, &repo, &work, &rec, next, new_files, notes, &opts);
    if opts.dry_run || result.is_err() {
        let _ = fs::remove_dir_all(&work);
    }
    result
}
#[allow(clippy::too_many_arguments)]
fn plan_and_apply(
    project: &Path,
    repo: &Path,
    work: &Path,
    rec: &Record,
    mut next: Record,
    new_files: Vec<(String, Vec<u8>)>,
    mut notes: Vec<String>,
    opts: &Options,
) -> R<String> {
    let old_dir = work.join("old");
    let new_dir = work.join("new");
    render_record(repo, rec, &old_dir)?;
    render_record(repo, &next, &new_dir)?;
    let mut steps = Vec::new();
    let mut conflicts: Vec<String> = Vec::new();
    let mut accepted: Vec<String> = Vec::new();
    let mut paths: BTreeSet<String> = record::managed_paths(&old_dir)
        .map_err(rec_err)?
        .into_iter()
        .collect();
    paths.extend(record::managed_paths(&new_dir).map_err(rec_err)?);
    let mut managed = record::managed_hashes(&new_dir).map_err(rec_err)?;
    for rel in &paths {
        let old = hash_managed(&old_dir, rel).map_err(rec_err)?;
        let new = hash_managed(&new_dir, rel).map_err(rec_err)?;
        if old == new {
            // Unchanged output: developer edits stay; keep the last recorded hash.
            if let Some(h) = rec.managed.get(rel) {
                managed.insert(rel.clone(), h.clone());
            }
            continue;
        }
        let current = hash_managed(project, rel).map_err(rec_err)?;
        if current == old {
            if let Some(h) = &current
                && (rel.ends_with('/') || new.is_none())
            {
                steps.push(Step::Remove {
                    path: rel.clone(),
                    sha: h.clone(),
                });
            }
            match (&new, rel.ends_with('/')) {
                (Some(h), true) => steps.push(Step::PutDir {
                    path: rel.clone(),
                    sha: h.clone(),
                }),
                (Some(h), false) => steps.push(Step::Write {
                    path: rel.clone(),
                    sha: h.clone(),
                }),
                (None, _) => {}
            }
        } else if current == new {
            // Already in the new state.
        } else if opts.accept_merged.iter().any(|a| a == rel)
            && !rel.ends_with('/')
            && new.is_some()
        {
            let merged = fs::read_to_string(safe_path(project, rel).map_err(rec_err)?)
                .map_err(|e| format!("{rel}: {}", e.kind()))?;
            if SECURITY_FILES.contains(&rel.as_str()) {
                let expected = fs::read_to_string(new_dir.join(rel))
                    .map_err(|e| format!("{rel}: {}", e.kind()))?;
                compare_declarations(rel, &merged, &expected)?;
                notes.push(format!(
                    "Accepted the merged {rel}: its security declarations match."
                ));
            } else {
                notes.push(format!("Accepted the merged {rel} as it is."));
            }
            managed.insert(rel.clone(), record::sha_bytes(merged.as_bytes()));
            accepted.push(rel.clone());
        } else {
            conflicts.push(rel.clone());
        }
    }
    for a in &opts.accept_merged {
        if !accepted.contains(a) {
            return Err(format!(
                "--accept-merged {a}: not a conflicting managed file of this change"
            ));
        }
    }
    for (path, bytes) in &new_files {
        let target = safe_path(project, path).map_err(rec_err)?;
        if fs::symlink_metadata(&target).is_ok() {
            return Err(format!("{path} already exists"));
        }
        steps.push(Step::Write {
            path: path.clone(),
            sha: record::sha_bytes(bytes),
        });
    }
    if !conflicts.is_empty() {
        return Err(conflict_report(
            project,
            &new_dir,
            &conflicts,
            opts.dry_run,
        )?);
    }
    next.managed = managed;
    let mut report = describe(&steps, &notes);
    if opts.dry_run {
        report.insert_str(0, "Dry run: nothing was written.\n");
        return Ok(report);
    }
    // Stage every new file and folder, then the journal, then READY.
    let apply = work.join("apply");
    for s in &steps {
        match s {
            Step::Write { path, .. } => {
                let to = apply.join(path);
                fs::create_dir_all(to.parent().unwrap_or(&apply)).map_err(io(&apply))?;
                match new_files.iter().find(|(p, _)| p == path) {
                    Some((_, bytes)) => fs::write(&to, bytes).map_err(io(&to))?,
                    None => {
                        fs::copy(new_dir.join(path), &to).map_err(io(&to))?;
                    }
                }
            }
            Step::PutDir { path, .. } => {
                copy_dir(&new_dir.join(path_str(path)), &apply.join(path_str(path)))?
            }
            Step::Remove { .. } => {}
        }
    }
    let journal = Journal {
        steps,
        record: next,
    };
    let jp = work.join(JOURNAL);
    fs::write(
        &jp,
        serde_json::to_string_pretty(&journal).map_err(|e| e.to_string())?,
    )
    .map_err(io(&jp))?;
    let _ = fs::remove_dir_all(&old_dir);
    let _ = fs::remove_dir_all(&new_dir);
    fs::write(work.join(READY), b"").map_err(io(work))?;
    #[cfg(test)]
    if tests::STOP_AFTER_STAGING.with(|s| s.get()) {
        return Ok(report);
    }
    finish(project, work, &journal).map_err(|e| {
        format!(
            "{e}\nThe update was interrupted. Run `ossiframe-cli recover {}` to finish it.",
            project.display()
        )
    })?;
    Ok(report)
}
fn describe(steps: &[Step], notes: &[String]) -> String {
    let mut s = String::new();
    if steps.is_empty() {
        s.push_str("No managed file changes.\n");
    }
    for step in steps {
        match step {
            Step::Write { path, .. } => s.push_str(&format!("  write   {path}\n")),
            Step::PutDir { path, .. } => s.push_str(&format!("  add     {path}\n")),
            Step::Remove { path, .. } => s.push_str(&format!("  remove  {path}\n")),
        }
    }
    for n in notes {
        s.push_str(n);
        s.push('\n');
    }
    s
}
/// Writes a proposal for each conflicting file (never over an existing one)
/// and returns the instructions.
fn conflict_report(
    project: &Path,
    new_dir: &Path,
    conflicts: &[String],
    dry_run: bool,
) -> R<String> {
    let files: Vec<&String> = conflicts.iter().filter(|c| !c.ends_with('/')).collect();
    let existing: Vec<String> = files
        .iter()
        .filter_map(|c| {
            let p = format!("{c}{PROPOSAL_SUFFIX}");
            safe_path(project, &p)
                .ok()
                .filter(|t| fs::symlink_metadata(t).is_ok())
                .map(|_| p)
        })
        .collect();
    if !existing.is_empty() {
        return Ok(format!(
            "Conflicts found, and earlier proposals still exist: {}.\nFinish or delete them first; they are never overwritten. Nothing was changed.",
            existing.join(", ")
        ));
    }
    let mut s = String::from(
        "These managed paths were changed in the project and also change in this update. Nothing was changed:\n",
    );
    for c in conflicts {
        s.push_str(&format!("  {c}\n"));
    }
    if !dry_run {
        for c in &files {
            let target = safe_path(project, &format!("{c}{PROPOSAL_SUFFIX}")).map_err(rec_err)?;
            let bytes = fs::read(new_dir.join(c)).map_err(io(new_dir))?;
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
                .map_err(io(&target))?;
            f.write_all(&bytes).map_err(io(&target))?;
        }
    }
    s.push_str(&format!(
        "\nTo resolve:\n  1. Merge each <file>{PROPOSAL_SUFFIX} into <file> by hand (keep your changes and add the generator's).\n  2. Delete the {PROPOSAL_SUFFIX} files.\n  3. Rerun the same command with --accept-merged <file> for each merged file.\nFor security files (Cargo.toml, lib.rs, build.rs, capabilities/main.json) a merge is accepted only if its declarations equal the proposal's.\n"
    ));
    if conflicts.iter().any(|c| c.ends_with('/')) {
        s.push_str("Changed module folders cannot be merged: restore them from version control or move your changes elsewhere.\n");
    }
    Ok(s)
}
#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
