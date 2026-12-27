//! The board and its changes as compact text, which is how an agent sees them.

use crate::change::short;
use crate::hub::{Hub, State};
use crate::chalk;
use crate::store;
use crate::model::{Board, Fields, Item, Kind, Rect};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

fn spot(r: &Rect) -> String {
    format!("{:.0},{:.0} {:.0}x{:.0}", r.x, r.y, r.w, r.h)
}

/// An arrow, or an item the way Chalk introduces it.
fn describe(b: &Board, i: &Item) -> String {
    if i.kind == Kind::Legend {
        return format!("what colours mean: {}", i.text.replace('\n', ", "));
    }
    if i.kind == Kind::Table {
        let rows: Vec<String> = i.text.split('\n').skip(1).take(30).map(|r| format!("| {r} |")).collect();
        let kind = if crate::chart::is_style(i.style) { format!(" [{}]", i.style.word()) } else { String::new() };
        return format!("the table \"{}\"{kind}: {}", chalk::called(i), rows.join(" "));
    }
    if i.kind != Kind::Arrow {
        return chalk::say(i, false, false, None, None, &[]);
    }
    let label = if i.text.is_empty() { String::new() } else { format!(": {}", i.text.replace('\n', " ")) };
    format!("{}{label}", chalk::name_of(b, &i.id))
}

pub struct Look<'a> {
    pub only_open: bool,
    /// A section or a box.
    pub inside: Option<&'a str>,
    pub level: usize,
    pub places: bool,
}

/// The board in Chalk, and under a line what Chalk has no words for.
pub fn board(s: &State, what: &Look, key: &str, hub: &Hub) -> String {
    let b = &s.board;
    let show = chalk::Show { title: Some(&s.title), places: what.places, only_open: what.only_open, inside: what.inside, level: what.level, only: None };
    let (lines, below) = chalk::written(b, &show);
    let mut out = vec![lines.trim_end().to_string()];
    if b.items.is_empty() {
        out.push("(empty)".into());
    } else if what.only_open && !b.items.values().any(Item::is_open) {
        out.push("(nothing is open)".into());
    }
    let mut more = vec![];
    let names = |ids: Vec<String>| ids.iter().map(|i| chalk::name_of(b, i)).collect::<Vec<_>>().join(", ");
    if let Some(b) = below {
        more.push(format!("Between things that are deeper inside: {b}"));
    }
    let person = s.person();
    let loose = b.items.values().filter(|i| i.kind == Kind::Pen || i.kind == Kind::Arrow && (i.from.is_none() || i.to.is_none())).count();
    if loose > 0 {
        more.push(format!("Not shown here: {loose} pen strokes and loose arrows. Use picture to see them."));
    }
    if let (Some(v), true) = (s.view(), what.places) {
        more.push(format!("{person} is looking at {}", spot(&v)));
    }
    if let Some(b) = s.level() {
        more.push(format!("{person} is inside {}", chalk::name_of(&s.board, &b)));
    }
    let selected = s.selection();
    if !selected.is_empty() {
        more.push(format!("{person} selected: {}", names(selected)));
    }
    let mut held: Vec<String> = s.held().into_iter().collect();
    if !held.is_empty() {
        held.sort();
        more.push(format!("{person} is holding: {}", names(held)));
    }
    let you = |name: &str| s.agents.get(key).is_some_and(|a| a.who.name == name);
    let said = s.lines.iter().rev().filter(|l| l.step.is_none() && l.heard).take(3);
    let said: Vec<String> = said
        .map(|l| {
            let who = if l.said.agent && you(&l.said.who) { "you".into() } else { l.said.who.clone() };
            store::Said { who, text: short(&l.said.text, 200), ..l.said.clone() }.words()
        })
        .collect();
    if !said.is_empty() {
        more.push("Chat so far:".into());
        more.extend(said.into_iter().rev());
    }
    more.extend(crate::frame::words(s, hub));
    if !more.is_empty() {
        out.push("--- also".into());
        out.extend(more);
    }
    out.join("\n")
}

struct Net {
    before: Option<Fields>,
    after: Option<Fields>,
    who: String,
    /// Set when every change so far was an undo or redo, which is told in its own words.
    about: Option<String>,
}

/// Everything that was done to each item after `since`, joined into one change per item.
struct Joined {
    abouts: Vec<String>,
    order: Vec<String>,
    net: HashMap<String, Net>,
}

fn join(s: &State, since: u64, not: Option<&str>) -> Joined {
    // A script on the command line is a new visitor each time, but knows what it did itself.
    let visitor = not.filter(|k| k.starts_with("visit:")).and_then(|k| s.agents.get(k)).map(|a| a.who.name.clone());
    let own = |l: &crate::hub::Log| not.is_some_and(|k| l.who.key == k) || l.who.key.starts_with("visit:") && Some(&l.who.name) == visitor.as_ref();
    let mut all = Joined { abouts: vec![], order: vec![], net: HashMap::new() };
    for l in s.log.iter().filter(|l| l.seq > since) {
        if not.is_none() && l.who.agent || own(l) {
            continue;
        }
        if let Some(about) = &l.about {
            all.abouts.push(format!("{} {about}", l.who.name));
        }
        for e in &l.edits {
            if e.id == crate::hub::TITLE {
                if let Some(t) = e.after.as_ref().and_then(|f| f["title"].as_str()).filter(|_| l.about.is_none()) {
                    all.abouts.push(format!("{} named the board \"{t}\"", l.who.name));
                }
                continue;
            }
            if !all.order.contains(&e.id) {
                all.order.push(e.id.clone());
            }
            match all.net.get_mut(&e.id) {
                None => {
                    let net = Net { before: e.before.clone(), after: e.after.clone(), who: l.who.name.clone(), about: l.about.clone() };
                    all.net.insert(e.id.clone(), net);
                }
                Some(n) => {
                    if let (Some(b), Some(more), true) = (&mut n.before, &e.before, n.after.is_some()) {
                        more.iter().for_each(|(k, v)| {
                            b.entry(k.clone()).or_insert(v.clone());
                        });
                    }
                    n.after = match (n.after.take(), &e.after) {
                        (Some(mut a), Some(more)) => {
                            more.iter().for_each(|(k, v)| {
                                a.insert(k.clone(), v.clone());
                            });
                            Some(a)
                        }
                        (_, a) => a.clone(),
                    };
                    if l.about.is_none() {
                        n.about = None;
                    }
                    if !n.who.split(" and ").any(|w| w == l.who.name) {
                        n.who = format!("{} and {}", n.who, l.who.name);
                    }
                }
            }
        }
    }
    all
}

impl Net {
    /// The fields that ended up different.
    fn changed(&self) -> HashSet<String> {
        match (&self.before, &self.after) {
            (Some(b), Some(a)) => a.iter().filter(|(k, v)| b.get(*k).unwrap_or(&Value::Null) != *v).map(|(k, _)| k.clone()).collect(),
            (None, Some(a)) => a.keys().cloned().collect(),
            _ => HashSet::new(),
        }
    }

    /// How far it went, unless it is too little to mention.
    fn moved(&self) -> Option<(f64, f64)> {
        let (b, a) = (self.before.as_ref()?, self.after.as_ref()?);
        let number = |f: &Fields, k: &str| f.get(k).and_then(Value::as_f64);
        let d = |k| Some(number(a, k)? - number(b, k)?);
        let (dx, dy) = (d("x").unwrap_or(0.0), d("y").unwrap_or(0.0));
        (dx.abs() + dy.abs() >= 6.0).then_some((dx, dy))
    }

    /// What was done to it, in words.
    fn did(&self, s: &State, id: &str, along: usize) -> Vec<String> {
        let (Some(b), Some(_), Some(i)) = (&self.before, &self.after, s.board.get(id)) else { return vec![] };
        let changed = self.changed();
        let has = |k: &str| changed.contains(k);
        let mut did = vec![];
        if has("inside") {
            did.push(i.inside.as_ref().map_or("took it out onto the page".into(), |b| format!("put it inside {}", chalk::name_of(&s.board, b))));
        } else if self.moved().is_some() {
            let more = if along > 0 { format!(" with the {along} things in it") } else { String::new() };
            did.push(format!("moved it{more} to {:.0},{:.0}{}", i.x, i.y, inside(&s.board, id)));
        } else if (has("w") || has("h")) && !(i.kind == Kind::Table && has("text")) {
            did.push(format!("made it {:.0}x{:.0}", i.w, i.h));
        }
        if has("text") {
            let old = b.get("text").and_then(Value::as_str).unwrap_or("");
            if i.kind == Kind::Table {
                // Only the rows that are new or gone, as lines of a table.
                let (was, is): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), i.text.split('\n').collect());
                let list = |a: &[&str], b: &[&str]| a.iter().filter(|r| !b.contains(r)).take(12).map(|r| format!("| {r} |")).collect::<Vec<_>>().join(" ");
                let (new, gone) = (list(&is, &was), list(&was, &is));
                did.push(["now has ", &new, if gone.is_empty() { "" } else { " instead of " }, &gone].concat());
            } else {
                did.push(format!("changed the words from \"{}\" to \"{}\"", short(old, 200), i.text));
            }
        }
        if has("maybe") {
            did.push(if i.maybe { "made it a suggestion".into() } else { "kept it, so it is no suggestion any more".into() });
        }
        if has("done") {
            did.push(match i.done {
                Some(true) => "marked it done".into(),
                Some(false) => "marked it not done".into(),
                None => "removed the done mark".into(),
            });
        }
        if has("state") {
            did.push(i.state.map_or("removed its state".into(), |t| format!("marked it as {}", crate::look::look().states[t.word()].to_lowercase())));
        }
        if has("icon") {
            did.push(if i.icon.is_empty() { "removed its icon".into() } else { format!("gave it the icon {}", i.icon) });
        }
        if has("same") {
            did.push(match i.same.as_deref() {
                Some(b) => format!("gave it the same inside as {}", chalk::name_of(&s.board, b)),
                None => "gave it an inside of its own".into(),
            });
        }
        if has("facts") {
            let was = b.get("facts").and_then(|f| f.as_object().cloned()).unwrap_or_default();
            let new: Vec<String> = i.facts.iter().filter(|(n, v)| was.get(n).and_then(serde_json::Value::as_str) != Some(v)).map(|(n, v)| format!("{n} {v}")).collect();
            let gone: Vec<&str> = was.keys().filter(|n| !i.facts.iter().any(|f| f.0 == **n)).map(String::as_str).collect();
            if !new.is_empty() {
                did.push(format!("says {}", new.join(" and ")));
            }
            if !gone.is_empty() {
                did.push(format!("took away its {}", gone.join(" and ")));
            }
        }
        if has("times") {
            did.push(if i.times > 1 { format!("says that it is there {} times", i.times) } else { "says that it is there once".into() });
        }
        if has("meaning") {
            did.push(i.meaning.map_or("removed its meaning".into(), |m| format!("marked it as {}", m.word())));
        }
        if has("from") || has("to") || has("start") || has("end") {
            did.push(format!("connected it as {}", describe(&s.board, i)));
        }
        if has("with") {
            did.push(if i.with.is_empty() { "took away what was laid over the chart".into() } else { format!("tuned the chart with {}", short(&i.with, 200)) });
        }
        if has("goal") {
            did.push(if i.goal.is_empty() { "took the goal away".into() } else { format!("set the goal to {}", i.goal) });
        }
        for (field, word) in
            [("kind", i.kind.word()), ("shape", i.shape.word()), ("color", &i.color), ("style", i.style.word()), ("size", i.size.word())]
        {
            if has(field) && field == "style" && i.kind == Kind::Table {
                did.push(if crate::chart::is_style(i.style) { format!("shows it as [{word}]") } else { "shows it as a table".into() });
            } else if has(field) {
                did.push(format!("set {field} to {word}"));
            }
        }
        did
    }
}

/// What changed after `since`, joined per item, in words. `not` leaves out one agent's own changes;
/// without it only what people did is told.
pub fn changes(s: &State, since: u64, not: Option<&str>) -> Vec<String> {
    let Joined { abouts: mut out, order, net } = join(s, since, not);
    if order.is_empty() {
        return out;
    }
    let names = chalk::names(&s.board);
    // Things that only travelled along with their section are counted, not listed.
    let mut along: HashMap<String, usize> = HashMap::new();
    let mut quiet: HashSet<String> = HashSet::new();
    for id in &order {
        let Some(section) = s.board.get(id).filter(|i| i.kind == Kind::Section) else { continue };
        let Some(d) = net[id].moved() else { continue };
        for c in s.board.contents(&section.id) {
            if let Some(n) = net.get(&c) {
                let only = n.after.as_ref().is_some_and(|a| a.keys().all(|k| k == "x" || k == "y" || k == "start" || k == "end"));
                if only && n.moved() == Some(d) && quiet.insert(c) {
                    *along.entry(id.clone()).or_default() += 1;
                }
            }
        }
    }
    for id in order {
        let n = &net[&id];
        if quiet.contains(&id) || n.about.is_some() {
            continue;
        }
        let who = &n.who;
        match (&n.before, &n.after) {
            (None, None) => {}
            (Some(b), None) => {
                let get = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                let words = get("text");
                let what = if get("kind") == "arrow" { format!("the arrow {} -> {}", get("from"), get("to")) } else { words };
                let how = if b.get("maybe").is_some() { "dropped the suggestion" } else { "removed" };
                out.push(format!("{who} {how} {}", if what.is_empty() { id.clone() } else { short(&what, 120) }));
            }
            (None, Some(_)) => {
                let Some(i) = s.board.get(&id) else { continue };
                out.push(format!("{who} added {}{}", describe(&s.board, i), inside(&s.board, &id)));
            }
            _ => {
                let did = n.did(s, &id, along.get(&id).copied().unwrap_or(0));
                if !did.is_empty() {
                    out.push(format!("{who} changed \"{}\": {}", names.get(&id).unwrap_or(&id).trim_matches('"'), did.join(", ")));
                }
            }
        }
    }
    const MOST: usize = 60;
    if out.len() > MOST {
        let more = out.len() - MOST;
        out.truncate(MOST);
        out.push(format!("and {more} more. Call look for the whole board."));
    }
    out
}

/// What a person did to one item that an agent has not been told yet.
pub struct Untold {
    /// Fields that are different now.
    pub fields: HashSet<String>,
    pub gone: bool,
    /// "Sam moved it to 400,200"
    pub did: String,
}

impl Untold {
    pub fn any_of(&self, fields: &[&str]) -> bool {
        fields.iter().any(|f| self.fields.contains(*f))
    }
}

/// Everything people did after `since`. An agent that has not been told works from an old picture of these items.
pub fn untold(s: &State, since: u64) -> HashMap<String, Untold> {
    let Joined { order, net, .. } = join(s, since, None);
    let mut out = HashMap::new();
    for id in order {
        let n = &net[&id];
        let mut fields = n.changed();
        ["z", "by", "edited_by"].iter().for_each(|f| {
            fields.remove(*f);
        });
        let gone = n.after.is_none() && n.before.is_some();
        if !gone && (fields.is_empty() || s.board.get(&id).is_none()) {
            continue;
        }
        let did = match (&n.about, &n.before) {
            _ if gone => "removed it".into(),
            (Some(about), _) => about.clone(),
            (_, None) => "added it".into(),
            _ => {
                let did = n.did(s, &id, 0);
                if did.is_empty() { "moved it a little".into() } else { did.join(", ") }
            }
        };
        out.insert(id, Untold { fields, gone, did: format!("{} {did}", n.who) });
    }
    out
}

fn inside(b: &Board, id: &str) -> String {
    let section = b.parent(id).map_or(String::new(), |p| format!(", in {}", chalk::name_of(b, &p.id)));
    // The way to a section says the box as well.
    let box_ = b.get(id).and_then(|i| i.inside.as_ref()).filter(|_| section.is_empty());
    box_.map_or(section, |b_| format!(", inside {}", chalk::name_of(b, b_)))
}
