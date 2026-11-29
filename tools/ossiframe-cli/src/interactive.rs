//! `new --interactive`: plain line prompts (no prompt library). Every
//! opt-in needs a typed `yes`, and the equivalent non-interactive command is
//! shown before anything is written.
use crate::{NewArgs, plan, shell_quote};
use std::io::{BufRead, IsTerminal, Write};
type R<T> = Result<T, String>;
/// Whether an opt-in is needed, its flag, what it allows, and how to set it.
type Ask = (bool, &'static str, &'static str, fn(&mut NewArgs));
pub fn ask(defaults: NewArgs) -> R<NewArgs> {
    if !std::io::stdin().is_terminal() {
        return Err("--interactive needs a terminal; pass the options instead".into());
    }
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    ask_with(&mut input, &mut std::io::stdout(), defaults)
}
fn line(r: &mut dyn BufRead, w: &mut dyn Write, prompt: &str) -> R<String> {
    write!(w, "{prompt}").map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())?;
    let mut s = String::new();
    if r.read_line(&mut s).map_err(|e| e.to_string())? == 0 {
        return Err("cancelled".into());
    }
    Ok(s.trim().to_owned())
}
fn yes(r: &mut dyn BufRead, w: &mut dyn Write, prompt: &str) -> R<bool> {
    Ok(line(r, w, prompt)? == "yes")
}
pub fn ask_with(r: &mut dyn BufRead, w: &mut dyn Write, mut a: NewArgs) -> R<NewArgs> {
    let out = |w: &mut dyn Write, s: &str| writeln!(w, "{s}").map_err(|e| e.to_string());
    if a.dir.is_none() {
        a.dir = Some(line(r, w, "Directory for the new app: ")?.into());
    }
    if a.name.is_none() {
        a.name = Some(line(r, w, "Product name (for example Acme Ops): ")?);
    }
    if a.identifier.is_none() {
        a.identifier = Some(line(
            r,
            w,
            "App identifier (for example dev.example.acme): ",
        )?);
    }
    if a.preset.is_none() {
        out(
            w,
            "Presets (module lists only; opt-ins are asked separately):",
        )?;
        for (n, d, ids) in plan::PRESETS {
            out(
                w,
                &format!(
                    "  {n:9} {d}: {}",
                    if ids.is_empty() {
                        "none".into()
                    } else {
                        ids.join(", ")
                    }
                ),
            )?;
        }
        let p = line(r, w, "Preset [minimal]: ")?;
        a.preset = Some(if p.is_empty() { "minimal".into() } else { p });
    }
    if a.modules.is_empty() {
        let m = line(r, w, "Extra modules, comma separated (see `list`) [none]: ")?;
        a.modules = m
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
    }
    // Which opt-ins the selection needs.
    let mut ids =
        plan::preset(a.preset.as_deref().unwrap_or("minimal")).map_err(|e| e.to_string())?;
    ids.extend(crate::validate::parse_modules(&a.modules).map_err(|e| e.to_string())?);
    let modules =
        plan::resolve_modules(&plan::catalog(), &ids, false).map_err(|e| e.to_string())?;
    let has = |f: fn(&plan::CatalogEntry) -> bool| modules.iter().any(|m| f(&m.entry));
    let asks: [Ask; 5] = [
        (
            has(|e| e.privileged),
            "--enable-provisioning",
            "runs commands as root on servers through sudo -n",
            |a| a.opt_in.enable_provisioning = true,
        ),
        (
            has(|e| e.terminal),
            "--enable-terminal",
            "opens an interactive shell on servers; commands run unreviewed as the SSH user",
            |a| a.opt_in.enable_terminal = true,
        ),
        (
            has(|e| e.files),
            "--enable-files",
            "browses and downloads files over SFTP as the SSH user",
            |a| a.opt_in.enable_files = true,
        ),
        (
            has(|e| e.app_deploy),
            "--enable-app-deploy",
            "creates, deploys and removes applications with deploy keys and environment secrets",
            |a| a.opt_in.enable_app_deploy = true,
        ),
        (
            has(|e| e.tunnels),
            "--enable-tunnels",
            "forwards local ports to the server's network; clients through a tunnel can change remote services",
            |a| a.opt_in.enable_tunnels = true,
        ),
    ];
    for (needed, flag, what, set) in asks {
        if needed {
            out(w, &format!("\nThe selection needs {flag}: it {what}."))?;
            if !yes(r, w, &format!("Type yes to allow it ({flag}): "))? {
                return Err(format!(
                    "cancelled: the selection needs {flag}; remove those modules or allow it"
                ));
            }
            set(&mut a);
        }
    }
    if a.opt_in.enable_files
        && yes(
            r,
            w,
            "Also allow file changes (upload, new folder, rename, move, delete)? Type yes, or press Enter for read-only: ",
        )?
    {
        a.opt_in.enable_file_write = true;
    }
    out(w, &format!("\nEquivalent command:\n  {}\n", equivalent(&a)))?;
    if !yes(r, w, "Generate now? Type yes: ")? {
        return Err("cancelled; nothing was written".into());
    }
    Ok(a)
}
/// The non-interactive command for the same inputs.
pub fn equivalent(a: &NewArgs) -> String {
    let mut s = String::from("cargo run -p ossiframe-cli -- new");
    let q = |v: &str| shell_quote(v);
    if let Some(d) = &a.dir {
        s.push_str(&format!(" {}", q(&d.to_string_lossy())));
    }
    if let Some(n) = &a.name {
        s.push_str(&format!(" --name {}", q(n)));
    }
    if let Some(i) = &a.identifier {
        s.push_str(&format!(" --identifier {}", q(i)));
    }
    if let Some(p) = a.preset.as_deref().filter(|p| *p != "minimal") {
        s.push_str(&format!(" --preset {}", q(p)));
    }
    if !a.modules.is_empty() {
        s.push_str(&format!(" --modules {}", q(&a.modules.join(","))));
    }
    for (on, flag) in [
        (a.opt_in.enable_provisioning, "--enable-provisioning"),
        (a.opt_in.enable_terminal, "--enable-terminal"),
        (a.opt_in.enable_files, "--enable-files"),
        (a.opt_in.enable_file_write, "--enable-file-write"),
        (a.opt_in.enable_tunnels, "--enable-tunnels"),
        (a.opt_in.enable_app_deploy, "--enable-app-deploy"),
    ] {
        if on {
            s.push(' ');
            s.push_str(flag);
        }
    }
    s
}
#[cfg(test)]
mod tests {
    use super::*;
    fn run(script: &str) -> R<NewArgs> {
        let mut input = std::io::Cursor::new(script.as_bytes().to_vec());
        let mut out = Vec::new();
        ask_with(&mut input, &mut out, NewArgs::default())
    }
    #[test]
    fn prompts_fill_inputs_and_show_the_command() {
        let a = run("/tmp/acme\nAcme Ops\ndev.example.acme\nobserve\n\nyes\n").unwrap();
        assert_eq!(a.preset.as_deref(), Some("observe"));
        assert!(!a.opt_in.enable_terminal);
        let cmd = equivalent(&a);
        assert!(
            cmd.contains("--preset observe") && cmd.contains("--name 'Acme Ops'"),
            "{cmd}"
        );
    }
    #[test]
    fn every_opt_in_needs_a_typed_yes() {
        // connect needs terminal, files and tunnels; file write is optional.
        let a = run("/tmp/a\nA\na.b\nconnect\n\nyes\nyes\nyes\n\nyes\n").unwrap();
        assert!(a.opt_in.enable_terminal && a.opt_in.enable_files && a.opt_in.enable_tunnels);
        assert!(!a.opt_in.enable_file_write);
        let err = run("/tmp/a\nA\na.b\nconnect\n\ny\n").unwrap_err();
        assert!(err.contains("--enable-terminal"), "{err}");
        assert!(
            run("/tmp/a\nA\na.b\nminimal\n\nno\n")
                .unwrap_err()
                .contains("nothing was written")
        );
        assert!(run("/tmp/a\n").unwrap_err().contains("cancelled"));
    }
}
