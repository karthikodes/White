//! Numbers about a thing: `Cache [size 4 GB, cost 1,200]`. They are kept as they are written, and stand as a line under its name. What is in a
//! box or a section is added up anew each time and never stored, with `x6` and shared insides. web/src/facts.ts does the same for the page.

use crate::chart::{Format, Read, full, number};
use crate::model::{Board, Item, Kind};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MOST: usize = 6;
/// A number without a unit is only added up if its name says that this makes sense: two costs make a cost, two versions make nothing.
const COUNTS: &[&str] = &[
    "amount", "budget", "calls", "cost", "costs", "count", "customers", "days", "files", "hours", "items", "lines", "money", "number", "orders", "parameters", "params", "people", "pieces",
    "points", "price", "requests", "revenue", "rows", "sales", "seats", "steps", "time", "tokens", "total", "users", "visits", "weight", "words",
];
const NEVER: &[&str] = &["accuracy", "limit", "page", "port", "rate", "score", "speed", "temperature", "version", "year"];
/// These say something else in brackets already, or are no name.
const RESERVED: &[&str] = &["at", "goal", "id", "icon", "in", "inside", "by", "to", "of", "on", "over", "under", "above", "below", "near", "next", "left", "right", "between", "about", "up", "down", "and", "or", "no", "x"];
/// Whether a number with this name says how many there are of something.
pub fn counts(name: &str) -> bool {
    COUNTS.contains(&name)
}
/// Units that can be turned into each other: which kind they are, and how much one is.
const UNITS: &[(&str, &str, f64)] = &[
    ("ns", "time", 1e-9), ("us", "time", 1e-6), ("\u{b5}s", "time", 1e-6), ("\u{3bc}s", "time", 1e-6), ("ms", "time", 1e-3), ("s", "time", 1.0), ("sec", "time", 1.0), ("min", "time", 60.0),
    ("h", "time", 3600.0), ("d", "time", 86_400.0), ("days", "time", 86_400.0),
    ("B", "bytes", 1.0), ("KB", "bytes", 1e3), ("kB", "bytes", 1e3), ("MB", "bytes", 1e6), ("GB", "bytes", 1e9), ("TB", "bytes", 1e12), ("KiB", "bytes", 1024.0), ("MiB", "bytes", 1_048_576.0),
    ("GiB", "bytes", 1_073_741_824.0), ("TiB", "bytes", 1_099_511_627_776.0),
    ("mg", "weight", 1e-3), ("g", "weight", 1.0), ("kg", "weight", 1e3), ("t", "weight", 1e6),
    ("mm", "length", 1e-3), ("cm", "length", 1e-2), ("m", "length", 1.0), ("km", "length", 1e3),
];

/// `size 4 GB` as its name and its number, if it is that and nothing else.
pub fn read(words: &str) -> Option<(String, String)> {
    let words = words.trim();
    if RESERVED.iter().any(|r| words.to_lowercase().split(' ').next() == Some(r)) {
        return None;
    }
    let at = words.char_indices().find(|(i, c)| *i > 0 && words[..*i].ends_with(' ') && !c.is_alphabetic())?.0;
    let (name, value) = (words[..at].trim(), words[at..].trim());
    let good = name.chars().count() <= 24 && name.split(' ').count() <= 2 && name.chars().all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '_')) && name.chars().count() > 1;
    (good && of(value).is_some()).then(|| (name.into(), value.into()))
}
fn of(value: &str) -> Option<Read> {
    let r = number(value, false)?;
    let unit = r.tail.trim();
    (unit.chars().count() <= 12 && unit.split(' ').count() <= 2 && !unit.contains(|c: char| c.is_ascii_digit() || matches!(c, ',' | '|' | ']' | '[' | '"'))).then_some(r)
}
/// New numbers beside those that are there. `null` takes one away.
pub fn joined(old: &Value, new: &Value) -> Value {
    let mut all = old.as_object().cloned().unwrap_or_default();
    for (n, v) in new.as_object().into_iter().flatten() {
        let key = all.keys().find(|k| k.to_lowercase() == n.to_lowercase()).cloned().unwrap_or(n.clone());
        if v.is_null() { all.shift_remove(&key); } else { all.insert(key, v.clone()); }
    }
    if all.is_empty() { Value::Null } else { Value::Object(all) }
}
/// The line under the name.
pub fn line(item: &Item) -> String {
    item.facts.iter().map(|(n, v)| if item.snug { format!("{n} {}", crate::snug::amount(v)) } else { format!("{n} {v}") }).collect::<Vec<_>>().join(" \u{b7} ")
}
/// All words that stand in a thing. A section says its numbers beside its name instead.
pub fn shown(item: &Item) -> std::borrow::Cow<'_, str> {
    if !matches!(item.kind, Kind::Box | Kind::Note | Kind::Text) || item.facts.is_empty() && item.tag.is_empty() {
        return item.text.as_str().into();
    }
    let mut words = if crate::snug::facts_aside(item) { vec![] } else { vec![line(item)] };
    words.extend((item.kind != Kind::Text).then(|| crate::snug::tags(item).1));
    words.retain(|w| !w.is_empty());
    if words.is_empty() {
        return item.text.as_str().into();
    }
    let words = words.join(" \u{b7} ");
    if item.text.is_empty() { words.into() } else { format!("{}\n{words}", item.text).into() }
}

/// What there is of one thing, counted in its smallest unit.
#[derive(Clone, Debug)]
struct Much {
    name: String,
    kind: String,
    v: f64,
    /// The unit it is said in, and how much one is.
    unit: String,
    each: f64,
    lead: String,
    group: bool,
    /// Units that cannot be added.
    mixed: bool,
    /// How many things say one.
    many: usize,
}
fn much(name: &str, value: &str) -> Option<Much> {
    let (r, low) = (of(value)?, name.to_lowercase());
    let unit = r.tail.trim().to_string();
    if NEVER.contains(&low.as_str()) || unit.contains(['%', '/']) || unit.split(' ').any(|w| w == "per") {
        return None;
    }
    let known = UNITS.iter().find(|u| u.0 == unit);
    if known.is_none() && unit.is_empty() && r.lead.is_empty() && !COUNTS.contains(&low.as_str()) {
        return None;
    }
    let each = known.map_or(1.0, |u| u.2);
    Some(Much { name: name.into(), kind: known.map_or_else(|| format!("{}|{unit}", r.lead.trim()), |u| u.1.into()), v: r.v * each, unit, each, lead: r.lead, group: r.group.is_some(), mixed: false, many: 1 })
}
impl Much {
    fn add(&mut self, o: &Much, times: f64) {
        self.mixed |= o.mixed || o.kind != self.kind;
        self.v += o.v * times;
        self.many += o.many.max(times as usize);
        self.group |= o.group;
        if o.each > self.each {
            (self.each, self.unit) = (o.each, o.unit.clone());
        }
    }
    /// In the next larger unit from a thousand on: 1.5 s and not 1503 ms.
    fn larger(&self) -> Much {
        let mut m = self.clone();
        while let Some(u) = UNITS.iter().find(|u| m.v.abs() / m.each >= 1000.0 && u.1 == m.kind && (u.2 / m.each - 1000.0).abs() < 1e-6) {
            (m.unit, m.each) = (u.0.into(), u.2);
        }
        m
    }
    fn say(&self, v: f64, unit: bool) -> String {
        let f = Format { lead: self.lead.clone(), tail: String::new(), group: if self.group { ",".into() } else { String::new() }, comma: false, decimals: 2 };
        let mut t = full(v / self.each, &f);
        // $1,500.50 and not $1,500.5
        if !self.lead.is_empty() && t.rsplit_once('.').is_some_and(|p| p.1.len() == 1) {
            t.push('0');
        }
        if self.unit.is_empty() || !unit { t } else { format!("{t} {}", self.unit) }
    }
}

/// What the numbers in a box or a section come to.
#[derive(Clone, Debug, PartialEq)]
pub struct Sum {
    pub name: String,
    /// For the board: `size 12.4 of 12 GB, 0.4 over`.
    pub words: String,
    /// For an agent: `size 12.4 GB inside`. Empty if there is nothing in it.
    pub told: String,
    /// More is inside than it says itself.
    pub over: bool,
    /// Only one thing in it says such a number, and it does not say one itself: that is no sum.
    pub once: bool,
}

pub fn sums(board: &Board) -> BTreeMap<String, Vec<Sum>> {
    if board.items.values().all(|i| i.facts.is_empty()) {
        return BTreeMap::new();
    }
    // What is only suggested does not count yet.
    let mut kids: HashMap<&str, Vec<&Item>> = HashMap::new();
    let homes = board.homes();
    for i in board.in_order().into_iter().filter(|i| i.is_solid() && !i.maybe && !crate::snug::is_title(i)) {
        if let Some(p) = homes.get(&i.id).map(String::as_str).or(i.inside.as_deref()) {
            kids.entry(p).or_default().push(i);
        }
    }
    let mut known: HashMap<String, Vec<Much>> = HashMap::new();
    let mut out = BTreeMap::new();
    for i in board.solids() {
        let real = board.source(&i.id);
        if real == i.id && !(kids.contains_key(real) || i.kind == Kind::Section && !i.facts.is_empty()) {
            continue;
        }
        let there = inside(board, &kids, &mut known, &mut HashSet::new(), real);
        let own = |n: &str| i.facts.iter().find(|f| f.0.to_lowercase() == n.to_lowercase());
        let mut all: Vec<Sum> = vec![];
        for m in there.iter().map(Much::larger).collect::<Vec<_>>().iter() {
            let (n, said) = (&m.name, own(&m.name).and_then(|f| much(&f.0, &f.1)));
            all.push(match said {
                _ if m.mixed => Sum { name: n.clone(), words: format!("{n}: units differ"), told: format!("{n} inside is in units that cannot be added"), over: false, once: false },
                Some(o) if o.kind == m.kind => {
                    let over = m.v > o.v * (1.0 + 1e-9);
                    // Said in the unit of its own number.
                    let more = over.then(|| o.say(m.v - o.v, false)).map(|t| if t.trim_start_matches(&o.lead) == "0" { "a little".into() } else { t });
                    Sum {
                        name: n.clone(),
                        words: format!("{n} {} of {}{}", o.say(m.v, false), o.say(o.v, true), more.as_ref().map_or(String::new(), |t| format!(", {t} over"))),
                        told: format!("{n} {} inside{}", o.say(m.v, true), more.map_or(String::new(), |t| format!(" is {t} over"))),
                        over,
                        once: false,
                    }
                }
                _ => Sum { name: n.clone(), words: format!("{n} {}", m.say(m.v, true)), told: format!("{n} {} inside", m.say(m.v, true)), over: false, once: m.many < 2 },
            });
        }
        // What it says itself comes first, and before that what is too much.
        all.sort_by_key(|s| (!s.over, own(&s.name).is_none()));
        if i.kind == Kind::Section {
            let more = i.facts.iter().filter(|f| !there.iter().any(|m| m.name.to_lowercase() == f.0.to_lowercase()));
            all.extend(more.map(|(n, v)| Sum { name: n.clone(), words: format!("{n} {}", if i.snug { crate::snug::amount(v) } else { v.clone() }), told: String::new(), over: false, once: false }));
        }
        if !all.is_empty() {
            out.insert(i.id.clone(), all);
        }
    }
    out
}
fn inside(board: &Board, kids: &HashMap<&str, Vec<&Item>>, known: &mut HashMap<String, Vec<Much>>, on_the_way: &mut HashSet<String>, id: &str) -> Vec<Much> {
    if let Some(k) = known.get(id) {
        return k.clone();
    }
    // No box is in itself, but a file may say so until it is mended.
    if !on_the_way.insert(id.into()) {
        return vec![];
    }
    let mut out: Vec<Much> = vec![];
    for i in kids.get(id).into_iter().flatten() {
        let times = f64::from(i.times.max(1));
        let mut mine: Vec<Much> = i.facts.iter().filter_map(|(n, v)| much(n, v)).collect();
        // What it says itself counts, and not what is in it once more.
        for m in inside(board, kids, known, on_the_way, board.source(&i.id)) {
            if !i.facts.iter().any(|f| f.0.to_lowercase() == m.name.to_lowercase()) {
                mine.push(m);
            }
        }
        for m in mine {
            match out.iter_mut().find(|o| o.name.to_lowercase() == m.name.to_lowercase()) {
                Some(o) => o.add(&m, times),
                None => out.push(Much { v: m.v * times, many: m.many.max(times as usize), ..m }),
            }
        }
    }
    on_the_way.remove(id);
    known.insert(id.into(), out.clone());
    out
}
/// What a sign says, from the longest to the shortest: all of it, two numbers, one, one without its name, only how much too much it is.
/// Whoever draws it takes the first that has room, and all of it when somebody points at it.
pub fn ways_to_say(all: &[Sum]) -> Vec<String> {
    let Some(first) = all.first() else { return vec![] };
    let words = |n: usize| all.iter().take(n).map(|s| s.words.clone()).collect::<Vec<_>>().join(" \u{b7} ") + if all.len() > n { " \u{b7} \u{2026}" } else { "" };
    let more = if all.len() > 1 { " \u{b7} \u{2026}" } else { "" };
    let brief = first.words.strip_prefix(&first.name).unwrap_or(&first.words).trim_start_matches([':', ' ']);
    let mut out = vec![words(all.len()), words(2), words(1), format!("{brief}{more}")];
    if let Some((_, over)) = brief.rsplit_once(", ").filter(|_| first.over) {
        out.push(format!("{over}{more}"));
    }
    out
}
