use super::*;
use crate::record::{MANAGED_FILES, OptIns, SourceRecord, hash_file, hash_tree};
use std::cell::Cell;
thread_local! {
    /// Stage an update but do not apply it (simulates an interruption).
    pub static STOP_AFTER_STAGING: Cell<bool> = const { Cell::new(false) };
}
struct NoGit;
impl GitProbe for NoGit {
    fn head(&self) -> Result<String, String> {
        Err("not used in Local_Mode".into())
    }
    fn status(&self) -> Result<String, String> {
        Err("not used in Local_Mode".into())
    }
}
struct FakeGit {
    head: &'static str,
    status: &'static str,
}
impl GitProbe for FakeGit {
    fn head(&self) -> Result<String, String> {
        Ok(self.head.into())
    }
    fn status(&self) -> Result<String, String> {
        Ok(self.status.into())
    }
}
fn base(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ossiframe-cli-proj-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}
fn record_for(modules: &[&str], opt_ins: OptIns) -> Record {
    Record {
        schema: record::SCHEMA,
        generator: env!("CARGO_PKG_VERSION").into(),
        name: "Acme Ops".into(),
        identifier: "dev.example.acme".into(),
        source: SourceRecord::Local {
            path: crate::repo_root()
                .canonicalize()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        },
        modules: modules.iter().map(|m| (*m).to_owned()).collect(),
        example_module: false,
        local_modules: Vec::new(),
        opt_ins,
        managed: Default::default(),
    }
}
/// Generates a project like `new` does.
fn new_project(dir: &Path, rec: &Record) {
    let c = rec.check().unwrap();
    let (modules, tokens) = prepare(rec, &c).unwrap();
    let job = Job {
        repo_root: &crate::repo_root(),
        target: dir,
        source: &c.source,
        modules: &modules,
        tokens: &tokens,
        record: Some(rec),
    };
    write::generate(&job).unwrap();
}
fn tunnels() -> OptIns {
    OptIns {
        tunnels: true,
        ..OptIns::default()
    }
}
fn id(s: &str) -> ModuleId {
    ModuleId::parse(s).unwrap()
}
fn opts() -> Options {
    Options {
        dry_run: false,
        accept_merged: Vec::new(),
    }
}
fn add(p: &Path, ids: &[&str], flags: OptIns, o: Options) -> R<String> {
    change(
        p,
        Change::Add {
            ids: ids.iter().map(|i| id(i)).collect(),
            flags,
        },
        o,
        &NoGit,
    )
}
fn remove(p: &Path, ids: &[&str]) -> R<String> {
    change(
        p,
        Change::Remove {
            ids: ids.iter().map(|i| id(i)).collect(),
        },
        opts(),
        &NoGit,
    )
}
fn read(p: &Path, rel: &str) -> String {
    fs::read_to_string(p.join(rel)).unwrap()
}
/// Managed files and catalog UI folders are byte-identical.
fn assert_same_managed(a: &Path, b: &Path) {
    for f in MANAGED_FILES {
        assert_eq!(
            hash_file(&a.join(f)).unwrap(),
            hash_file(&b.join(f)).unwrap(),
            "{f}"
        );
    }
    for e in plan::catalog() {
        let rel = format!("src/modules/{}", e.manifest.id);
        assert_eq!(
            hash_tree(&a.join(&rel)).unwrap(),
            hash_tree(&b.join(&rel)).unwrap(),
            "{rel}"
        );
    }
}
fn leftovers(p: &Path) {
    assert!(!p.join(LOCK_FILE).exists(), "lock left behind");
    assert!(!p.join(STAGING_DIR).exists(), "staging left behind");
}
#[test]
fn add_and_remove_equal_a_fresh_generation() {
    let b = base("addrm");
    let p = b.join("app");
    new_project(&p, &record_for(&["linux-monitoring"], OptIns::default()));
    add(&p, &["ssh-tunnel"], tunnels(), opts()).unwrap();
    leftovers(&p);
    let fresh = b.join("fresh");
    new_project(
        &fresh,
        &record_for(&["linux-monitoring", "ssh-tunnel"], tunnels()),
    );
    assert_same_managed(&p, &fresh);
    let (rec, _) = record::read(&p).unwrap();
    assert_eq!(rec.modules, ["linux-monitoring", "ssh-tunnel"]);
    assert!(rec.opt_ins.tunnels);
    remove(&p, &["ssh-tunnel"]).unwrap();
    let (rec, _) = record::read(&p).unwrap();
    assert!(
        !rec.opt_ins.tunnels,
        "the opt-in is cleared with its last module"
    );
    for f in [
        "src-tauri/src/lib.rs",
        "src-tauri/build.rs",
        "src-tauri/capabilities/main.json",
        "src-tauri/Cargo.toml",
    ] {
        let t = read(&p, f);
        assert!(
            !t.contains("tunnel_") && !t.contains("allow-tunnel") && !t.contains("ssh-tunnel"),
            "{f}"
        );
    }
    assert!(!p.join("src/modules/ssh-tunnel").exists());
    let first = b.join("first");
    new_project(
        &first,
        &record_for(&["linux-monitoring"], OptIns::default()),
    );
    assert_same_managed(&p, &first);
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn opt_in_modules_still_need_their_flags_and_flags_need_modules() {
    let b = base("flags");
    let p = b.join("app");
    new_project(&p, &record_for(&[], OptIns::default()));
    let e = add(&p, &["ssh-terminal"], OptIns::default(), opts()).unwrap_err();
    assert!(e.contains("--enable-terminal"), "{e}");
    let e = add(&p, &["linux-logs"], tunnels(), opts()).unwrap_err();
    assert!(e.contains("--enable-tunnels"), "{e}");
    leftovers(&p);
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn edits_to_files_whose_output_does_not_change_are_kept() {
    let b = base("keep");
    let p = b.join("app");
    new_project(&p, &record_for(&[], OptIns::default()));
    let app = p.join("src/App.tsx");
    let mut text = fs::read_to_string(&app).unwrap();
    text.push_str("// my change\n");
    fs::write(&app, &text).unwrap();
    add(&p, &["linux-monitoring"], OptIns::default(), opts()).unwrap();
    assert!(read(&p, "src/App.tsx").ends_with("// my change\n"));
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn conflicts_write_proposals_once_and_merges_are_checked() {
    let b = base("conflict");
    let p = b.join("app");
    new_project(&p, &record_for(&["linux-monitoring"], OptIns::default()));
    let lib = p.join("src-tauri/src/lib.rs");
    let mut mine = fs::read_to_string(&lib).unwrap();
    mine.push_str("// my edit\n");
    fs::write(&lib, &mine).unwrap();
    let before_cargo = read(&p, "src-tauri/Cargo.toml");
    let before_rec = read(&p, RECORD_FILE);
    let e = add(&p, &["ssh-tunnel"], tunnels(), opts()).unwrap_err();
    assert!(
        e.contains("src-tauri/src/lib.rs") && e.contains("--accept-merged"),
        "{e}"
    );
    let proposal = p.join("src-tauri/src/lib.rs.ossiframe-new");
    assert!(proposal.is_file());
    assert_eq!(
        read(&p, "src-tauri/Cargo.toml"),
        before_cargo,
        "nothing else written"
    );
    assert_eq!(read(&p, RECORD_FILE), before_rec);
    leftovers(&p);
    // A second run never overwrites the proposal.
    fs::write(&proposal, "kept").unwrap();
    let e = add(&p, &["ssh-tunnel"], tunnels(), opts()).unwrap_err();
    assert!(e.contains("earlier proposals"), "{e}");
    assert_eq!(fs::read_to_string(&proposal).unwrap(), "kept");
    fs::remove_file(&proposal).unwrap();
    add(&p, &["ssh-tunnel"], tunnels(), opts()).unwrap_err();
    let generated = fs::read_to_string(&proposal).unwrap();
    // A merge that drops a declaration is refused.
    let tampered = generated.replace(
        "            ossiframe_mod_ssh_tunnel::commands::tunnel_stop,\n",
        "",
    );
    assert_ne!(tampered, generated);
    fs::write(&lib, format!("{tampered}// my edit\n")).unwrap();
    fs::remove_file(&proposal).unwrap();
    let o = Options {
        dry_run: false,
        accept_merged: vec!["src-tauri/src/lib.rs".into()],
    };
    let e = add(&p, &["ssh-tunnel"], tunnels(), o).unwrap_err();
    assert!(e.contains("missing") && e.contains("tunnel_stop"), "{e}");
    leftovers(&p);
    // A correct merge is accepted and keeps the developer's edit.
    fs::write(&lib, format!("{generated}// my edit\n")).unwrap();
    let o = Options {
        dry_run: false,
        accept_merged: vec!["src-tauri/src/lib.rs".into()],
    };
    let out = add(&p, &["ssh-tunnel"], tunnels(), o).unwrap();
    assert!(
        out.contains("Accepted the merged src-tauri/src/lib.rs"),
        "{out}"
    );
    assert!(read(&p, "src-tauri/src/lib.rs").ends_with("// my edit\n"));
    let (rec, _) = record::read(&p).unwrap();
    assert!(rec.modules.contains(&"ssh-tunnel".to_owned()));
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn accept_merged_only_names_conflicting_files() {
    let b = base("acceptbad");
    let p = b.join("app");
    new_project(&p, &record_for(&[], OptIns::default()));
    let o = Options {
        dry_run: false,
        accept_merged: vec!["src-tauri/src/lib.rs".into()],
    };
    let e = add(&p, &["linux-monitoring"], OptIns::default(), o).unwrap_err();
    assert!(e.contains("not a conflicting managed file"), "{e}");
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn dependencies_cannot_be_removed_from_under_a_module() {
    let b = base("deps");
    let p = b.join("app");
    new_project(
        &p,
        &record_for(&["linux-inventory", "linux-audit"], OptIns::default()),
    );
    let e = remove(&p, &["linux-inventory"]).unwrap_err();
    assert!(e.contains("needed by 'linux-audit'"), "{e}");
    let e = remove(&p, &["linux-monitoring"]).unwrap_err();
    assert!(e.contains("not selected"), "{e}");
    leftovers(&p);
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn local_modules_are_developer_owned() {
    let b = base("local");
    let p = b.join("app");
    new_project(&p, &record_for(&[], OptIns::default()));
    let nm = |i: &str| Change::NewModule {
        id: id(i),
        name: "Acme Disk".into(),
    };
    let e = change(&p, nm("linux-logs"), opts(), &NoGit).unwrap_err();
    assert!(e.contains("already a module"), "{e}");
    change(&p, nm("acme-disk"), opts(), &NoGit).unwrap();
    assert!(read(&p, "src-tauri/src/lib.rs").contains(".register(acme_disk::AcmeDisk)"));
    assert!(
        read(&p, "src-tauri/Cargo.toml")
            .contains("acme-disk = { path = \"../modules/acme-disk\" }")
    );
    assert!(read(&p, "src/modules.ts").contains("./modules/acme-disk"));
    assert!(p.join("src/modules/acme-disk/AcmeDiskPage.tsx").is_file());
    let src = p.join("modules/acme-disk/src/lib.rs");
    let mut mine = fs::read_to_string(&src).unwrap();
    mine.push_str("// developer code\n");
    fs::write(&src, &mine).unwrap();
    // Later changes never touch it.
    add(&p, &["linux-monitoring"], OptIns::default(), opts()).unwrap();
    assert_eq!(fs::read_to_string(&src).unwrap(), mine);
    // A folder that exists already is refused.
    fs::create_dir_all(p.join("modules/acme-net")).unwrap();
    assert!(
        change(&p, nm("acme-net"), opts(), &NoGit)
            .unwrap_err()
            .contains("already exists")
    );
    // Removing only unregisters it.
    let out = remove(&p, &["acme-disk"]).unwrap();
    assert!(out.contains("was kept"), "{out}");
    assert!(!read(&p, "src-tauri/src/lib.rs").contains("acme_disk"));
    assert_eq!(fs::read_to_string(&src).unwrap(), mine);
    assert!(p.join("src/modules/acme-disk/index.ts").is_file());
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn a_held_lock_blocks_changes_and_dry_runs_write_nothing() {
    let b = base("lock");
    let p = b.join("app");
    new_project(&p, &record_for(&[], OptIns::default()));
    let before = read(&p, "src-tauri/src/lib.rs");
    fs::write(p.join(LOCK_FILE), "pid 1").unwrap();
    let e = add(&p, &["linux-monitoring"], OptIns::default(), opts()).unwrap_err();
    assert!(e.contains(LOCK_FILE), "{e}");
    assert!(recover(&p, false).unwrap_err().contains("--release-lock"));
    assert_eq!(recover(&p, true).unwrap(), "Nothing to recover.");
    let dry = Options {
        dry_run: true,
        accept_merged: Vec::new(),
    };
    let out = add(&p, &["linux-monitoring"], OptIns::default(), dry).unwrap();
    assert!(
        out.starts_with("Dry run") && out.contains("src/modules/linux-monitoring/"),
        "{out}"
    );
    assert_eq!(read(&p, "src-tauri/src/lib.rs"), before);
    assert!(!p.join("src/modules/linux-monitoring").exists());
    leftovers(&p);
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn interrupted_updates_are_finished_or_discarded() {
    let b = base("recover");
    let p = b.join("app");
    new_project(
        &p,
        &record_for(&["linux-monitoring", "ssh-tunnel"], tunnels()),
    );
    // Stage a removal, apply part of it, then recover.
    STOP_AFTER_STAGING.with(|s| s.set(true));
    let r = remove(&p, &["ssh-tunnel"]);
    STOP_AFTER_STAGING.with(|s| s.set(false));
    r.unwrap();
    assert!(
        !p.join(LOCK_FILE).exists(),
        "the lock is released on return"
    );
    let staging = p.join(STAGING_DIR);
    let journal: Journal =
        serde_json::from_str(&fs::read_to_string(staging.join(JOURNAL)).unwrap()).unwrap();
    assert!(journal.steps.len() >= 2);
    apply_step(&p, &staging, 0, &journal.steps[0]).unwrap();
    // Other commands refuse while staging exists.
    assert!(
        add(&p, &["linux-logs"], OptIns::default(), opts())
            .unwrap_err()
            .contains("recover")
    );
    fs::remove_file(p.join(LOCK_FILE)).ok();
    assert!(recover(&p, false).unwrap().starts_with("Finished"));
    leftovers(&p);
    let fresh = b.join("fresh");
    new_project(
        &fresh,
        &record_for(&["linux-monitoring"], OptIns::default()),
    );
    assert_same_managed(&p, &fresh);
    assert!(
        !record::read(&p).unwrap().0.opt_ins.tunnels,
        "record written last"
    );
    // Without READY, staging is discarded and the project is unchanged.
    let before = read(&p, "src-tauri/src/lib.rs");
    fs::create_dir_all(p.join(STAGING_DIR).join("apply")).unwrap();
    assert!(recover(&p, false).unwrap().starts_with("Discarded"));
    assert_eq!(read(&p, "src-tauri/src/lib.rs"), before);
    leftovers(&p);
    let _ = fs::remove_dir_all(&b);
}
// Uses Unix symlinks; Windows symlinks need extra privileges.
#[cfg(unix)]
#[test]
fn symlinks_in_managed_paths_are_refused() {
    let b = base("symlink");
    let p = b.join("app");
    new_project(&p, &record_for(&[], OptIns::default()));
    let outside = b.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::rename(p.join("src/modules"), b.join("moved")).ok();
    std::os::unix::fs::symlink(&outside, p.join("src/modules")).unwrap();
    let e = add(&p, &["linux-monitoring"], OptIns::default(), opts()).unwrap_err();
    assert!(e.contains("symlink"), "{e}");
    assert!(
        fs::read_dir(&outside).unwrap().next().is_none(),
        "nothing written outside"
    );
    leftovers(&p);
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn pinned_projects_need_a_clean_matching_checkout() {
    let rev = "a".repeat(40);
    let src = OssiframeSource::Git { rev: rev.clone() };
    let repo = crate::repo_root();
    let leaked: &'static str = Box::leak(rev.into_boxed_str());
    assert!(
        check_checkout(
            &src,
            &repo,
            &FakeGit {
                head: leaked,
                status: ""
            }
        )
        .is_ok()
    );
    let e = check_checkout(
        &src,
        &repo,
        &FakeGit {
            head: leaked,
            status: " M x\n",
        },
    )
    .unwrap_err();
    assert!(e.contains("uncommitted"), "{e}");
    let e = check_checkout(
        &src,
        &repo,
        &FakeGit {
            head: "bbbb",
            status: "",
        },
    )
    .unwrap_err();
    assert!(e.contains("pinned to"), "{e}");
    let other = OssiframeSource::Local {
        root: std::env::temp_dir(),
    };
    assert!(check_checkout(&other, &repo, &NoGit).is_err());
}
#[test]
fn projects_without_a_valid_record_are_refused() {
    let b = base("norecord");
    let p = b.join("app");
    new_project(&p, &record_for(&[], OptIns::default()));
    fs::write(p.join(RECORD_FILE), "{\"schema\": 1}").unwrap();
    assert!(add(&p, &["linux-monitoring"], OptIns::default(), opts()).is_err());
    fs::remove_file(p.join(RECORD_FILE)).unwrap();
    let e = add(&p, &["linux-monitoring"], OptIns::default(), opts()).unwrap_err();
    assert!(e.contains("not generated by this CLI version"), "{e}");
    leftovers(&p);
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn declarations_cover_each_security_file() {
    let caps = r#"{"windows":["main"],"permissions":["core:event:default","allow-list-servers"]}"#;
    let d = declarations("src-tauri/capabilities/main.json", caps).unwrap();
    assert!(
        d.contains("permissions: \"allow-list-servers\"") && d.contains("windows: [\"main\"]"),
        "{d:?}"
    );
    let build = "let commands = &[\n \"a\",\n \"b\",\n];";
    assert_eq!(declarations("src-tauri/build.rs", build).unwrap().len(), 2);
    let cargo = "ossiframe-mod-x = { path = \"../x\", features = [\"tauri\"] }\nserde = \"1\"\n";
    assert_eq!(
        declarations("src-tauri/Cargo.toml", cargo).unwrap().len(),
        1
    );
}
/// Stages an update without applying it and returns the journal.
fn stage(p: &Path, c: Change) -> Journal {
    STOP_AFTER_STAGING.with(|s| s.set(true));
    let r = change(p, c, opts(), &NoGit);
    STOP_AFTER_STAGING.with(|s| s.set(false));
    r.unwrap();
    serde_json::from_str(&fs::read_to_string(p.join(STAGING_DIR).join(JOURNAL)).unwrap()).unwrap()
}
#[test]
fn recovery_never_overwrites_changes_made_after_staging() {
    let b = base("after");
    let p = b.join("app");
    new_project(&p, &record_for(&["linux-monitoring"], OptIns::default()));
    stage(
        &p,
        Change::Add {
            ids: vec![id("ssh-tunnel")],
            flags: tunnels(),
        },
    );
    let lib = p.join("src-tauri/src/lib.rs");
    let mine = format!(
        "{}// edited after staging\n",
        fs::read_to_string(&lib).unwrap()
    );
    fs::write(&lib, &mine).unwrap();
    let e = recover(&p, false).unwrap_err();
    assert!(
        e.contains("src-tauri/src/lib.rs changed after the update was staged"),
        "{e}"
    );
    assert_eq!(fs::read_to_string(&lib).unwrap(), mine, "not overwritten");
    assert!(
        p.join(STAGING_DIR).exists(),
        "staging kept for the developer to decide"
    );
    assert!(
        !record::read(&p)
            .unwrap()
            .0
            .modules
            .contains(&"ssh-tunnel".to_owned())
    );
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn removals_refuse_folders_changed_after_staging() {
    let b = base("rmafter");
    let p = b.join("app");
    new_project(
        &p,
        &record_for(&["linux-monitoring", "ssh-tunnel"], tunnels()),
    );
    stage(
        &p,
        Change::Remove {
            ids: vec![id("ssh-tunnel")],
        },
    );
    let mine = p.join("src/modules/ssh-tunnel/notes.md");
    fs::write(&mine, "mine").unwrap();
    let e = recover(&p, false).unwrap_err();
    assert!(e.contains("src/modules/ssh-tunnel/ changed after"), "{e}");
    assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");
    let _ = fs::remove_dir_all(&b);
}
// Uses Unix symlinks; Windows symlinks need extra privileges.
#[cfg(unix)]
#[test]
fn staged_content_is_verified_and_staging_symlinks_are_refused() {
    let b = base("staged");
    let p = b.join("app");
    new_project(&p, &record_for(&["linux-monitoring"], OptIns::default()));
    let journal = stage(
        &p,
        Change::Add {
            ids: vec![id("ssh-tunnel")],
            flags: tunnels(),
        },
    );
    let staged_lib = p.join(STAGING_DIR).join("apply/src-tauri/src/lib.rs");
    let before = read(&p, "src-tauri/src/lib.rs");
    fs::write(&staged_lib, "tampered").unwrap();
    let e = recover(&p, false).unwrap_err();
    assert!(e.contains("staged content does not match"), "{e}");
    assert_eq!(read(&p, "src-tauri/src/lib.rs"), before);
    // A symlink planted in staging is refused, and nothing outside is read.
    fs::remove_file(&staged_lib).unwrap();
    let outside = b.join("outside.rs");
    fs::write(&outside, "outside").unwrap();
    std::os::unix::fs::symlink(&outside, &staged_lib).unwrap();
    let e = recover(&p, false).unwrap_err();
    assert!(e.contains("symlink"), "{e}");
    assert_eq!(read(&p, "src-tauri/src/lib.rs"), before);
    assert!(journal.steps.iter().all(|s| match s {
        Step::Put { from, .. } => from.as_ref().is_none_or(|h| h.len() == 64),
        Step::Remove { from, .. } => from.len() == 64,
    }));
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn capability_structure_is_compared_completely() {
    let rel = "src-tauri/capabilities/main.json";
    let base = r#"{"identifier":"main","description":"x","windows":["main"],"permissions":["core:event:default","allow-a"]}"#;
    let same = r#"{"description":"other text","permissions":["allow-a","core:event:default"],"windows":["main"],"identifier":"main"}"#;
    assert!(
        compare_declarations(rel, same, base).is_ok(),
        "order and description do not matter"
    );
    for bad in [
        r#"{"identifier":"main","description":"x","windows":["main"],"permissions":["core:event:default","allow-a"],"remote":{"urls":["https://example.com/*"]}}"#,
        r#"{"identifier":"main","description":"x","windows":["main"],"permissions":["core:event:default","allow-a"],"local":false}"#,
        r#"{"identifier":"main","description":"x","windows":["main"],"webviews":["*"],"permissions":["core:event:default","allow-a"]}"#,
        r#"{"identifier":"main","description":"x","windows":["*"],"permissions":["core:event:default","allow-a"]}"#,
        r#"{"identifier":"main","description":"x","windows":["main"],"permissions":["core:event:default","allow-a",{"identifier":"fs:allow-read","allow":[{"path":"/"}]}]}"#,
        r#"{"identifier":"main","description":"x","windows":["main"],"platforms":["linux"],"permissions":["core:event:default","allow-a"]}"#,
    ] {
        let e = compare_declarations(rel, bad, base).unwrap_err();
        assert!(e.contains("extra") || e.contains("missing"), "{e}");
    }
}
#[test]
fn audit_and_app_deploy_add_and_remove_like_a_fresh_generation() {
    let b = base("s13");
    let p = b.join("app");
    new_project(&p, &record_for(&[], OptIns::default()));
    // The audit UI replaces the inventory page and imports its store from the copied location.
    add(&p, &["linux-audit"], OptIns::default(), opts()).unwrap();
    let overview = read(&p, "src/modules/linux-audit/OverviewPage.tsx");
    assert!(
        overview.contains("\"../linux-inventory/info-store\"") && !overview.contains("/ui/"),
        "rewritten imports"
    );
    assert!(read(&p, "src-tauri/src/lib.rs").contains("audit_save_report"));
    let fresh = b.join("fresh-audit");
    new_project(&fresh, &record_for(&["linux-audit"], OptIns::default()));
    assert_same_managed(&p, &fresh);
    // app-deploy needs both flags.
    let e = add(
        &p,
        &["app-deploy"],
        OptIns {
            provisioning: true,
            ..OptIns::default()
        },
        opts(),
    )
    .unwrap_err();
    assert!(e.contains("--enable-app-deploy"), "{e}");
    let e = add(
        &p,
        &["app-deploy"],
        OptIns {
            app_deploy: true,
            ..OptIns::default()
        },
        opts(),
    )
    .unwrap_err();
    assert!(e.contains("--enable-provisioning"), "{e}");
    let both = OptIns {
        provisioning: true,
        app_deploy: true,
        ..OptIns::default()
    };
    add(&p, &["app-deploy"], both, opts()).unwrap();
    let lib = read(&p, "src-tauri/src/lib.rs");
    assert!(lib.contains("ossiframe_mod_app_deploy::commands::setup(app)"));
    assert!(!lib.contains("provisioning::setup(app"), "one engine");
    let (rec, _) = record::read(&p).unwrap();
    assert_eq!(rec.schema, 2);
    assert!(rec.opt_ins.app_deploy && rec.opt_ins.provisioning);
    remove(&p, &["app-deploy"]).unwrap();
    let (rec, _) = record::read(&p).unwrap();
    assert!(
        !rec.opt_ins.app_deploy && !rec.opt_ins.provisioning,
        "opt-ins cleared"
    );
    assert!(!read(&p, "src-tauri/src/lib.rs").contains("app_deploy"));
    assert!(!p.join("src/modules/app-deploy").exists());
    assert_same_managed(&p, &fresh);
    remove(&p, &["linux-audit"]).unwrap();
    assert!(!read(&p, "src-tauri/src/lib.rs").contains("audit_"));
    let _ = fs::remove_dir_all(&b);
}
#[test]
fn schema_1_projects_stay_schema_1_and_keep_their_pin() {
    let b = base("schema1");
    let p = b.join("app");
    let mut r = record_for(&[], OptIns::default());
    r.schema = 1;
    new_project(&p, &r);
    let before = record::read(&p).unwrap().0.source;
    add(&p, &["linux-monitoring"], OptIns::default(), opts()).unwrap();
    let (after, _) = record::read(&p).unwrap();
    assert_eq!(after.schema, 1, "not upgraded silently");
    assert_eq!(after.source, before, "pin unchanged");
    assert!(!read(&p, RECORD_FILE).contains("appDeploy"));
    let _ = fs::remove_dir_all(&b);
}

#[test]
fn a_module_named_like_the_example_operation_still_compiles() {
    // The template once defined a private `struct Uptime`, so a module named "Uptime" (the example in
    // the ossiframe-module skill) generated two items with the same name.
    let source = plan::OssiframeSource::Git {
        rev: "0".repeat(40),
    };
    let files = scaffold("uptime", "Uptime", "uptime", "Uptime", &source).unwrap();
    let (_, lib) = files
        .iter()
        .find(|(path, _)| path == "modules/uptime/src/lib.rs")
        .unwrap();
    let lib = String::from_utf8(lib.clone()).unwrap();
    assert_eq!(lib.matches("pub struct Uptime;").count(), 1);
    assert!(
        !lib.contains("struct Uptime {"),
        "the result type must not reuse the module's name"
    );
}
