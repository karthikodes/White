//! Text from elsewhere, read as things for the board: Mermaid flowcharts, lists with bullets or numbers, and
//! our own language. Everything ends up as the same lines the language has.

use crate::chalk::{Details, Line, Link, Mention, Numbered, Read, Reader};
use crate::model::Heads;
use serde_json::{Value, json};
use std::collections::HashMap;

pub struct Pasted {
    pub lines: Vec<Numbered>,
    /// A chart that runs from top to bottom.
    pub down: bool,
}

/// `None` when it is just words.
pub fn read(text: &str, snug: bool) -> Option<Pasted> {
    let text = text.replace("\r\n", "\n");
    if let Some(p) = mermaid(&text) {
        return Some(p);
    }
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if let Some(rows) = rows(&lines) {
        let all = rows.into_iter().enumerate().map(|(k, r)| (k + 1, Ok(Some(read_as(Line::Row(r))))));
        return Some(Pasted { lines: all.collect(), down: false });
    }
    if lines.len() > 1 && lines.iter().all(|l| bullet(l).is_some()) && lines.iter().any(|l| indent(l) > indent(lines[0]) || bullet(l).unwrap().1) {
        return Some(list(&lines));
    }
    own(&text, snug)
}

/// Cells from a spreadsheet, which come with tabs between them, or a table in Markdown.
fn rows(lines: &[&str]) -> Option<Vec<Vec<String>>> {
    let markdown = lines.len() > 1 && lines.iter().all(|l| l.trim().starts_with('|') && l.trim().len() > 2);
    if markdown {
        return Some(lines.iter().filter_map(|l| match crate::chalk::read_line(l) { Ok(Some(Read { line: Line::Row(r), .. })) => Some(r), _ => None }).collect());
    }
    let tabs = lines.len() > 1 && lines.iter().all(|l| l.contains('\t'));
    // Quotes around a cell are only there when it holds a tab or a new line.
    let cell = |c: &str| c.strip_prefix('"').and_then(|c| c.strip_suffix('"')).map_or(c.trim().to_string(), |c| c.replace("\"\"", "\""));
    tabs.then(|| lines.iter().map(|l| l.split('\t').map(cell).collect()).collect())
}

fn own(text: &str, snug: bool) -> Option<Pasted> {
    let mut reader = Reader::default();
    reader.snug = snug;
    let lines = reader.number(text);
    // Prose is full of colons and dashes. Only arrows, sections with something in them or several signs count.
    let of = |f: &dyn Fn(&Read) -> bool| lines.iter().filter(|(_, l)| matches!(l, Ok(Some(r)) if f(r))).count();
    let all = lines.iter().filter(|(_, l)| !matches!(l, Ok(None))).count();
    let arrows = of(&|r| matches!(&r.line, Line::Items(_, l) if !l.is_empty()));
    let sections = of(&|r| matches!(r.line, Line::Section(_)));
    let signs = of(&|r| matches!(&r.line, Line::Items(m, l) if l.is_empty() && (m[0].details.fields.contains_key("kind"))));
    let deep = of(&|r| r.indent > 0);
    let short = text.lines().all(|l| l.chars().count() <= 200);
    let is = short && (arrows > 0 || (sections > 0 && deep > 0) || (signs > 1 && signs * 2 >= all) || (signs == 1 && all == 1));
    is.then_some(Pasted { lines, down: false })
}

// Lists

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

/// The words of a list line, and whether it was numbered.
fn bullet(line: &str) -> Option<(&str, bool)> {
    let t = line.trim_start();
    if let Some(rest) = ["- ", "* ", "+ ", "\u{2022} "].iter().find_map(|b| t.strip_prefix(b)) {
        return Some((rest.trim(), false));
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    let rest = t.get(digits..)?;
    (digits > 0 && digits < 4).then(|| rest.strip_prefix(". ").or(rest.strip_prefix(") "))).flatten().map(|r| (r.trim(), true))
}

fn plain(words: &str) -> Mention {
    // Bold and code marks mean nothing on a board.
    Mention { words: words.into(), exact: true, ..Default::default() }
}
fn read_as(line: Line) -> Read {
    Read { indent: 0, line, notes: vec![] }
}
fn link(label: Option<String>) -> Link {
    Link { heads: Heads::End, dashed: false, back: false, label, details: Details::default() }
}

/// A list inside a list becomes a tree: each line hangs on the one it belongs to. Numbers become steps in a row.
fn list(lines: &[&str]) -> Pasted {
    let mut out: Vec<Numbered> = vec![];
    let mut above: Vec<(usize, Mention)> = vec![];
    let mut before: HashMap<usize, Mention> = HashMap::new();
    for (n, l) in lines.iter().enumerate() {
        let ((words, numbered), deep) = (bullet(l).unwrap(), indent(l));
        let done = words.strip_prefix("[ ] ").map(|w| (w, false)).or(words.strip_prefix("[x] ").or(words.strip_prefix("[X] ")).map(|w| (w, true)));
        let mut m = plain(done.map_or(words, |d| d.0));
        // Two lines may well say the same. Each is a thing of its own.
        m.details.id = Some(format!("line{}", n + 1));
        if let Some((_, done)) = done {
            m.details.fields.extend([("kind".into(), json!("note")), ("meaning".into(), json!("task")), ("done".into(), if done { json!(true) } else { Value::Null })]);
        }
        above.retain(|(d, _)| *d < deep);
        before.retain(|d, _| *d <= deep);
        let named = Mention { words: String::new(), details: Details { id: m.details.id.clone(), ..Default::default() }, under: None, exact: true };
        let from = if numbered { before.get(&deep).cloned().or(above.last().map(|a| a.1.clone())) } else { above.last().map(|a| a.1.clone()) };
        let line = match from {
            Some(from) => Line::Items(vec![from, m], vec![link(None)]),
            None => Line::Items(vec![m], vec![]),
        };
        out.push((n + 1, Ok(Some(read_as(line)))));
        above.push((deep, named.clone()));
        before.insert(deep, named);
    }
    Pasted { lines: out, down: false }
}

// Mermaid

/// The shapes of a node: how it opens, how it closes, and what it is here.
const NODES: &[(&str, &str, &[&str])] = &[
    ("(((", ")))", &["ellipse"]), ("([", "])", &["pill"]), ("[(", ")]", &["db"]), ("((", "))", &["ellipse"]), ("[[", "]]", &["rectangle"]),
    ("{{", "}}", &["pill"]), ("[/", "/]", &["box"]), ("[\\", "\\]", &["box"]), ("[/", "\\]", &["box"]), ("[\\", "/]", &["box"]),
    ("[", "]", &["box"]), ("(", ")", &["box"]), ("{", "}", &["diamond"]), (">", "]", &["note"]),
];

fn clean(label: &str) -> String {
    let l = label.trim();
    let l = l.strip_prefix('"').and_then(|l| l.strip_suffix('"')).unwrap_or(l);
    let l = l.strip_prefix('`').and_then(|l| l.strip_suffix('`')).unwrap_or(l);
    let mut l = l.to_string();
    for (from, to) in [("<br/>", "\n"), ("<br>", "\n"), ("<br />", "\n"), ("\\n", "\n"), ("#quot;", "\""), ("#35;", "#"), ("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("**", "")] {
        l = l.replace(from, to);
    }
    // Other tags only change how it looks there.
    let mut out = String::new();
    let mut rest = l.as_str();
    while let Some(at) = rest.find('<') {
        let tag = rest[at..].find('>').filter(|end| rest[at + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') && *end < 60);
        let end = tag.map_or(at + 1, |e| at + e + 1);
        out.push_str(&rest[..if tag.is_some() { at } else { end }]);
        rest = &rest[end..];
    }
    out + rest
}

struct Edge {
    heads: Heads,
    dashed: bool,
    label: Option<String>,
    length: usize,
}

/// An arrow at the start of `t`: `-->`, `---|text|`, `-- text -->`, `-. text .->`, `==>`, `<-->`, `--x` and so on.
fn edge(t: &str) -> Option<Edge> {
    let b = t.as_bytes();
    let left = matches!(b.first(), Some(b'<')) || (matches!(b.first(), Some(b'o' | b'x')) && matches!(b.get(1), Some(b'-' | b'=')));
    let mut at = usize::from(left);
    let start = at;
    let run = |at: usize| b[at.min(b.len())..].iter().take_while(|c| matches!(c, b'-' | b'=' | b'.' | b'~')).count();
    let first = run(at);
    if first < 2 {
        return None;
    }
    at += first;
    let dashed = t[start..at].contains('.');
    let thick = b[start] == b'=';
    let head = |at: usize| match b.get(at) {
        Some(b'>') => true,
        // `A --o B` has a round end. In `A --open B` the letter is part of a name.
        Some(b'o' | b'x') => b.get(at + 1).is_none_or(|c| c.is_ascii_whitespace() || *c == b'|'),
        _ => false,
    };
    let mut right = head(at);
    let mut label = None;
    if !right && first == 2 {
        // Words inside the arrow: everything up to where it goes on.
        let more = if dashed { "." } else if thick { "==" } else { "--" };
        if let Some(end) = t[at..].find(more).filter(|e| *e > 0 && !t[at..at + e].trim().is_empty()) {
            let again = run(at + end);
            if again >= 2 && !t[at..at + end].contains(['[', '{', ';']) {
                label = Some(clean(&t[at..at + end]));
                at += end + again;
                right = head(at);
            }
        }
    }
    at += usize::from(right);
    if label.is_none() {
        let spaces = t[at..].len() - t[at..].trim_start().len();
        if let Some(rest) = t[at + spaces..].strip_prefix('|') {
            let end = rest.find('|')?;
            label = Some(clean(&rest[..end]));
            at += spaces + end + 2;
        }
    }
    let heads = match (left, right) {
        (true, true) => Heads::Both,
        (false, true) => Heads::End,
        _ => Heads::None,
    };
    Some(Edge { heads, dashed, label: label.filter(|l| !l.is_empty()), length: at })
}

/// A node at the start of `t`: its name, its shape and words if they are given here, and what is left.
fn node(t: &str) -> Option<(String, Option<(String, &'static str)>, &str)> {
    let mut end = 0;
    for (i, c) in t.char_indices() {
        // A dash belongs to a name only when no arrow starts there.
        let name = c.is_alphanumeric() || c == '_' || (c == '-' || c == '.') && i > 0 && edge(&t[i..]).is_none() && !t[i + 1..].starts_with(|c: char| c.is_whitespace());
        if !name {
            break;
        }
        end = i + c.len_utf8();
    }
    if end == 0 {
        return None;
    }
    let (id, mut rest) = t.split_at(end);
    let mut shape = None;
    for (opens, closes, what) in NODES {
        let Some(inside) = rest.strip_prefix(opens) else { continue };
        // Quoted words may contain the closing sign.
        let from = if inside.trim_start().starts_with('"') { inside.find('"').and_then(|a| inside[a + 1..].find('"').map(|b| a + b + 2)).unwrap_or(0) } else { 0 };
        let Some(close) = inside[from..].find(closes).map(|c| c + from) else { continue };
        shape = Some((clean(&inside[..close]), what[0]));
        rest = &inside[close + closes.len()..];
        break;
    }
    // `A:::className`
    if let Some(class) = rest.strip_prefix(":::") {
        rest = class.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '-');
    }
    Some((id.to_string(), shape, rest))
}

fn mermaid(text: &str) -> Option<Pasted> {
    let mut lines = text.lines().enumerate().peekable();
    let mut front = false;
    let down = loop {
        let (_, l) = lines.next()?;
        let l = l.trim();
        if l == "---" {
            front = !front;
            continue;
        }
        if front || l.is_empty() || l.starts_with("```") || l.starts_with("%%") {
            continue;
        }
        let mut words = l.trim_end_matches(';').split_whitespace();
        if !matches!(words.next(), Some("graph" | "flowchart" | "flowchart-elk")) {
            return None;
        }
        break matches!(words.next(), None | Some("TD" | "TB" | "BT"));
    };
    let mut out: Vec<Numbered> = vec![];
    // Words of a node may come after its first use, so they are collected before anything is drawn.
    let mut known: HashMap<String, (String, &'static str)> = HashMap::new();
    let mut statements: Vec<(usize, String)> = vec![];
    for (n, l) in lines {
        let l = l.split("%%").next().unwrap_or("").trim();
        if l.starts_with("```") {
            break;
        }
        // Semicolons separate, unless they stand inside a label.
        let mut depth = 0i32;
        let mut quoted = false;
        let mut one = String::new();
        for c in l.chars() {
            match c {
                '"' => quoted = !quoted,
                '[' | '(' | '{' if !quoted => depth += 1,
                ']' | ')' | '}' if !quoted => depth -= 1,
                ';' if !quoted && depth <= 0 => {
                    statements.push((n + 1, std::mem::take(&mut one)));
                    continue;
                }
                _ => {}
            }
            one.push(c);
        }
        statements.push((n + 1, one));
    }
    let mut groups = 0;
    let mut plan: Vec<(usize, Result<Step, String>)> = vec![];
    for (n, s) in &statements {
        let t = s.trim();
        let first = t.split_whitespace().next().unwrap_or("");
        match first {
            "" | "classDef" | "class" | "style" | "linkStyle" | "click" | "direction" | "accTitle:" | "accDescr:" => continue,
            "end" => {
                plan.push((*n, Ok(Step::End)));
                continue;
            }
            "subgraph" => {
                let rest = t["subgraph".len()..].trim();
                groups += 1;
                // `subgraph id [Title]` may have a space, which a node may not.
                let joined = rest.split_once(char::is_whitespace).filter(|(_, r)| r.trim_start().starts_with('[')).map(|(i, r)| format!("{i}{}", r.trim_start()));
                let rest = joined.as_deref().unwrap_or(rest);
                let (id, words) = match node(rest) {
                    Some((id, Some((words, _)), _)) => (id, words),
                    Some((id, None, "")) => (id.clone(), id),
                    _ => (format!("subgraph{groups}"), clean(rest)),
                };
                known.insert(id.clone(), (words.clone(), "section"));
                plan.push((*n, Ok(Step::Group(id, words))));
                continue;
            }
            _ => {}
        }
        // Nodes joined by &, and arrows between such groups.
        let mut rest = t;
        let mut parts: Vec<Vec<String>> = vec![vec![]];
        let mut edges: Vec<Edge> = vec![];
        let bad = loop {
            let Some((id, shape, after)) = node(rest) else { break Some(format!("I cannot read \"{}\"", rest.chars().take(40).collect::<String>())) };
            if let Some(shape) = shape {
                known.insert(id.clone(), shape);
            }
            parts.last_mut().unwrap().push(id);
            rest = after.trim_start();
            if rest.is_empty() {
                break None;
            }
            if let Some(more) = rest.strip_prefix('&') {
                rest = more.trim_start();
            } else if let Some(e) = edge(rest) {
                rest = rest[e.length..].trim_start();
                edges.push(e);
                parts.push(vec![]);
            } else {
                break Some(format!("I cannot read \"{}\"", rest.chars().take(40).collect::<String>()));
            }
        };
        plan.push((*n, bad.map_or(Ok(Step::Nodes(parts, edges)), Err)));
    }
    let mention = |id: &str| {
        let (words, shape) = known.get(id).cloned().unwrap_or((id.to_string(), "box"));
        let mut details = Details { id: Some(id.to_string()), ..Default::default() };
        match shape {
            "box" | "section" => {}
            shape => details.fields.extend(crate::chalk::shape_fields(shape)),
        }
        Mention { words, details, under: None, exact: true }
    };
    let mut depth = 0;
    for (n, step) in plan {
        let step = match step {
            Ok(s) => s,
            Err(e) => {
                out.push((n, Err(e)));
                continue;
            }
        };
        match step {
            Step::End => depth = 0.max(depth - 1),
            Step::Group(id, words) => {
                let mut m = Mention { words, details: Details { id: Some(id), ..Default::default() }, under: None, exact: true };
                m.details.fields.insert("kind".into(), json!("section"));
                out.push((n, Ok(Some(Read { indent: depth, line: Line::Section(m), notes: vec![] }))));
                depth += 1;
            }
            Step::Nodes(parts, edges) => {
                let mut push = |line: Line| out.push((n, Ok(Some(Read { indent: depth, line, notes: vec![] }))));
                if edges.is_empty() {
                    parts[0].iter().for_each(|id| push(Line::Items(vec![mention(id)], vec![])));
                }
                for (k, e) in edges.iter().enumerate() {
                    for a in &parts[k] {
                        for b in &parts[k + 1] {
                            let l = Link { heads: e.heads, dashed: e.dashed, back: false, label: e.label.clone(), details: Details::default() };
                            push(Line::Items(vec![mention(a), mention(b)], vec![l]));
                        }
                    }
                }
            }
        }
    }
    Some(Pasted { lines: out, down })
}

enum Step {
    Group(String, String),
    End,
    Nodes(Vec<Vec<String>>, Vec<Edge>),
}
