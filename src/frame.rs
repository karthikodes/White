//! Frameworks: known good forms, each one small text file. FRAMEWORKS.md has the rules. This file reads them, hands one
//! to whoever asks, and says what a board still lacks.

mod find;
mod serve;
#[cfg(test)]
mod tests;

pub use find::find;
pub use serve::{command, left, look, offer, routes, rows, words};

use crate::chalk::{Line, norm, read_line};
use crate::change::{distance, short, slug};
use crate::home::true_name;
use crate::house::INSIDE;
use crate::hub::Hub;
use crate::model::{Board, Item, Kind, Meaning};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

/// A form longer than this is two forms.
const LINES: usize = 40;
const TOKENS: usize = 350;
/// Files of people are read each time, so a wrong one must not be a film.
const BYTES: u64 = 16 << 10;

macro_rules! built_in {
    ($($name:literal)+) => { &[$(($name, include_str!(concat!("../frameworks/", $name, ".md")))),+] };
}
/// In the order they are shown.
const BUILT_IN: &[(&str, &str)] = built_in![
    "statement-of-work" "raci"
    "project-charter" "roadmap" "raid-log"
    "decision-record" "options-compared" "swot"
    "product-brief" "user-journey" "story-map" "business-idea"
    "project-map" "c4-context" "c4-container" "deployment-view"
    "data-platform" "data-model" "data-contract" "data-governance"
    "ai-risk" "ai-system-card" "privacy-impact" "threat-model" "cybersecurity"
    "five-whys" "fishbone" "retrospective"
    "swimlanes" "runbook" "incident-review"
];

/// One part of a form, which becomes a section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    /// So many items make it complete, and more than `most` make it hard to read.
    pub least: usize,
    pub most: Option<usize>,
    /// Arrows are expected.
    pub joined: bool,
    pub optional: bool,
    /// Details of the section, such as a colour.
    pub look: String,
    /// The questions this part answers.
    pub ask: Vec<String>,
    /// A small example of its form, as lines.
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form {
    /// The name of its file.
    pub key: String,
    pub name: String,
    pub kind: String,
    pub about: String,
    pub words: Vec<String>,
    pub source: String,
    pub licence: String,
    pub title: String,
    /// What holds for the whole form.
    pub rules: Vec<String>,
    pub parts: Vec<Part>,
    /// Which parts stand in which row, from top to bottom.
    pub rows: Vec<Vec<String>>,
    /// Arrows between parts.
    pub links: Vec<String>,
    /// "built in", or the path of the file.
    pub from: String,
    /// Its words with how much each says, for finding it.
    weights: HashMap<String, f64>,
}

/// What is wrong, with its line. Zero when it is about the whole file.
pub type Wrong = Vec<(usize, String)>;

pub fn has_gap(name: &str) -> bool {
    name.starts_with('<') && name.ends_with('>')
}

/// "(3 to 7, joined)" behind the name of a part.
fn read_count(part: &mut Part, inside: &str) -> Result<(), String> {
    let hint = || format!("I do not understand \"({inside})\". Write how many items it needs, as in (1), (2+) or (3 to 7), and joined or optional");
    for word in inside.split(',').map(str::trim) {
        let number = |t: &str| t.trim().parse::<usize>().map_err(|_| hint());
        match word {
            "optional" => part.optional = true,
            "joined" => part.joined = true,
            w if w.ends_with('+') => part.least = number(&w[..w.len() - 1])?,
            w => match w.split_once(" to ").or(w.split_once('-')) {
                Some((a, b)) => (part.least, part.most) = (number(a)?, Some(number(b)?)),
                None => part.least = number(w)?,
            },
        }
    }
    if part.most.is_some_and(|m| m < part.least) {
        return Err(format!("({inside}) ends with less than it starts with"));
    }
    Ok(())
}

/// "Timeline (2+, joined) [blue]:"
fn read_part(line: &str) -> Result<Part, String> {
    let mut part = Part { least: 1, ..Default::default() };
    let mut name = line.trim_end().trim_end_matches(':').trim_end();
    if let Some((before, look)) = name.strip_suffix(']').and_then(|n| n.rsplit_once('[')) {
        (name, part.look) = (before.trim_end(), look.trim().to_string());
        read_line(&format!("x [{look}]:")).ok().flatten().filter(|r| r.notes.is_empty()).ok_or(format!("I do not know the detail [{look}]"))?;
    }
    if let Some((before, count)) = name.strip_suffix(')').and_then(|n| n.rsplit_once('(')) {
        read_count(&mut part, count)?;
        name = before.trim_end();
    }
    if name.is_empty() {
        return Err("this part has no name".into());
    }
    part.name = name.into();
    Ok(part)
}

const KEYS: &[&str] = &["name", "kind", "use", "words", "rows", "source", "licence"];

/// Reads one file, or says everything that is wrong with it.
pub fn read(key: &str, text: &str) -> Result<Form, Wrong> {
    let mut form = Form { key: key.into(), ..Default::default() };
    let mut wrong: Wrong = vec![];
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines().enumerate().map(|(n, l)| (n + 1, l.trim_end())).skip_while(|(_, l)| l.is_empty());
    if lines.next().is_none_or(|(_, l)| l != "---") {
        return Err(vec![(1, "the file must start with a line ---, then name, kind and use, then --- again".into())]);
    }
    let mut closed = false;
    let mut rows_at = 0;
    for (n, l) in lines.by_ref() {
        if l == "---" {
            closed = true;
            break;
        }
        if l.is_empty() {
            continue;
        }
        let Some((k, v)) = l.split_once(':').map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string())) else {
            wrong.push((n, format!("\"{}\" is not a line like name: Statement of work", short(l, 40))));
            continue;
        };
        match k.as_str() {
            "name" => form.name = v,
            "kind" => form.kind = v.to_lowercase(),
            "use" => form.about = v,
            "words" => form.words = v.split(',').map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect(),
            // `rows: In short | How it works | Where it stands, Next`
            "rows" => {
                rows_at = n;
                let names = |r: &str| r.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect::<Vec<_>>();
                form.rows = v.split('|').map(names).filter(|r| !r.is_empty()).collect();
            }
            "source" => form.source = v,
            "licence" | "license" => form.licence = v,
            _ => {
                let near = KEYS.iter().find(|w| distance(w, &k) <= 2).map_or(format!("Known are {}", KEYS.join(", ")), |w| format!("Did you mean {w}?"));
                wrong.push((n, format!("I do not know \"{k}\". {near}")));
            }
        }
    }
    if !closed {
        wrong.push((0, "the header has no second line ---".into()));
        return Err(wrong);
    }
    for (key, empty) in [("name", form.name.is_empty()), ("kind", form.kind.is_empty()), ("use", form.about.is_empty())] {
        if empty {
            wrong.push((0, format!("the header has no {key}")));
        }
    }
    for (n, l) in lines {
        let deep = l.starts_with([' ', '\t']);
        let t = l.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(words) = t.strip_prefix("//") {
            match form.parts.last_mut().filter(|_| deep) {
                Some(p) => p.ask.push(words.trim().into()),
                None => form.rules.push(words.trim().into()),
            }
        } else if let (false, Some(title)) = (deep, t.strip_prefix("# ")) {
            form.title = title.trim().into();
        } else if !deep && t.ends_with(':') {
            match read_part(t) {
                Ok(p) if form.parts.iter().any(|o| norm(&o.name) == norm(&p.name)) => wrong.push((n, format!("there are two parts \"{}\"", p.name))),
                Ok(p) => form.parts.push(p),
                Err(e) => wrong.push((n, e)),
            }
        } else {
            match (read_line(t), form.parts.last_mut()) {
                (Err(e), _) => wrong.push((n, e)),
                (_, Some(p)) if deep => p.lines.push(l.strip_prefix("  ").unwrap_or(l.trim_start()).into()),
                (_, None) if deep => wrong.push((n, "this line is indented but belongs to no part".into())),
                (Ok(Some(r)), _) if matches!(&r.line, Line::Items(_, links) if !links.is_empty()) => form.links.push(t.into()),
                _ => wrong.push((n, format!("\"{}\" is neither a part, which ends with a colon, nor an arrow between parts", short(t, 40)))),
            }
        }
    }
    if form.parts.is_empty() {
        wrong.push((0, "there is no part. A part is a line that ends with a colon".into()));
    }
    if form.title.is_empty() {
        form.title = form.name.clone();
    }
    for name in form.rows.iter().flatten().map(|r| r.trim_end_matches(crate::page::STACKED)).filter(|r| !form.parts.iter().any(|p| norm(&p.name) == norm(r))) {
        wrong.push((rows_at, format!("the rows name \"{name}\", but there is no such part")));
    }
    form.weights = find::weigh(&form);
    if wrong.is_empty() { Ok(form) } else { Err(wrong) }
}

/// About as many tokens as a language model needs for it.
fn tokens(text: &str) -> usize {
    let (mut n, mut run) = (0, 0);
    for c in text.chars() {
        if c.is_alphanumeric() {
            run += 1;
            // Most words are one token, long ones two.
            n += usize::from(run % 9 == 1);
        } else {
            run = 0;
            n += usize::from(!c.is_whitespace() && c != '/' && c != '>');
        }
    }
    n
}

/// What a file should have as well. It works without.
pub fn advice(form: &Form, text: &str) -> Vec<String> {
    let mut out = vec![];
    let (lines, tokens) = (text.trim().lines().count(), tokens(&form.body()));
    if lines > LINES || tokens > TOKENS {
        out.push(format!("It has {lines} lines and about {tokens} tokens. At most {LINES} and {TOKENS}: a form that needs more is two forms."));
    }
    if form.words.len() < 3 {
        out.push("Give at least three words that people would say when they need it.".into());
    }
    for (what, empty) in [("source", form.source.is_empty()), ("licence", form.licence.is_empty())] {
        if empty {
            out.push(format!("It has no {what}. Say it if others will use this file."));
        }
    }
    out.extend(form.parts.iter().filter(|p| p.ask.is_empty() && p.lines.is_empty()).map(|p| format!("The part \"{}\" asks nothing. Add a // line with its question.", p.name)));
    out
}

impl Part {
    /// Its question in plain words, for an empty part on the board. Where there is only an example, that says it.
    pub fn question(&self) -> String {
        let plain = |l: &String| l.trim_start_matches(|c: char| !c.is_alphanumeric()).replace(['<', '>'], "");
        if self.ask.is_empty() { self.lines.iter().map(plain).collect::<Vec<_>>().join(". ") } else { self.ask.join(" ") }
    }
}

impl Form {
    /// The form as an agent reads it: Chalk that can be sent back as soon as it is filled in.
    pub fn body(&self) -> String {
        let mut out = vec![format!("# {}", self.title)];
        out.extend(self.rules.iter().map(|r| format!("// {r}")));
        for p in &self.parts {
            let look = if p.look.is_empty() { String::new() } else { format!(" [{}]", p.look) };
            out.push(format!("{}{look}:", p.name));
            let mut count = match (p.least, p.most) {
                (a, Some(b)) => format!("{a} to {b} items"),
                (0 | 1, None) => String::new(),
                (a, None) => format!("{a} or more items"),
            };
            if p.joined {
                count += if count.is_empty() { "joined by arrows" } else { ", joined by arrows" };
            }
            if p.optional {
                count = "if there is something to say".into();
            }
            let ask = p.ask.join(" ");
            let ask = [ask, count].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>();
            if !ask.is_empty() {
                out.push(format!("  // {}", if ask.len() == 2 { format!("{} ({})", ask[0], ask[1]) } else { ask[0].clone() }));
            }
            out.extend(p.lines.iter().map(|l| format!("  {l}")));
        }
        out.extend(self.links.iter().cloned());
        out.join("\n")
    }

    /// Only the title and the empty parts, for a person who starts with it.
    pub fn start(&self) -> String {
        let look = |p: &Part| if p.look.is_empty() { String::new() } else { format!(" [{}]", p.look) };
        let parts = self.parts.iter().filter(|p| !has_gap(&p.name)).map(|p| format!("{}{}:", p.name, look(p)));
        [format!("# {}", self.title)].into_iter().chain(parts).collect::<Vec<_>>().join("\n")
    }

    /// Everything in `<...>`, which somebody has to replace.
    fn gaps(&self) -> HashSet<String> {
        let mut out = HashSet::new();
        for t in [&self.title].into_iter().chain(self.parts.iter().flat_map(|p| p.lines.iter().chain([&p.name]))).chain(&self.links) {
            let mut rest = t.as_str();
            while let Some((_, after)) = rest.split_once('<') {
                let Some((gap, after)) = after.split_once('>') else { break };
                if gap.starts_with(char::is_alphabetic) {
                    out.insert(format!("<{gap}>"));
                }
                rest = after;
            }
        }
        out
    }
}

/// All forms: built in, this person's, this project's. The later one wins when two files have the same name.
pub struct Library {
    pub forms: Vec<Arc<Form>>,
    /// Files that could not be read, and why.
    pub broken: Vec<String>,
}

static OURS: LazyLock<Vec<Arc<Form>>> = LazyLock::new(|| {
    let read = |(key, text): &(&str, &str)| Form { from: "built in".into(), ..read(key, text).unwrap_or_else(|e| panic!("frameworks/{key}.md: {e:?}")) };
    BUILT_IN.iter().map(read).map(Arc::new).collect()
});

/// The folder for them, among the person's boards and in the `.white` of a project.
pub const FORMS: &str = "frameworks";

/// Where this person keeps theirs.
pub fn own_folder() -> Option<PathBuf> {
    Some(crate::home::boards()?.join(FORMS))
}

/// The nearest `.white/frameworks` above a folder.
pub fn project_folder(near: &Path) -> Option<PathBuf> {
    near.ancestors().map(|a| a.join(INSIDE).join(FORMS)).find(|p| p.is_dir())
}

/// The frameworks in a folder, in order. In a project, links that lead out of it are left alone: a repository from
/// somebody else could have them point at anything on this computer.
fn files(folder: &Path, project: bool) -> Vec<PathBuf> {
    let real = folder.parent().and_then(|p| true_name(p).ok()).map(|p| p.join(FORMS));
    let ours = |f: &PathBuf| !project || true_name(f).is_ok_and(|c| c.parent() == real.as_deref());
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.retain(|f| f.extension().is_some_and(|e| e == "md") && f.file_stem().is_none_or(|s| !s.eq_ignore_ascii_case("readme")) && ours(f));
    all.sort();
    all
}

fn one_file(path: &Path) -> Result<Form, String> {
    let shown = path.display();
    let size = std::fs::metadata(path).map_err(|e| format!("{shown}: {e}"))?.len();
    if size > BYTES {
        return Err(format!("{shown}: {} KB is too much for a form", size >> 10));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
    let key = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_lowercase());
    let line = |(n, m): &(usize, String)| if *n == 0 { m.clone() } else { format!("line {n}: {m}") };
    let form = read(&key, &text).map_err(|w| format!("{shown}: {}", w.iter().map(line).collect::<Vec<_>>().join(". ")))?;
    Ok(Form { from: shown.to_string(), ..form })
}

impl Library {
    pub fn of(own: Option<&Path>, project: Option<&Path>) -> Library {
        let mut all = Library { forms: OURS.clone(), broken: vec![] };
        for (folder, project) in own.map(|f| (f, false)).into_iter().chain(project.map(|f| (f, true))) {
            for f in files(folder, project) {
                match one_file(&f) {
                    Ok(form) => match all.forms.iter_mut().find(|o| o.key == form.key) {
                        Some(old) => *old = Arc::new(form),
                        None => all.forms.push(Arc::new(form)),
                    },
                    Err(e) => all.broken.push(e),
                }
            }
        }
        all
    }

    /// For a page: what its project shares. If the page is kept elsewhere, that of the folder it is about.
    pub fn of_page(hub: &Hub) -> Library {
        let project = hub.file().parent().and_then(project_folder).or_else(|| project_folder(hub.about.get()?));
        Library::of(own_folder().as_deref(), project.as_deref())
    }
    /// For the folder somebody works in on the command line.
    pub fn here() -> Library {
        let project = std::env::current_dir().ok().and_then(|h| project_folder(&h));
        Library::of(own_folder().as_deref(), project.as_deref())
    }

    pub fn get(&self, key: &str) -> Option<&Arc<Form>> {
        self.forms.iter().find(|f| f.key == key)
    }

    /// The kinds in the order of the list, each with its forms.
    pub fn kinds(&self) -> Vec<(&str, Vec<&Arc<Form>>)> {
        let mut out: Vec<(&str, Vec<&Arc<Form>>)> = vec![];
        for f in &self.forms {
            match out.iter_mut().find(|(k, _)| *k == f.kind) {
                Some((_, list)) => list.push(f),
                None => out.push((&f.kind, vec![f])),
            }
        }
        out
    }
}

// What a board still lacks

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Is {
    Done,
    /// Nothing in it, or not there at all.
    Empty,
    /// Something, but not enough, or no arrows where they are expected.
    Thin,
    /// Somebody has to answer a question first.
    Waiting,
}

#[derive(Debug)]
pub struct Stand {
    pub part: usize,
    pub is: Is,
    /// Its section on the board. Several, where the form leaves the name open.
    pub sections: Vec<String>,
    pub items: usize,
    pub open: usize,
    /// What the person calls it: the name of the part, or of its sections where the form leaves the name open.
    pub name: String,
}

/// How far a board is with its form.
#[derive(Debug)]
pub struct Standing {
    pub parts: Vec<Stand>,
    /// `<...>` that nobody has replaced.
    pub gaps: Vec<String>,
}

/// The name of a section without what people like to add: "1. Goal (one sentence)".
pub fn bare(words: &str) -> String {
    let low = norm(words);
    let t = low.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['.', ')']).trim();
    let t = if t.is_empty() { low.as_str() } else { t };
    let t = t.split_once(" (").map_or(t, |(b, _)| b);
    t.trim_end_matches([':', '.', '?']).trim().to_string()
}

/// "Goal" and "Goal of the project", or a typing mistake.
pub fn alike(a: &str, b: &str) -> bool {
    let starts = |long: &str, short: &str| long.strip_prefix(short).is_some_and(|r| r.starts_with([' ', ':', ',']));
    starts(a, b) || starts(b, a) || a.chars().count().min(b.chars().count()) > 5 && distance(a, b) <= 2
}

pub fn standing(form: &Form, board: &Board, title: &str) -> Standing {
    // A table with the name of a part is that part. In a section it is one of the things there.
    let holds = |i: &&Item| i.kind == Kind::Section || i.kind == Kind::Table && !crate::chalk::called(i).is_empty() && board.parent(&i.id).is_none();
    let sections: Vec<(&Item, String)> = board.in_order().into_iter().filter(holds).map(|i| (i, bare(i.text.split('\n').next().unwrap_or("")))).collect();
    let mut taken: HashSet<&str> = HashSet::new();
    let mut found: Vec<Vec<&Item>> = vec![vec![]; form.parts.len()];
    // Exact names first, so a similar one cannot take the place of the right one.
    for exact in [true, false] {
        for (n, p) in form.parts.iter().enumerate().filter(|(_, p)| !has_gap(&p.name)) {
            let want = bare(&p.name);
            if found[n].is_empty() {
                let fits = |(i, name): &&(&Item, String)| !taken.contains(i.id.as_str()) && if exact { *name == want } else { alike(name, &want) };
                if let Some((i, _)) = sections.iter().find(fits) {
                    taken.insert(&i.id);
                    found[n].push(i);
                }
            }
        }
    }
    // A part with an open name takes what is left, but not what lies inside another part.
    if let Some(open) = form.parts.iter().position(|p| has_gap(&p.name)) {
        let inside: HashSet<String> = found.iter().flatten().flat_map(|s| board.contents(&s.id)).collect();
        let left = sections.iter().filter(|(i, _)| !taken.contains(i.id.as_str()) && !inside.contains(&i.id));
        found[open] = left.filter(|(i, _)| i.kind == Kind::Table || board.contents(&i.id).iter().any(|c| board.items[c].is_solid())).map(|(i, _)| *i).collect();
    }
    let parts = form.parts.iter().zip(&found).enumerate().map(|(n, (p, found))| {
        let itself = found.iter().filter(|s| s.kind == Kind::Table).map(|s| s.id.clone());
        let inside: HashSet<String> = found.iter().flat_map(|s| board.contents(&s.id)).chain(itself).collect();
        let solid = inside.iter().filter_map(|i| board.get(i)).filter(|i| i.is_solid() && i.kind != Kind::Section && !i.text.trim().is_empty());
        let wants_questions = p.lines.iter().any(|l| l.trim_start().starts_with("? "));
        let (open, items): (Vec<&Item>, Vec<&Item>) =
            solid.partition(|i| i.kind == Kind::Note && i.meaning == Some(Meaning::Question) && i.done != Some(true) && !wants_questions);
        let touches = |e: &Option<String>| e.as_ref().is_some_and(|e| inside.contains(e) || found.iter().any(|s| s.id == *e));
        let joined = !p.joined || board.arrows().any(|a| touches(&a.from) || touches(&a.to));
        // Each row of a table says one thing.
        let says = |i: &&Item| if i.kind == Kind::Table { i.text.split('\n').count().saturating_sub(2).max(1) } else { 1 };
        let count = if has_gap(&p.name) { found.len() } else { items.iter().map(says).sum() };
        let is = match (count, open.len()) {
            (0, 0) => Is::Empty,
            (c, _) if c >= p.least && joined => Is::Done,
            (_, 0) => Is::Thin,
            _ => Is::Waiting,
        };
        let asks = |s: &&&Item| open.is_empty() || board.contents(&s.id).iter().any(|c| open.iter().any(|o| o.id == *c));
        let name = if has_gap(&p.name) && !found.is_empty() { found.iter().filter(asks).map(|s| s.text.clone()).collect::<Vec<_>>().join(", ") } else { p.name.clone() };
        Stand { part: n, is, sections: found.iter().map(|s| s.id.clone()).collect(), items: count, open: open.len(), name }
    });
    let parts = parts.collect();
    let text = |gap: &String| title.contains(gap) || board.items.values().any(|i| i.text.contains(gap));
    let mut gaps: Vec<String> = form.gaps().into_iter().filter(text).collect();
    gaps.sort();
    Standing { parts, gaps }
}

impl Standing {
    /// Complete parts, and how many there are. What is optional is not counted.
    pub fn done(&self, form: &Form) -> (usize, usize) {
        let must = self.parts.iter().filter(|s| !form.parts[s.part].optional);
        let of = must.clone().count();
        (must.filter(|s| s.is == Is::Done).count(), of)
    }

    /// How much of the form can be recognised on the board, from 0 to 1.
    pub fn share(&self, form: &Form) -> f64 {
        let must: Vec<&Stand> = self.parts.iter().filter(|s| !form.parts[s.part].optional).collect();
        must.iter().filter(|s| !s.sections.is_empty()).count() as f64 / must.len().max(1) as f64
    }

    /// "Statement of work: 6 of 8 parts. Empty: Not included, Accepted when."
    pub fn line(&self, form: &Form) -> String {
        let (done, of) = self.done(form);
        let mut out = if done == of { format!("{}: all {of} parts are there.", form.name) } else { format!("{}: {done} of {of} parts.", form.name) };
        let list = |f: &dyn Fn(&Stand, &Part) -> Option<String>| self.parts.iter().filter_map(|s| f(s, &form.parts[s.part])).collect::<Vec<_>>().join(", ");
        let empty = list(&|s, p| (s.is == Is::Empty && !p.optional).then(|| s.name.clone()));
        let thin = list(&|s, p| {
            let why = if s.items < p.least { format!("{} of {}", s.items, p.least) } else { "no arrows".into() };
            (s.is == Is::Thin && !p.optional).then(|| format!("{} ({why})", s.name))
        });
        let full = list(&|s, p| p.most.filter(|m| s.items > *m).map(|m| format!("{} ({}, at most {m} is easy to read)", s.name, s.items)));
        let open = list(&|s, _| (s.open > 0).then(|| s.name.clone()));
        for (what, list) in [("Empty", empty), ("Needs more", thin), ("Too full", full), ("Waits for an answer", open), ("Still to replace", self.gaps.join(", "))] {
            if !list.is_empty() {
                out += &format!(" {what}: {list}.");
            }
        }
        out
    }
}

// Save as framework

/// Which sections stand next to each other, if that can be said in a line.
fn rows_of(sections: &[&Item], flat: &dyn Fn(&str) -> String) -> Option<String> {
    let mut all: Vec<&&Item> = sections.iter().collect();
    all.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut rows: Vec<(f64, Vec<&&Item>)> = vec![];
    for s in all {
        match rows.last_mut().filter(|r| (s.y - r.0).abs() < 40.0) {
            Some(r) => r.1.push(s),
            None => rows.push((s.y, vec![s])),
        }
    }
    rows.iter_mut().for_each(|r| r.1.sort_by(|a, b| a.x.total_cmp(&b.x)));
    let names: Vec<Vec<String>> = rows.iter().map(|r| r.1.iter().map(|s| flat(&s.text)).collect()).collect();
    let plain = names.iter().flatten().all(|n| !n.contains([',', '|', '(', '[', '<', ':'])) && names.iter().flatten().map(|n| norm(n)).collect::<HashSet<_>>().len() == sections.len();
    plain.then(|| names.iter().map(|r| r.join(", ")).collect::<Vec<_>>().join(" | "))
}

/// A new form from a good board: sections become parts, items become the questions. `form` is what the board was made with.
pub fn from_board(board: &Board, title: &str, name: &str, form: Option<&Form>) -> Result<String, String> {
    let sections: Vec<&Item> = board.in_order().into_iter().filter(|i| i.kind == Kind::Section && !i.text.trim().is_empty() && board.parent(&i.id).is_none()).collect();
    if sections.is_empty() {
        return Err("This board has no sections with a name. They become the parts of a framework.".into());
    }
    let flat = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ").replace(['\u{2013}', '\u{2014}'], ",");
    let name = flat(name);
    let words: Vec<String> = norm(&name).split(' ').filter(|w| w.len() > 2).map(str::to_string).collect();
    let mut out = vec![
        "---".to_string(),
        format!("name: {name}"),
        format!("kind: {}", form.map_or("own", |f| &f.kind)),
        format!("use: {}", form.map_or(format!("Made from the board \"{}\". Say here what it is good for", flat(title)), |f| f.about.clone())),
        format!("words: {}", form.map(|f| f.words.clone()).unwrap_or(words).join(", ")),
        "---".into(),
        format!("# {name}: <what it is about>"),
    ];
    if let Some(rows) = rows_of(&sections, &flat) {
        out.insert(5, format!("rows: {rows}"));
    }
    let known = form.map(|f| (f, standing(f, board, title)));
    let mut seen: HashSet<String> = HashSet::new();
    for s in sections {
        let part = flat(&s.text).replace('(', ", ").replace([')', '[', ']', '<', '>'], "").replace(" ,", ",");
        let part = part.trim().trim_end_matches(':').to_string();
        if part.is_empty() || !seen.insert(norm(&part)) {
            continue;
        }
        let inside = board.contents(&s.id);
        let items: Vec<&Item> = board.in_order().into_iter().filter(|i| inside.contains(&i.id) && i.is_solid() && i.kind != Kind::Section && !i.text.trim().is_empty()).collect();
        let within = |e: &Option<String>| e.as_ref().is_some_and(|e| inside.contains(e));
        let joined = if board.arrows().any(|a| within(&a.from) && within(&a.to)) { ", joined" } else { "" };
        out.push(format!("{part} ({}+{joined}):", items.len().clamp(1, 2)));
        let asked = known.as_ref().and_then(|(f, k)| k.parts.iter().find(|p| p.sections.contains(&s.id)).map(|p| f.parts[p.part].ask.clone()));
        match asked.filter(|a| !a.is_empty()) {
            Some(ask) => out.extend(ask.iter().map(|a| format!("  // {a}"))),
            // Enough to see what belongs here. The file must stay short.
            None => out.extend(items.iter().take(2).map(|i| format!("  // {}", short(&flat(&i.text), 110)))),
        }
    }
    Ok(out.join("\n") + "\n")
}

/// Writes a new form and never over an old one.
pub fn save(folder: &Path, name: &str, text: &str) -> Result<PathBuf, String> {
    let key: Vec<String> = name.split_whitespace().take(6).map(slug).collect();
    let path = folder.join(format!("{}.md", key.join("-")));
    if path.exists() {
        return Err(format!("There is a framework {} already. Give this one another name.", path.display()));
    }
    std::fs::create_dir_all(folder).and_then(|()| crate::store::replace(&path, text)).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(path)
}
