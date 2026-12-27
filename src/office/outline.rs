//! What a board says, in the order one reads it: sections and boxes with something inside are parts, flows stay flows, tables
//! stay tables, and everything else is a point in a list.

use super::Page;
use crate::inside::Tree;
use crate::model::{Board, Font, Heads, Item, Kind, Meaning, Rect, Size, Status};
use crate::rich::{Lead, Mark};
use std::collections::{HashMap, HashSet};

/// One line of words, with its marks.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub lead: Option<Lead>,
    pub level: usize,
    pub runs: Vec<(String, Mark)>,
}
#[derive(Clone, Debug)]
pub struct Point {
    pub meaning: Option<Meaning>,
    pub done: Option<bool>,
    pub state: Option<Status>,
    /// The name in a box, which is bold. A note has none.
    pub name: Option<Line>,
    pub lines: Vec<Line>,
}
impl Point {
    /// A note that begins with a list, and has no words above it.
    pub fn listed(&self) -> bool {
        self.name.is_none() && self.lines.first().is_some_and(|l| l.lead.is_some())
    }
    /// A list and nothing else: no meaning, no box to tick, no state. Then it needs no point above it.
    pub fn only_a_list(&self) -> bool {
        self.listed() && sign(self.meaning).is_empty() && self.meaning != Some(Meaning::Task) && self.done.is_none() && self.state.is_none()
    }
}
pub enum Block {
    Words(Vec<Line>, Size),
    Points(Vec<Point>),
    /// Things with arrows between them: as sentences, which ones, and where they are on their level.
    Flow { chains: Vec<String>, ids: Vec<String>, area: Rect },
    Table { name: String, rows: Vec<Vec<String>>, sides: Vec<crate::table::Side> },
    /// A table that is shown as a chart, with its rows for whoever cannot draw one.
    Chart { item: Item, name: String, rows: Vec<Vec<String>> },
    Picture(Item),
}
pub struct Part {
    /// Empty for things that stand loose after a section. They belong to nothing before them.
    pub name: String,
    /// The line under the name of a box.
    pub under: Vec<Line>,
    /// The level its blocks are on.
    pub level: Option<String>,
    pub blocks: Vec<Block>,
    pub parts: Vec<Part>,
}
impl Part {
    fn new(name: &str, level: Option<&str>) -> Part {
        Part { name: name.trim().into(), under: vec![], level: level.map(str::to_string), blocks: vec![], parts: vec![] }
    }
    /// How deep the parts of this one are, if it is this deep itself.
    pub fn below(&self, depth: usize) -> usize {
        depth + usize::from(!self.name.is_empty())
    }
    pub fn headings(&self, depth: usize, out: &mut Vec<(usize, String)>) {
        for p in &self.parts {
            if !p.name.is_empty() {
                out.push((depth, p.name.clone()));
            }
            p.headings(p.below(depth), out);
        }
    }
}

/// One part for each page. With only one page its name is the title of the whole.
pub fn read(pages: &[Page], title: &str) -> Vec<Part> {
    let all: Vec<Part> = pages.iter().map(|p| page(p)).collect();
    if all.len() < 2 {
        return all;
    }
    let mut whole = Part::new(title, None);
    whole.parts = all;
    vec![whole]
}
fn page(p: &Page) -> Part {
    let holds = p.board.solids().filter_map(|i| i.inside.as_deref()).collect();
    let mut r = Reader { full: &p.board, tree: p.board.tree(), holds, seen: HashSet::new(), depth: 0 };
    let mut out = r.level(p.from.as_deref());
    out.name = p.title.clone();
    out
}

/// Words without line breaks of ours.
pub fn lines(item: &Item) -> Vec<Line> {
    let item = &Item { text: item.text.trim_end().into(), ..item.clone() };
    crate::rich::rows(item, 1e9)
        .into_iter()
        .map(|r| Line {
            level: if r.lead.is_some() { ((r.indent / (1.4 * r.size)).round() as usize).saturating_sub(1).min(3) } else { 0 },
            lead: r.lead,
            runs: r.runs.into_iter().map(|mut r| { r.mark.code |= item.font == Font::Code; r }).map(|r| (r.text.chars().filter(|c| !crate::rich::is_icon(*c)).collect::<String>(), r.mark)).filter(|r| !r.0.is_empty()).collect(),
        })
        .collect()
}
/// Whether these words are written from right to left, as Arabic and Hebrew are.
pub fn from_right(words: &str) -> bool {
    words.chars().find(|c| c.is_alphabetic()).is_some_and(crate::files::is_from_right)
}
/// The words of a cell or a name, with its marks.
pub fn line(text: &str) -> Line {
    let mut i = Item::new("cell", Kind::Text);
    i.text = text.replace('\n', " ");
    lines(&i).into_iter().next().unwrap_or(Line { lead: None, level: 0, runs: vec![] })
}
pub fn plain(l: &Line) -> String {
    l.runs.iter().map(|r| r.0.as_str()).collect::<String>().trim().to_string()
}
/// What a thing is called in a sentence.
/// Only its name, without the marks of Markdown.
pub fn name_of(i: &Item) -> String {
    plain(&line(crate::chalk::called(i).split('\n').next().unwrap_or("")))
}
pub fn called(i: &Item) -> String {
    let name = name_of(i);
    let name = if !name.is_empty() { name } else if i.kind == Kind::Image { "a picture".into() } else { "something without words".into() };
    if i.times > 1 { format!("{name} \u{d7}{}", i.times) } else { name }
}
/// The words of something, with how often it is there behind its first line.
pub fn words_of(i: &Item) -> String {
    // What stands at the right of a name on the board stands behind it in brackets here.
    let beside: Vec<String> = if i.snug { i.facts.iter().map(|(n, v)| format!("{n} {v}")).chain((!i.tag.is_empty()).then(|| i.tag.clone())).collect() } else { vec![] };
    if !beside.is_empty() {
        let (first, rest) = i.text.split_at(i.text.find('\n').unwrap_or(i.text.len()));
        let text = format!("{first}{}({}){rest}", if first.is_empty() { "" } else { " " }, beside.join(", "));
        return words_of(&Item { text, facts: vec![], tag: String::new(), ..i.clone() });
    }
    if i.times < 2 || i.text.trim().is_empty() {
        return i.text.clone();
    }
    let (first, rest) = i.text.split_once('\n').map_or((i.text.as_str(), None), |(a, b)| (a, Some(b)));
    format!("{first} \u{d7}{}{}", i.times, rest.map_or(String::new(), |r| format!("\n{r}")))
}

/// Row by row, each from left to right. What stands about as high as the first of a row belongs to it.
pub fn reading(all: Vec<&Item>) -> Vec<&Item> {
    rows(all).into_iter().flatten().collect()
}
pub fn rows(mut all: Vec<&Item>) -> Vec<Vec<&Item>> {
    let top = |i: &Item| crate::look::outer(i);
    all.sort_by(|a, b| top(a).y.total_cmp(&top(b).y).then(a.x.total_cmp(&b.x)));
    let mut rows: Vec<Vec<&Item>> = vec![];
    for i in all {
        let r = top(i);
        match rows.last_mut().filter(|row| {
            let f = top(row[0]);
            f.bottom().min(r.bottom()) - f.y.max(r.y) > 0.5 * f.h.min(r.h)
        }) {
            Some(row) => row.push(i),
            None => rows.push(vec![i]),
        }
    }
    rows.iter_mut().for_each(|r| r.sort_by(|a, b| a.x.total_cmp(&b.x)));
    rows
}

/// The same things, but where arrows join them in the order the arrows go: whatever nothing leads to first, and each of the
/// others after the first one that leads to it.
pub fn along<'a>(board: &'a Board, items: &[&'a Item]) -> Vec<&'a Item> {
    let known: HashMap<&str, &Item> = items.iter().map(|i| (i.id.as_str(), *i)).collect();
    let mut leads: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut led: HashSet<&str> = HashSet::new();
    for a in board.arrows() {
        if let (Some(f), Some(t)) = (a.from.as_deref().filter(|f| known.contains_key(f)), a.to.as_deref().filter(|t| known.contains_key(t))) {
            leads.entry(f).or_default().push(t);
            led.insert(t);
        }
    }
    let place: HashMap<&str, usize> = items.iter().enumerate().map(|(k, i)| (i.id.as_str(), k)).collect();
    leads.values_mut().for_each(|l| l.sort_by_key(|t| place[t]));
    let groups = joined(board, items);
    let of: HashMap<&str, &Vec<&str>> = groups.iter().flat_map(|g| g.iter().map(move |i| (*i, g))).collect();
    let (mut out, mut there): (Vec<&Item>, HashSet<&str>) = (vec![], HashSet::new());
    for i in items {
        if there.contains(i.id.as_str()) {
            continue;
        }
        let group = of.get(i.id.as_str()).map_or(vec![i.id.as_str()], |g| g.to_vec());
        // Those in a ring have no first one. Then it is the one nearest to the upper left corner.
        let mut corner = group.clone();
        corner.sort_by(|a, b| (known[a].x + known[a].y).total_cmp(&(known[b].x + known[b].y)));
        for s in group.iter().filter(|g| !led.contains(*g)).chain(&corner) {
            let mut next = std::collections::VecDeque::from([*s]);
            while let Some(id) = next.pop_front() {
                if there.insert(id) {
                    out.push(known[id]);
                    next.extend(leads.get(id).into_iter().flatten());
                }
            }
        }
    }
    out
}

/// Which section each thing on a board is in, on its own level. All at once, because asking for one after the other takes
/// long on a large board.
pub fn homes(board: &Board) -> HashMap<&str, &Item> {
    let walls = Board { items: board.items.iter().filter(|(_, i)| i.kind == Kind::Section).map(|(k, v)| (k.clone(), v.clone())).collect(), ..Default::default() };
    if walls.items.is_empty() {
        return HashMap::new();
    }
    board.solids().filter_map(|i| Some((i.id.as_str(), board.get(&walls.section_at(&i.rect(), Some(i))?.id)?))).collect()
}

struct Reader<'a> {
    full: &'a Board,
    tree: Tree,
    /// Boxes with something inside.
    holds: HashSet<&'a str>,
    seen: HashSet<String>,
    depth: usize,
}
impl Reader<'_> {
    /// Everything on one level, and what is in its boxes.
    fn level(&mut self, at: Option<&str>) -> Part {
        let mut out = Part::new("", at);
        if self.depth == super::DEEP {
            let more = at.map_or(0, |a| self.full.deep(a).len());
            out.blocks.push(Block::Words(vec![line(&format!("{more} more inside, deeper than this document goes."))], Size::S));
            return out;
        }
        self.depth += 1;
        let board = self.full.level(&self.tree, at);
        let homes = homes(&board);
        let mut kids: HashMap<Option<&str>, Vec<&Item>> = HashMap::new();
        for i in board.solids().filter(|i| !matches!(i.kind, Kind::Pen | Kind::Legend)) {
            kids.entry(homes.get(i.id.as_str()).map(|h| h.id.as_str())).or_default().push(i);
        }
        self.fill(&mut out, &board, &mut kids, None);
        self.depth -= 1;
        out
    }
    fn fill<'b>(&mut self, out: &mut Part, board: &'b Board, kids: &mut HashMap<Option<&'b str>, Vec<&'b Item>>, of: Option<&'b str>) {
        // A heading begins a part. Whatever has no heading above it comes first.
        let mut loose: Vec<&Item> = vec![];
        let mut under: Option<Part> = None;
        let level = out.level.clone();
        let all = reading(kids.remove(&of).unwrap_or_default());
        // Among sections a table with a name is one of them, unless an arrow joins it to something.
        let many = all.iter().any(|i| i.kind == Kind::Section && !i.text.trim().is_empty());
        let flows = joined(board, &all);
        for i in all {
            if !(i.kind == Kind::Section || heads(i)) {
                let name = if many && under.is_none() && i.kind == Kind::Table { called_table(i) } else { String::new() };
                if name.is_empty() || flows.iter().any(|f| f.contains(&i.id.as_str())) {
                    loose.push(i);
                } else {
                    self.close(out, &mut under, board, &mut loose);
                    out.parts.push(Part { blocks: vec![table(i)], ..Part::new(&name, level.as_deref()) });
                }
                continue;
            }
            self.close(out, &mut under, board, &mut loose);
            if heads(i) {
                under = Some(Part::new(&named_part(i), level.as_deref()));
            } else if i.text.trim().is_empty() {
                self.fill(out, board, kids, Some(&i.id));
            } else {
                let mut part = Part::new(&named_part(i), level.as_deref());
                self.fill(&mut part, board, kids, Some(&i.id));
                out.parts.push(part);
            }
        }
        self.close(out, &mut under, board, &mut loose);
    }
    fn close(&mut self, out: &mut Part, under: &mut Option<Part>, board: &Board, loose: &mut Vec<&Item>) {
        // Whatever comes after a section stays after it.
        let mut own = under.take().or_else(|| (!out.parts.is_empty() && !loose.is_empty()).then(|| Part::new("", out.level.as_deref())));
        self.blocks(own.as_mut().unwrap_or(out), board, loose);
        loose.clear();
        out.parts.extend(own);
    }
    fn blocks(&mut self, into: &mut Part, board: &Board, items: &[&Item]) {
        let groups = joined(board, items);
        let of: HashMap<&str, usize> = groups.iter().enumerate().flat_map(|(k, g)| g.iter().map(move |i| (*i, k))).collect();
        let mut told = HashSet::new();
        let (mut out, mut points): (Vec<Block>, Vec<Point>) = (vec![], vec![]);
        for i in items {
            if let Some(g) = of.get(i.id.as_str()) {
                if told.insert(g) {
                    flush(&mut out, &mut points);
                    let members: Vec<&Item> = items.iter().copied().filter(|m| of.get(m.id.as_str()) == Some(g)).collect();
                    let area = Rect::around(&members.iter().map(|m| crate::look::outer(m)).collect::<Vec<_>>()).unwrap_or(i.rect());
                    out.push(Block::Flow { chains: chains(board, &members), ids: members.iter().map(|m| m.id.clone()).collect(), area });
                    // Only what the flow does not say already.
                    points.extend(members.iter().filter(|m| m.kind != Kind::Table).map(|m| point(m)).filter(|p| !p.lines.is_empty() || p.meaning.is_some() || p.state.is_some() || p.done.is_some()));
                    flush(&mut out, &mut points);
                    out.extend(members.iter().filter(|m| m.kind == Kind::Table).map(|t| table(t)));
                }
                continue;
            }
            let block = match i.kind {
                Kind::Table => table(i),
                Kind::Image => Block::Picture((*i).clone()),
                Kind::Text => Block::Words(lines(&Item { text: words_of(i), ..(*i).clone() }), i.size),
                _ => {
                    if !i.text.trim().is_empty() {
                        points.push(point(i));
                    }
                    continue;
                }
            };
            flush(&mut out, &mut points);
            out.push(block);
        }
        flush(&mut out, &mut points);
        into.blocks.extend(out);
        // Then one part for each box that can be opened, in the order of the flow.
        for i in along(board, items) {
            let real = self.full.source(&i.id);
            if real != i.id && self.holds.contains(real) {
                let name = self.full.get(real).map_or(String::new(), name_of);
                let mut p = Part::new(&named_part(i), into.level.as_deref());
                p.blocks.push(Block::Words(vec![line(&format!("The same inside as {name}."))], Size::S));
                into.parts.push(p);
            }
            if self.holds.contains(i.id.as_str()) && self.seen.insert(i.id.clone()) {
                let mut p = self.level(Some(&i.id));
                p.name = called(i);
                p.under = point(i).lines;
                into.parts.push(p);
            }
        }
    }
}
/// The name of a part with what stands beside it on the board.
fn named_part(i: &Item) -> String {
    let first = words_of(&Item { text: i.text.split('\n').next().unwrap_or("").into(), ..i.clone() });
    if i.snug { plain(&line(&first)) } else { called(i) }
}
/// The name of a table, if it has one.
pub fn called_table(i: &Item) -> String {
    plain(&line(&crate::table::read(&i.text).0))
}
/// Everything on a page, or in a box of it, in the order one reads it: section by section, and then the insides in the order
/// of their boxes.
pub fn order<'a>(board: &'a Board, from: Option<&'a str>) -> Vec<&'a Item> {
    let homes = homes(board);
    let mut kids: HashMap<(Option<&str>, Option<&str>), Vec<&Item>> = HashMap::new();
    for i in board.solids() {
        kids.entry((i.inside.as_deref(), homes.get(i.id.as_str()).map(|h| h.id.as_str()))).or_default().push(i);
    }
    let (mut out, mut levels, mut there) = (vec![], std::collections::VecDeque::from([from]), HashSet::new());
    while let Some(level) = levels.pop_front() {
        let begin = out.len();
        // A section is followed by what is in it.
        let mut next: Vec<&Item> = reading(kids.remove(&(level, None)).unwrap_or_default()).into_iter().rev().collect();
        while let Some(i) = next.pop() {
            out.push(i);
            next.extend(reading(kids.remove(&(level, Some(&i.id))).unwrap_or_default()).into_iter().rev());
        }
        levels.extend(along(board, &out[begin..]).into_iter().filter(|i| there.insert(i.id.as_str())).map(|i| Some(i.id.as_str())));
    }
    out
}
/// A heading, under which a part begins.
pub fn heads(i: &Item) -> bool {
    i.kind == Kind::Text && matches!(i.size, Size::L | Size::Xl) && !i.text.trim().is_empty()
}
fn flush(out: &mut Vec<Block>, points: &mut Vec<Point>) {
    if !points.is_empty() {
        out.push(Block::Points(std::mem::take(points)));
    }
}
fn table(i: &Item) -> Block {
    let (name, mut rows) = crate::table::read(&i.text);
    let sides = crate::table::sides(&rows[0]);
    rows.iter_mut().flatten().for_each(|c| *c = crate::table::tint(c).0.to_string());
    if crate::chart::is(i) {
        let c = crate::chart::read(i);
        let first = usize::from(c.head);
        for r in &c.rows {
            // Sums that White works out, and names without their sign.
            rows[r.at][0] = r.name.clone();
            c.series.iter().zip(&r.said).filter(|(s, _)| rows[r.at][s.column].is_empty()).map(|(s, t)| (s.column, t.clone())).collect::<Vec<_>>().into_iter().for_each(|(k, t)| rows[r.at][k] = t);
        }
        if first == 0 {
            rows.insert(0, vec![String::new(); rows[0].len()]);
        }
    }
    if crate::chart::is(i) { Block::Chart { item: i.clone(), name, rows } } else { Block::Table { name, rows, sides } }
}
pub fn point(i: &Item) -> Point {
    let mut all = lines(&Item { text: words_of(i), ..i.clone() });
    let name = (i.kind == Kind::Box && all.first().is_some_and(|l| l.lead.is_none())).then(|| all.remove(0));
    all.retain(|l| !l.runs.is_empty());
    Point { meaning: i.meaning, done: i.done, state: i.state, name, lines: all }
}

/// Things that hang together by arrows, two or more.
pub fn joined<'a>(board: &'a Board, items: &[&'a Item]) -> Vec<Vec<&'a str>> {
    let place: HashMap<&str, usize> = items.iter().enumerate().map(|(k, i)| (i.id.as_str(), k)).collect();
    // Each points to an earlier one it hangs together with, or to itself.
    let mut to: Vec<usize> = (0..items.len()).collect();
    fn first(to: &mut [usize], mut k: usize) -> usize {
        while to[k] != k {
            to[k] = to[to[k]];
            k = to[k];
        }
        k
    }
    for a in board.arrows() {
        let (Some(f), Some(t)) = (&a.from, &a.to) else { continue };
        if let (Some(&x), Some(&y)) = (place.get(f.as_str()), place.get(t.as_str())) {
            let (x, y) = (first(&mut to, x), first(&mut to, y));
            to[x.max(y)] = x.min(y);
        }
    }
    let mut out: Vec<Vec<&str>> = vec![vec![]; items.len()];
    for (k, i) in items.iter().enumerate() {
        out[first(&mut to, k)].push(&i.id);
    }
    out.retain(|g| g.len() > 1);
    out
}
/// The arrows between some things as sentences: `Order → Sort → Drive`. Each arrow is told once.
pub fn chains(board: &Board, items: &[&Item]) -> Vec<String> {
    let items = &along(board, items);
    let known: HashMap<&str, &Item> = items.iter().map(|i| (i.id.as_str(), *i)).collect();
    let place: HashMap<&str, usize> = items.iter().enumerate().map(|(k, i)| (i.id.as_str(), k)).collect();
    let mut arrows: Vec<&Item> = board.arrows().filter(|a| a.from.as_deref().is_some_and(|f| known.contains_key(f)) && a.to.as_deref().is_some_and(|t| known.contains_key(t))).collect();
    let end = |e: &Option<String>| place[e.as_deref().unwrap()];
    arrows.sort_by_key(|a| (end(&a.from), end(&a.to), a.id.clone()));
    let mut left: Vec<bool> = vec![true; arrows.len()];
    // The arrows that begin at each thing.
    let mut by: Vec<Vec<usize>> = vec![vec![]; items.len()];
    arrows.iter().enumerate().for_each(|(n, a)| by[end(&a.from)].push(n));
    let mut out = vec![];
    for s in 0..items.len() {
        while let Some(first) = by[s].iter().copied().find(|n| left[*n]) {
            let mut words = called(items[s]);
            let mut next = Some(first);
            while let Some(n) = next {
                // Where it ends in several things at once, they are named together.
                let all: Vec<usize> = by[end(&arrows[n].from)].iter().copied().filter(|m| left[*m]).collect();
                let last = |m: usize| arrows[m].text.trim().is_empty() && arrows[m].heads == Heads::End && !by[end(&arrows[m].to)].iter().any(|k| left[*k]);
                if all.len() > 1 && all.iter().all(|m| last(*m)) {
                    all.iter().for_each(|m| left[*m] = false);
                    let names: Vec<String> = all.iter().map(|m| called(items[end(&arrows[*m].to)])).collect();
                    words.push_str(&format!(" \u{2192} {}", names.join(", ")));
                    break;
                }
                left[n] = false;
                let a = arrows[n];
                let said = plain(&line(&a.text));
                let sign = match a.heads {
                    Heads::End => "\u{2192}",
                    Heads::Both => "\u{2194}",
                    Heads::None => "-",
                };
                words.push_str(&format!("{} {sign} {}", if said.is_empty() { String::new() } else { format!(" ({said})") }, called(items[end(&a.to)])));
                next = by[end(&a.to)].iter().copied().find(|m| left[*m]);
            }
            out.push(words);
        }
    }
    out
}

/// Everything that still waits for somebody, with the part it is in. Nothing if one sees all of it at a glance anyway: such a
/// list helps where one would have to look for it.
pub fn open(parts: &[Part]) -> Vec<(Meaning, Vec<(String, Point)>)> {
    fn count(p: &Part) -> usize {
        1 + p.blocks.iter().map(|b| match b { Block::Points(l) => l.len(), Block::Flow { .. } | Block::Table { .. } | Block::Chart { .. } => 2, _ => 1 }).sum::<usize>() + p.parts.iter().map(count).sum::<usize>()
    }
    if parts.iter().map(count).sum::<usize>() < 30 {
        return vec![];
    }
    fn walk(p: &Part, out: &mut Vec<(String, Point)>) {
        for b in &p.blocks {
            if let Block::Points(all) = b {
                out.extend(all.iter().filter(|i| i.done != Some(true) && matches!(i.meaning, Some(Meaning::Pain | Meaning::Question | Meaning::Decision | Meaning::Task))).map(|i| (p.name.clone(), i.clone())));
            }
        }
        p.parts.iter().for_each(|q| walk(q, out));
    }
    let mut all = vec![];
    parts.iter().for_each(|p| walk(p, &mut all));
    if all.len() < 4 {
        return vec![];
    }
    [Meaning::Pain, Meaning::Question, Meaning::Decision, Meaning::Task]
        .into_iter()
        .map(|m| (m, all.iter().filter(|p| p.1.meaning == Some(m)).cloned().collect::<Vec<_>>()))
        .filter(|g| !g.1.is_empty())
        .collect()
}
/// What stands before a point. A task has its box to tick instead.
pub fn sign(m: Option<Meaning>) -> &'static str {
    match m {
        Some(Meaning::Pain) => "Pain",
        Some(Meaning::Question) => "Question",
        Some(Meaning::Decision) => "Decision",
        Some(Meaning::Idea) => "Idea",
        _ => "",
    }
}
pub fn many(m: Meaning) -> &'static str {
    match m {
        Meaning::Pain => "What hurts",
        Meaning::Question => "Open questions",
        Meaning::Decision => "Decisions",
        _ => "Tasks",
    }
}
pub fn far(s: Option<Status>) -> String {
    s.map_or(String::new(), |s| crate::look::look().states.get(s.word()).cloned().unwrap_or_default().to_lowercase())
}
