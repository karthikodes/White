//! Makes White a tool of the AI programs on this computer, with their own official commands. `white connect` in a terminal
//! and the welcome on the page do the same here: both show the steps first, and these very steps are what is then done.
//!
//! Whether White is there already stands in the settings of each program. They are only read. Asking the program itself
//! takes half a second, and Claude Code would start White for it.

use crate::swap::{Put, put};
use crate::ask::{With, command, find};
use crate::name::{NAME, PROGRAM};
use serde_json::Value;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SKILL: &str = include_str!("../skill/SKILL.md");
/// White as a plugin of Claude Code: its name, before the marketplace it comes from.
const PLUGIN: &str = "white@";

pub struct Program {
    pub with: With,
    /// `None` if it is not on this computer.
    pub path: Option<PathBuf>,
    /// Where it keeps what belongs to this person.
    folder: PathBuf,
    /// Its file with the tools it has.
    settings: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum There {
    Yes,
    No,
    /// It came as a plugin, with everything. A second one would only be in the way.
    Plugin,
}
impl There {
    pub fn word(self) -> &'static str {
        match self {
            There::Yes => "yes",
            There::No => "no",
            There::Plugin => "plugin",
        }
    }
}

/// One thing that connecting does.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// White itself, to a place where it stays.
    Copy { from: PathBuf, to: PathBuf },
    /// Its own command, with these words.
    Run(Vec<String>),
    /// The page that says when a board helps. `new` if there is none yet.
    Write { file: PathBuf, new: bool },
}

#[derive(Debug, PartialEq)]
pub struct Wrong {
    pub why: String,
    /// "again" when trying once more may help, "by hand" when somebody has to look.
    pub next: &'static str,
    /// What to paste into a terminal then, if that helps.
    pub run: String,
}

pub fn own_path() -> Result<String, String> {
    Ok(std::env::current_exe().map_err(|e| e.to_string())?.display().to_string())
}

/// Both, also when they are not here.
pub fn programs() -> [Program; 2] {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let claude = env("CLAUDE_CONFIG_DIR");
    let codex = env("CODEX_HOME").unwrap_or_else(|| home.join(".codex"));
    [
        Program {
            with: With::Claude,
            path: find(With::Claude),
            // Without a folder of its own this one file lies beside the usual folder.
            settings: claude.as_ref().unwrap_or(&home).join(".claude.json"),
            folder: claude.unwrap_or_else(|| home.join(".claude")),
        },
        Program { with: With::Codex, path: find(With::Codex), settings: codex.join("config.toml"), folder: codex },
    ]
}

/// Whether Claude Code has White as a tool of its own, beside the plugin.
pub fn is_tool_of_claude() -> bool {
    programs().iter().any(|p| p.with == With::Claude && p.known().is_some_and(|(_, args)| args.first().is_some_and(|a| a == "mcp")))
}

/// Where a White belongs that came with the plugin and shall serve another program: its own folder goes when the plugin goes.
fn lasting(own: &str) -> Option<PathBuf> {
    let own = Path::new(own);
    let of_plugin = own.ancestors().nth(3).is_some_and(|d| d.ends_with("plugins/data"));
    let home = std::env::var_os("HOME").filter(|h| of_plugin && !h.is_empty())?;
    Some(PathBuf::from(home).join(".local/bin").join(own.file_name()?))
}

/// Words as one would type them.
pub fn typed(words: &[String]) -> String {
    let plain = |w: &String| w.chars().all(|c| c.is_alphanumeric() || "-_./:@\\~+".contains(c)) && !w.is_empty();
    words.iter().map(|w| if plain(w) { w.clone() } else { format!("\"{w}\"") }).collect::<Vec<_>>().join(" ")
}

/// The command and its words that stand under `[mcp_servers.white]` in the settings of Codex.
fn in_toml(text: &str) -> Option<(String, Vec<String>)> {
    let part = text.lines().map(str::trim).skip_while(|l| l.replace('"', "") != format!("[mcp_servers.{PROGRAM}]")).skip(1).take_while(|l| !l.starts_with('['));
    let (mut command, mut args) = (None, vec![]);
    for l in part {
        let Some((key, value)) = l.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else { continue };
        // Its short strings are written like those of JSON, or as they are between single quotes.
        let plain = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')).map(|v| Value::from(v));
        match (key, plain.or_else(|| serde_json::from_str(value).ok())) {
            ("command", Some(Value::String(c))) => command = Some(c),
            ("args", Some(Value::Array(a))) => args = a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
            _ => {}
        }
    }
    Some((command?, args))
}

impl Program {
    pub fn name(&self) -> &'static str {
        self.with.program()
    }
    fn page(&self) -> PathBuf {
        self.folder.join("skills").join(PROGRAM).join("SKILL.md")
    }
    fn json(&self, file: &Path) -> Value {
        std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
    }
    /// The command that starts White for it now, whichever White that is.
    fn known(&self) -> Option<(String, Vec<String>)> {
        if self.with == With::Codex {
            return in_toml(&std::fs::read_to_string(&self.settings).ok()?);
        }
        let v = &self.json(&self.settings)["mcpServers"][PROGRAM];
        let args = v["args"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        Some((v["command"].as_str()?.to_string(), args))
    }
    /// The plugin that is switched on, for example `white@white`.
    fn plugin(&self) -> Option<String> {
        let settings = if self.with == With::Claude { self.json(&self.folder.join("settings.json")) } else { Value::Null };
        settings["enabledPlugins"].as_object()?.iter().find(|(k, on)| k.starts_with(PLUGIN) && **on == true).map(|(k, _)| k.clone())
    }
    fn is_plugin(&self) -> bool {
        self.plugin().is_some()
    }
    fn is_tool(&self, own: &str) -> bool {
        self.known().is_some_and(|(c, a)| c == own && a == ["mcp"])
    }

    /// What is missing, in the order in which it is done. Nothing if White is there with everything.
    pub fn steps(&self, own: &str) -> Vec<Step> {
        if self.is_plugin() {
            return vec![];
        }
        let mut out = vec![];
        let lasts = lasting(own);
        if let Some(to) = lasts.clone().filter(|to| !to.exists()) {
            out.push(Step::Copy { from: own.into(), to });
        }
        let own = &lasts.map_or(own.to_string(), |l| l.display().to_string());
        if !self.is_tool(own) {
            let scope: &[&str] = if self.with == With::Claude { &["--scope", "user"] } else { &[] };
            out.push(Step::Run(["mcp", "add"].iter().chain(scope).chain(&[PROGRAM, "--", own.as_str(), "mcp"]).map(|s| s.to_string()).collect()));
        }
        let there = std::fs::read_to_string(self.page()).ok();
        if there.as_deref() != Some(SKILL) {
            out.push(Step::Write { file: self.page(), new: there.is_none() });
        }
        out
    }
    pub fn there(&self, own: &str) -> There {
        if self.is_plugin() {
            There::Plugin
        } else if self.steps(own).iter().all(|s| matches!(s, Step::Write { new: false, .. })) {
            // Also with a page from an older version, which still works.
            There::Yes
        } else {
            There::No
        }
    }
    /// The steps in words, the commands exactly as they are run.
    pub fn does(&self, own: &str) -> Vec<String> {
        self.steps(own).iter().map(|s| self.say(s)).collect()
    }
    fn say(&self, step: &Step) -> String {
        match step {
            Step::Copy { to, .. } => format!("copies {NAME} to {}", to.display()),
            Step::Run(words) => format!("{} {}", self.with.id(), typed(words)),
            Step::Write { file, new } => format!("{} {}", if *new { "writes" } else { "replaces" }, file.display()),
        }
    }
    /// One line that takes all of it away again.
    pub fn undo(&self) -> String {
        if let Some(p) = self.plugin() {
            return format!("claude plugin uninstall {p}");
        }
        let (scope, page) = (if self.with == With::Claude { " --scope user" } else { "" }, self.page());
        let folder = page.parent().unwrap_or(&page).display();
        let (and, remove) = if cfg!(windows) { ("&", "rmdir /s /q") } else { ("&&", "rm -r") };
        format!("{} mcp remove{scope} {PROGRAM} {and} {remove} \"{folder}\"", self.with.id())
    }

    async fn run(&self, words: &[String]) -> Result<String, Wrong> {
        let path = self.path.as_ref().ok_or(Wrong { why: format!("{} is not on this computer.", self.name()), next: "by hand", run: String::new() })?;
        let mut c = command(path, &std::env::temp_dir());
        c.args(words).stdin(std::process::Stdio::null());
        let out = match tokio::time::timeout(Duration::from_secs(30), c.output()).await {
            Err(_) => return Err(Wrong { why: format!("{} did not answer within 30 seconds.", self.name()), next: "again", run: String::new() }),
            Ok(o) => o.map_err(|e| Wrong { why: format!("{} could not be started: {e}", self.name()), next: "again", run: String::new() })?,
        };
        let said = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
        if out.status.success() {
            return Ok(said(&out.stdout));
        }
        let why = [said(&out.stderr), said(&out.stdout)].into_iter().find(|s| !s.is_empty()).unwrap_or(out.status.to_string());
        Err(Wrong { why, next: "by hand", run: String::new() })
    }

    /// Does the steps that are shown, and no other. Nothing if all of it is there.
    pub async fn connect(&self, own: &str) -> Result<(), Wrong> {
        for step in self.steps(own) {
            match &step {
                Step::Copy { from, to } => {
                    let new = to.with_extension("new");
                    let made = std::fs::create_dir_all(to.parent().unwrap_or(to)).and_then(|()| std::fs::copy(from, &new)).and_then(|_| crate::home::swap(&new, to));
                    made.map_err(|e| Wrong { why: format!("{NAME} could not be copied to {}: {e}", to.display()), next: "again", run: String::new() })?;
                }
                Step::Run(words) => {
                    if let Err(e) = self.run(words).await {
                        // Its settings may be kept in another way one day. Then only the program itself knows.
                        if self.run(&["mcp", "get", PROGRAM].map(String::from)).await.is_ok_and(|s| s.contains(own)) {
                            continue;
                        }
                        // One from another place is in the way. Taking it away is the person's decision.
                        let add = self.say(&step);
                        let (other, run) = self.known().filter(|(c, _)| c != own).map_or((String::new(), add.clone()), |(c, a)| {
                            let remove = format!("{} mcp remove{} {PROGRAM}", self.with.id(), if self.with == With::Claude { " --scope user" } else { "" });
                            (format!(" It starts another {NAME} now: {c} {}. To take this one instead, first remove that: {remove}", a.join(" ")), format!("{remove}\n{add}"))
                        });
                        return Err(Wrong { why: format!("It could not be added. {} says: {}{other}", self.name(), e.why), next: e.next, run });
                    }
                }
                Step::Write { file, .. } => {
                    let made = std::fs::create_dir_all(file.parent().unwrap_or(file)).and_then(|()| {
                        let there = std::fs::read_to_string(file).ok();
                        match put(file, there.as_deref(), SKILL)? {
                            Put::Done { .. } => Ok(()),
                            _ => Err(std::io::Error::other("somebody else is writing it")),
                        }
                    });
                    made.map_err(|e| Wrong { why: format!("{NAME} is a tool of {} now, but the page could not be written: {e}", self.name()), next: "again", run: String::new() })?;
                }
            }
        }
        Ok(())
    }

    /// Whether somebody is signed in there. `None` if it does not say.
    pub async fn is_signed_in(&self) -> Option<bool> {
        let ask: &[&str] = if self.with == With::Claude { &["auth", "status"] } else { &["login", "status"] };
        let mut c = command(self.path.as_ref()?, &std::env::temp_dir());
        c.args(ask).stdin(std::process::Stdio::null());
        let out = tokio::time::timeout(Duration::from_secs(8), c.output()).await.ok()?.ok()?;
        signed_in(self.with, &format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }
}

fn signed_in(with: With, said: &str) -> Option<bool> {
    if with == With::Claude {
        let (from, to) = (said.find('{')?, said.rfind('}')?);
        return serde_json::from_str::<Value>(said.get(from..=to)?).ok()?["loggedIn"].as_bool();
    }
    let low = said.to_lowercase();
    if low.contains("not logged in") { Some(false) } else { low.contains("logged in").then_some(true) }
}

fn yes(question: &str) -> bool {
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    matches!(line.trim().to_lowercase().as_str(), "y" | "yes")
}

/// `white connect`: shows what it would do, and does nothing without a yes in a terminal.
pub async fn connect() -> Result<(), String> {
    let own = own_path()?;
    let all: Vec<Program> = programs().into_iter().filter(|p| p.path.is_some()).collect();
    let asks = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let mut open = 0;
    for p in &all {
        let name = p.name();
        let steps = p.steps(&own);
        if steps.is_empty() {
            let how = if p.there(&own) == There::Plugin { "is there as a plugin" } else { "is connected" };
            println!("{name}: {NAME} {how}. To undo it: {}", p.undo());
            continue;
        }
        println!("{name}");
        for s in &steps {
            match s {
                Step::Copy { to, .. } => println!("  copies {NAME} to a place where it stays:\n    {}", to.display()),
                Step::Run(_) => println!("  adds {NAME} as a tool, for all your projects:\n    {}", p.say(s)),
                Step::Write { file, new } => {
                    let what = if *new { "adds a page that says when a board helps" } else { "replaces the page that says when a board helps with a newer one" };
                    println!("  {what}:\n    {}", file.display());
                }
            }
        }
        if !asks {
            open += 1;
            continue;
        }
        if !yes(&format!("Do this for {name}?")) {
            println!("Nothing was changed.\n");
            continue;
        }
        match p.connect(&own).await {
            Ok(()) => println!("Done. Open a new chat in {name} and say \"use {NAME} for this\". To undo it: {}\n", p.undo()),
            Err(e) => println!("{}\n", e.why),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn program(with: With, name: &str) -> (Program, PathBuf) {
        let d = std::env::temp_dir().join(format!("white-connect-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let settings = d.join(if with == With::Claude { ".claude.json" } else { "config.toml" });
        (Program { with, path: Some(d.join("none")), settings, folder: d.clone() }, d)
    }

    #[test]
    fn what_is_there_is_read_and_only_what_is_missing_is_done() {
        let own = "/Users/sam/My tools/white";
        for with in [With::Claude, With::Codex] {
            let (p, d) = program(with, with.id());
            let page = d.join("skills/white/SKILL.md");
            let scope = if with == With::Claude { "--scope user " } else { "" };
            assert_eq!((p.there(own), p.does(own)), (There::No, vec![format!("{} mcp add {scope}white -- \"{own}\" mcp", with.id()), format!("writes {}", p.page().display())]));
            // Another White is known there: that is not this one.
            let known = |command: &str| match with {
                With::Claude => serde_json::json!({ "userID": "x", "mcpServers": { "white": { "type": "stdio", "command": command, "args": ["mcp"], "env": {} }, "other": { "command": own } } }).to_string(),
                _ => format!("model = \"x\"\n\n[mcp_servers.other]\ncommand = \"{own}\"\nargs = [\"mcp\"]\n\n[mcp_servers.white]\ncommand = {command:?}\nargs = [\"mcp\"]\n\n[projects.x]\ncommand = \"y\"\n"),
            };
            std::fs::write(&p.settings, known("/old/white")).unwrap();
            assert_eq!((p.there(own), p.does(own).len()), (There::No, 2));
            std::fs::write(&p.settings, known(own)).unwrap();
            assert_eq!((p.there(own), p.does(own)), (There::No, vec![format!("writes {}", p.page().display())]));
            std::fs::create_dir_all(page.parent().unwrap()).unwrap();
            std::fs::write(&page, "older").unwrap();
            assert_eq!((p.there(own), p.does(own)), (There::Yes, vec![format!("replaces {}", p.page().display())]));
            std::fs::write(&page, SKILL).unwrap();
            assert_eq!((p.there(own), p.does(own).len()), (There::Yes, 0));
            for broken in ["", "{", "[mcp_servers.white]", "[mcp_servers.white]\ncommand = 5"] {
                std::fs::write(&p.settings, broken).unwrap();
                assert_eq!(p.there(own), There::No, "{broken}");
            }
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn a_plugin_is_enough_and_nothing_is_added_beside_it() {
        let (p, d) = program(With::Claude, "plugin");
        std::fs::write(d.join("settings.json"), r#"{"enabledPlugins":{"white@white":true,"x@y":false}}"#).unwrap();
        assert_eq!((p.there("/w"), p.does("/w").len(), p.undo().as_str()), (There::Plugin, 0, "claude plugin uninstall white@white"));
        std::fs::write(d.join("settings.json"), r#"{"enabledPlugins":{"white@white":false}}"#).unwrap();
        assert_eq!((p.there("/w"), p.does("/w").len()), (There::No, 2));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_plugins_own_white_goes_with_the_plugin_so_others_get_one_that_stays() {
        let home = std::env::var("HOME").unwrap_or_default();
        assert_eq!(lasting("/Users/sam/.claude/plugins/data/white-white/bin/white"), Some(PathBuf::from(&home).join(".local/bin/white")).filter(|_| !home.is_empty()));
        assert_eq!([lasting("/Users/sam/.local/bin/white"), lasting("/x/data/white"), lasting("white")], [None, None, None]);
    }

    #[test]
    fn who_is_signed_in_is_read_from_what_they_say() {
        assert_eq!(signed_in(With::Claude, "{\n  \"loggedIn\": false,\n  \"authMethod\": \"none\"\n}"), Some(false));
        assert_eq!(signed_in(With::Claude, "note\n{\"loggedIn\": true}"), Some(true));
        assert_eq!([signed_in(With::Claude, "unknown command"), signed_in(With::Claude, "} {"), signed_in(With::Codex, "what?")], [None; 3]);
        assert_eq!([signed_in(With::Codex, "Not logged in\n"), signed_in(With::Codex, "Logged in using ChatGPT")], [Some(false), Some(true)]);
    }
}
