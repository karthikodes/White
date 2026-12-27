//! The outline as Markdown, with flows as Mermaid, which GitHub and many others draw.

use super::Page;
use super::outline::{self, Block, Line, Part, Point};
use crate::model::{Board, Heads, Item, Kind, Meaning, Shape, Style};
use crate::rich::{Lead, Mark};
use std::fmt::Write;

pub fn write(pages: &[Page], title: &str) -> String {
    let parts = outline::read(pages, title);
    let mut out = format!("# {}\n", clean(title));
    for p in &parts {
        part(&mut out, p, 1);
    }
    let open = outline::open(&parts);
    if !open.is_empty() {
        out.push_str("\n## Still open\n");
        for (m, list) in open {
            let _ = writeln!(out, "\n**{}**\n", outline::many(m));
            for (place, p) in list {
                let all: Vec<String> = p.name.iter().chain(&p.lines).map(outline::plain).collect();
                let _ = writeln!(out, "- {}{}{}", if m == Meaning::Task { "[ ] " } else { "" }, clean(&all.join(", ")), if place.is_empty() { String::new() } else { format!(" ({})", clean(&place)) });
            }
        }
    }
    out
}
fn part(out: &mut String, p: &Part, depth: usize) {
    if !p.under.is_empty() {
        let _ = writeln!(out, "\n{}", p.under.iter().map(inline).collect::<Vec<_>>().join("  \n"));
    }
    for b in &p.blocks {
        out.push('\n');
        match b {
            Block::Words(lines, _) => lines.iter().for_each(|l| { let _ = writeln!(out, "{}", led(l, 0)); }),
            Block::Points(all) => all.iter().for_each(|i| point(out, i)),
            Block::Flow { chains, .. } => chains.iter().for_each(|c| { let _ = writeln!(out, "- {}", clean(c)); }),
            Block::Picture(i) => { let _ = writeln!(out, "*Picture: {}*", clean(&outline::called(i))); }
            Block::Table { name, rows, .. } | Block::Chart { name, rows, .. } => {
                let sides = if let Block::Table { sides, .. } = b { sides.as_slice() } else { &[] };
                if !name.is_empty() && *name != p.name {
                    let _ = writeln!(out, "**{}**\n", clean(name));
                }
                for (n, r) in rows.iter().enumerate() {
                    let _ = writeln!(out, "| {} |", r.iter().map(|c| inline(&outline::line(c)).replace('|', "\\|")).collect::<Vec<_>>().join(" | "));
                    if n == 0 {
                        let _ = writeln!(out, "|{}", (0..r.len()).map(|k| format!(" {} |", sides.get(k).map_or("---", |s| s.dashes()))).collect::<String>());
                    }
                }
            }
        }
    }
    for q in &p.parts {
        // Loose things after a section do not belong to it.
        let _ = if q.name.is_empty() { writeln!(out, "\n---") } else { writeln!(out, "\n{} {}", "#".repeat((depth + 1).min(6)), clean(&q.name)) };
        part(out, q, q.below(depth));
    }
}
fn point(out: &mut String, p: &Point) {
    if p.only_a_list() {
        // Or it would go on with the numbers of a list right above.
        if !out.ends_with("\n\n") {
            out.push('\n');
        }
        p.lines.iter().for_each(|l| { let _ = writeln!(out, "{}", led(l, 0)); });
        return;
    }
    let mut words = String::new();
    if p.meaning == Some(Meaning::Task) || p.done.is_some() {
        words.push_str(if p.done == Some(true) { "[x] " } else { "[ ] " });
    }
    let sign = outline::sign(p.meaning);
    if !sign.is_empty() {
        let _ = write!(words, "**{sign}:** ");
    }
    let far = outline::far(p.state);
    let far = if far.is_empty() { String::new() } else { format!(" *({far})*") };
    let mut rest = p.lines.iter();
    match &p.name {
        // Bold is for a name with something under it.
        Some(n) if p.lines.is_empty() => { let _ = write!(words, "{}{far}", inline(n)); }
        Some(n) => { let _ = write!(words, "**{}**{far}", clean(&outline::plain(n))); }
        None if p.listed() => words.push_str(far.trim_start()),
        None => { let _ = write!(words, "{}{far}", rest.next().map(|l| led(l, 0)).unwrap_or_default()); }
    }
    let _ = writeln!(out, "- {}", words.trim_end());
    rest.for_each(|l| { let _ = writeln!(out, "{}", if l.lead.is_some() { led(l, 1) } else { format!("  {}", inline(l)) }); });
}
fn led(l: &Line, deeper: usize) -> String {
    let lead = match &l.lead {
        None => return inline(l),
        Some(Lead::Dot) => "- ".to_string(),
        Some(Lead::Check(d)) => format!("- [{}] ", if *d { "x" } else { " " }),
        Some(Lead::Number(n)) => format!("{}. ", n.trim_end_matches('.')),
    };
    format!("{}{lead}{}", "  ".repeat(l.level + deeper), inline(l))
}
fn inline(l: &Line) -> String {
    l.runs.iter().map(|(t, m)| marked(t, m)).collect()
}
fn marked(text: &str, m: &Mark) -> String {
    let core = text.trim();
    if core.is_empty() {
        return text.into();
    }
    let (before, after) = (&text[..text.len() - text.trim_start().len()], &text[text.trim_end().len()..]);
    let mut w = if m.code { format!("`{}`", core.replace('`', "'")) } else { clean(core) };
    if m.bold {
        w = format!("**{w}**");
    }
    if m.strike {
        w = format!("~~{w}~~");
    }
    if m.high {
        w = format!("=={w}==");
    }
    if let Some(l) = m.link.as_ref().filter(|l| crate::rich::safe(l)) {
        w = format!("[{w}]({l})");
    }
    format!("{before}{w}{after}")
}
/// Words that must not turn into marks, headings or tags.
fn clean(words: &str) -> String {
    let mut out = String::new();
    for c in words.replace('\n', " ").chars() {
        if matches!(c, '*' | '_' | '`' | '[' | ']' | '<' | '\\' | '#') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A chart as Mermaid has it, which knows few kinds: parts of a whole, one series of columns or bars, and lines.
fn drawing(i: &Item) -> Option<String> {
    let c = crate::chart::read(i);
    let words = |t: &str| outline::plain(&outline::line(t)).replace('"', "'");
    let named = c.rows.iter().all(|r| !r.name.is_empty());
    let full = !c.rows.is_empty() && c.rows.iter().all(|r| r.values.iter().all(Option::is_some));
    if !crate::chart::is(i) || !named || !full {
        return None;
    }
    if matches!(c.kind, Style::Ring | Style::Share) {
        let parts: String = c.rows.iter().map(|r| format!("  \"{}\" : {}\n", words(&r.name), r.values[0].unwrap_or(0.0))).collect();
        return Some(format!("pie showData{}\n{parts}", if c.name.is_empty() { String::new() } else { format!(" title {}", words(&c.name)) }));
    }
    if c.kind == Style::Sankey {
        let cell = |t: &str| format!("\"{}\"", words(crate::table::tint(t).0));
        let rows = crate::table::read(&i.text).1;
        let lines: String = rows.iter().filter_map(|r| Some(format!("{},{},{}\n", cell(r.first()?), cell(r.get(1)?), crate::chart::number(r.get(2)?, c.format.comma)?.v))).collect();
        return (!lines.is_empty()).then(|| format!("sankey-beta\n\n{lines}"));
    }
    // Several columns would lie on top of each other there.
    let how = match c.kind {
        Style::Columns | Style::Bars if c.series.len() == 1 => "bar",
        Style::Line => "line",
        _ => return None,
    };
    let mut out = format!("xychart-beta{}\n", if c.kind == Style::Bars { " horizontal" } else { "" });
    if !c.name.is_empty() {
        let _ = writeln!(out, "  title \"{}\"", words(&c.name));
    }
    let _ = writeln!(out, "  x-axis [{}]", c.rows.iter().map(|r| format!("\"{}\"", words(&r.name))).collect::<Vec<_>>().join(", "));
    if c.series.len() == 1 && !c.series[0].name.is_empty() {
        let _ = writeln!(out, "  y-axis \"{}\"", words(&c.series[0].name));
    }
    let list = |v: Vec<f64>| v.iter().map(f64::to_string).collect::<Vec<_>>().join(", ");
    for k in 0..c.series.len() {
        let _ = writeln!(out, "  {how} [{}]", list(c.rows.iter().filter_map(|r| r.values[k]).collect()));
    }
    if let Some((at, _)) = c.goal {
        let _ = writeln!(out, "  line [{}]", list(vec![at; c.rows.len()]));
    }
    Some(out)
}

/// One level with everything in it as a Mermaid flowchart. Sections and boxes with an inside are its subgraphs. Where there is
/// nothing but charts, those are drawn.
pub fn mermaid(board: &Board, from: Option<&str>) -> String {
    let there: Vec<&Item> = board.in_order().into_iter().filter(|i| i.kind != Kind::Legend).collect();
    if let Some(all) = there.iter().map(|i| drawing(i)).collect::<Option<Vec<_>>>().filter(|a| !a.is_empty()) {
        return all.join("\n");
    }
    let tree = board.tree();
    let inside = |i: &Item| from.is_none_or(|f| tree.around(&i.id).any(|b| b == f));
    let all: Vec<&Item> = board.in_order().into_iter().filter(|i| i.is_solid() && matches!(i.kind, Kind::Box | Kind::Note | Kind::Text | Kind::Section | Kind::Table | Kind::Image) && inside(i)).collect();
    let short: std::collections::HashMap<&str, String> = all.iter().enumerate().map(|(k, i)| (i.id.as_str(), format!("n{k}"))).collect();
    let words = |t: &str| t.lines().map(|l| outline::plain(&outline::line(l))).collect::<Vec<_>>().join("<br>").replace('"', "#quot;");
    // What lies in what: in a section on its level, and in a box around that.
    let homes = outline::homes(board);
    let mut kids: std::collections::HashMap<Option<&str>, Vec<&Item>> = Default::default();
    for i in &all {
        let home = homes.get(i.id.as_str()).map(|h| h.id.as_str()).or(i.inside.as_deref()).filter(|h| short.contains_key(h));
        kids.entry(home).or_default().push(i);
    }
    let mut out = String::from("flowchart LR\n");
    let node = |i: &Item| {
        let (a, b) = match (i.kind, i.shape) {
            (Kind::Box, Shape::Pill) => ("([", "])"),
            (Kind::Box, Shape::Ellipse) => ("((", "))"),
            (Kind::Box, Shape::Diamond) => ("{", "}"),
            (Kind::Box, Shape::Cylinder) => ("[(", ")]"),
            (Kind::Box, Shape::Rectangle) => ("[", "]"),
            (Kind::Box, _) => ("(", ")"),
            _ => ("[", "]"),
        };
        let text = if i.kind == Kind::Table { crate::table::read(&i.text).0 } else if i.snug { outline::words_of(i) } else { outline::words_of(&Item { text: crate::facts::shown(i).into(), ..(*i).clone() }) };
        let text = match board.source(&i.id) {
            real if real != i.id => format!("{text}\n(same as {})", board.get(real).map_or(String::new(), outline::name_of)),
            _ => text,
        };
        format!("{}{a}\"{}\"{b}", short[i.id.as_str()], if text.trim().is_empty() { outline::called(i) } else { words(&text) })
    };
    let name = |i: &Item| format!("{} [\"{}\"]", short[i.id.as_str()], words(&outline::called(i)));
    // One after the other, not one within the other: boxes can lie very deep.
    let mut next: Vec<(Option<&Item>, usize)> = kids.get(&None).into_iter().flatten().rev().map(|i| (Some(*i), 1)).collect();
    while let Some((i, depth)) = next.pop() {
        let pad = "  ".repeat(depth.min(40));
        let Some(i) = i else {
            let _ = writeln!(out, "{pad}end");
            continue;
        };
        let within = kids.get(&Some(i.id.as_str()));
        if within.is_none() && i.kind != Kind::Section {
            let _ = writeln!(out, "{pad}{}", node(i));
            continue;
        }
        let _ = writeln!(out, "{pad}subgraph {}", name(i));
        next.push((None, depth));
        next.extend(within.into_iter().flatten().rev().map(|k| (Some(*k), depth + 1)));
    }
    for a in board.in_order().into_iter().filter(|a| a.kind == Kind::Arrow) {
        let (Some(f), Some(t)) = (a.from.as_deref().and_then(|f| short.get(f)), a.to.as_deref().and_then(|t| short.get(t))) else { continue };
        let line = match (a.heads, a.style == Style::Dashed) {
            (Heads::None, false) => "---",
            (Heads::None, true) => "-.-",
            (Heads::Both, _) => "<-->",
            (_, true) => "-.->",
            _ => "-->",
        };
        let said = words(&a.text);
        let _ = writeln!(out, "  {f} {line}{} {t}", if said.is_empty() { String::new() } else { format!("|\"{said}\"|") });
    }
    out
}
