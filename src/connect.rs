//! `white connect`: makes White a tool of the AI programs on this computer, with their own official commands. It shows
//! first what it would do, and does nothing without a yes in a terminal.

use crate::ask::{With, command, find};
use crate::name::{NAME, PROGRAM};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

const SKILL: &str = include_str!("../skill/SKILL.md");

struct Program {
    with: With,
    path: PathBuf,
    /// Where it keeps what belongs to this person.
    folder: PathBuf,
}

fn programs() -> Vec<Program> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    [(With::Claude, "CLAUDE_CONFIG_DIR", ".claude"), (With::Codex, "CODEX_HOME", ".codex")]
        .into_iter()
        .filter_map(|(with, var, usual)| Some(Program { with, path: find(with)?, folder: env(var).unwrap_or(home.join(usual)) }))
        .collect()
}

/// Its own command for adding a server that is started as a program.
fn add(with: With, own: &str) -> Vec<String> {
    let scope: &[&str] = if with == With::Claude { &["--scope", "user"] } else { &[] };
    ["mcp", "add"].iter().chain(scope).chain(&[PROGRAM, "--", own, "mcp"]).map(|s| s.to_string()).collect()
}
fn undo(with: With) -> String {
    let scope = if with == With::Claude { " --scope user" } else { "" };
    format!("{} mcp remove{scope} {PROGRAM}", with.id())
}

async fn run(program: &Path, args: &[String]) -> Result<String, String> {
    let mut c = command(program, &std::env::temp_dir());
    c.args(args).stdin(std::process::Stdio::null());
    let out = tokio::time::timeout(std::time::Duration::from_secs(30), c.output()).await.map_err(|_| "it did not answer".to_string())?.map_err(|e| e.to_string())?;
    let said = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if out.status.success() { Ok(said(&out.stdout)) } else { Err([said(&out.stderr), said(&out.stdout)].into_iter().find(|s| !s.is_empty()).unwrap_or(out.status.to_string())) }
}

fn yes(question: &str) -> bool {
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    matches!(line.trim().to_lowercase().as_str(), "y" | "yes")
}

pub async fn connect() -> Result<(), String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
    let all = programs();
    let asks = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let shown = |w: &str| if w.contains(' ') { format!("\"{w}\"") } else { w.to_string() };
    let mut open = 0;
    for p in &all {
        let name = p.with.program();
        let skill = p.folder.join("skills").join(PROGRAM).join("SKILL.md");
        let there = run(&p.path, &["mcp".into(), "get".into(), PROGRAM.into()]).await.is_ok_and(|s| s.contains(&own));
        let known = std::fs::read_to_string(&skill).ok();
        if there && known.as_deref() == Some(SKILL) {
            println!("{name}: {NAME} is connected. To undo it: {}", undo(p.with));
            continue;
        }
        println!("{name}");
        if !there {
            let words: Vec<String> = add(p.with, &own).iter().map(|w| shown(w)).collect();
            println!("  adds {NAME} as a tool, for all your projects:\n    {} {}", p.with.id(), words.join(" "));
        }
        if known.as_deref() != Some(SKILL) {
            let what = if known.is_some() { "replaces the page that says when a board helps with a newer one" } else { "adds a page that says when a board helps" };
            println!("  {what}:\n    {}", skill.display());
        }
        if !asks {
            open += 1;
            continue;
        }
        if !yes(&format!("Do this for {name}?")) {
            println!("Nothing was changed.\n");
            continue;
        }
        if !there {
            // One from another place would be in the way. Its own command says so, in its own words.
            if let Err(e) = run(&p.path, &add(p.with, &own)).await {
                println!("It could not be added. {name} says: {e}\n");
                continue;
            }
        }
        let made = std::fs::create_dir_all(skill.parent().unwrap()).and_then(|()| crate::store::replace(&skill, SKILL));
        match made {
            Ok(_) => println!("Done. Open a new chat in {name} and say \"use {NAME} for this\". To undo it: {}\n", undo(p.with)),
            Err(e) => println!("{NAME} is a tool of {name} now, but the page could not be written: {e}\n"),
        }
    }
    if all.is_empty() {
        println!("I found neither Claude Code nor Codex on this computer.");
    }
    println!("Any other program that speaks MCP over stdin and stdout, such as LM Studio or Cursor, takes this:\n  command: {own}\n  arguments: mcp");
    if open > 0 {
        println!("\nNothing was changed. Run `{PROGRAM} connect` in a terminal to say yes.");
    }
    Ok(())
}
