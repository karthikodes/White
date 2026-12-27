//! Boxes inside boxes. An item says which box it lives in, and every box with something in it is a level of its own,
//! with its own coordinates: two items on different levels cannot be compared by their places. So whoever asks what is
//! near what, takes one level as a board of its own (`Board::level`) and puts the outcome back.

use crate::model::{Board, Fields, Item, Kind};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// The box a level belongs to. `None` is the page itself.
pub type Level = Option<String>;

/// Who lives where, also for things that are not on the board yet.
#[derive(Clone, Debug, Default)]
pub struct Tree(HashMap<String, Level>);

impl Tree {
    pub fn put(&mut self, id: &str, home: Level) {
        self.0.insert(id.into(), home);
    }
    pub fn has(&self, id: &str) -> bool {
        self.0.contains_key(id)
    }
    pub fn home(&self, id: &str) -> Option<&str> {
        self.0.get(id)?.as_deref()
    }
    /// The boxes around an item, the nearest first.
    pub fn around<'a>(&'a self, id: &str) -> impl Iterator<Item = &'a str> {
        // No box is inside itself, but a wrong file may say so before it is mended.
        std::iter::successors(self.home(id), |b| self.home(b)).take(self.0.len())
    }
    pub fn depth(&self, id: &str) -> usize {
        self.around(id).count()
    }
    pub fn is_within(&self, id: &str, box_: &str) -> bool {
        self.around(id).any(|b| b == box_)
    }
    /// What one sees of an item on a level: itself, or the box on that level that it is in. `None` if it is elsewhere.
    pub fn seen_on(&self, id: &str, level: Option<&str>) -> Option<String> {
        let mut at = self.0.get_key_value(id)?.0.as_str();
        for _ in 0..=self.0.len() {
            match self.home(at) {
                home if home == level => return Some(at.into()),
                Some(home) => at = home,
                None => return None,
            }
        }
        None
    }
    /// The level on which both can be seen: that is where an arrow between them lies.
    pub fn meet(&self, a: &str, b: &str) -> Level {
        let around: HashSet<&str> = self.around(a).collect();
        self.around(b).find(|l| around.contains(l)).map(str::to_string)
    }
}

/// Which kinds of things can have an inside. A section shows what is in it anyway.
pub fn can_hold(kind: Kind) -> bool {
    matches!(kind, Kind::Box | Kind::Note | Kind::Text | Kind::Image | Kind::Drawing)
}

impl Board {
    pub fn has_levels(&self) -> bool {
        self.items.values().any(|i| i.inside.is_some())
    }
    pub fn tree(&self) -> Tree {
        Tree(self.solids().map(|i| (i.id.clone(), i.inside.clone())).collect())
    }
    /// The level an item lies on. An arrow lies where its two ends can both be seen.
    pub fn home(&self, tree: &Tree, id: &str) -> Level {
        match self.get(id) {
            Some(Item { from: Some(a), to: Some(b), .. }) => tree.meet(a, b),
            i => i?.inside.clone(),
        }
    }

    /// The page and every box with something in it, outer ones first.
    pub fn levels(&self) -> Vec<Level> {
        let tree = self.tree();
        let boxes: HashSet<&String> = self.items.values().filter_map(|i| i.inside.as_ref()).collect();
        let mut boxes: Vec<(usize, i64, &String)> = boxes.into_iter().map(|b| (tree.depth(b), self.get(b).map_or(0, |i| i.z), b)).collect();
        boxes.sort();
        [None].into_iter().chain(boxes.into_iter().map(|b| Some(b.2.clone()))).collect()
    }

    /// One level as a board of its own. An arrow that ends deeper ends at the box one can see, and keeps its name.
    pub fn level(&self, tree: &Tree, level: Option<&str>) -> Board {
        let mut out = Board { form: self.form.clone(), snug: self.snug, palette: self.palette.clone(), ..Default::default() };
        let mut pairs = HashSet::new();
        let mut lifted = vec![];
        for i in self.items.values() {
            match (&i.from, &i.to) {
                (Some(a), Some(b)) => {
                    let (Some(from), Some(to)) = (tree.seen_on(a, level), tree.seen_on(b, level)) else { continue };
                    if from == to {
                        continue;
                    }
                    if from == *a && to == *b {
                        pairs.insert((from, to));
                    } else {
                        lifted.push(Item { from: Some(from), to: Some(to), inside: None, ..i.clone() });
                        continue;
                    }
                }
                _ if i.inside.as_deref() != level => continue,
                _ => {}
            }
            out.items.insert(i.id.clone(), Item { inside: None, ..i.clone() });
        }
        for i in lifted {
            if pairs.insert((i.from.clone().unwrap(), i.to.clone().unwrap())) {
                out.items.insert(i.id.clone(), i);
            }
        }
        out
    }

    /// Everything in a box, at any depth, outer things first. Arrows that hang on it are not named here.
    pub fn deep(&self, id: &str) -> Vec<String> {
        let mut inside: HashMap<&str, Vec<&Item>> = HashMap::new();
        for i in self.items.values() {
            if let Some(b) = &i.inside {
                inside.entry(b).or_default().push(i);
            }
        }
        let mut all: Vec<String> = vec![];
        let mut next = vec![id];
        while let Some(b) = next.pop() {
            // Taken out, so that a circle ends.
            for i in inside.remove(b).unwrap_or_default() {
                all.push(i.id.clone());
                next.push(&i.id);
            }
        }
        all
    }

    /// How much is in each box, at any depth, and how much of it is open.
    pub fn counts(&self, tree: &Tree) -> HashMap<String, (usize, usize)> {
        let mut out: HashMap<String, (usize, usize)> = HashMap::new();
        for i in self.solids().filter(|i| i.inside.is_some() && !crate::snug::is_title(i) && !matches!(i.kind, Kind::Section | Kind::Pen) && self.drawing_of(i).is_none()) {
            for b in tree.around(&i.id).filter(|b| self.get(b).is_none_or(|b| b.kind != Kind::Drawing)) {
                let c = out.entry(b.into()).or_default();
                c.0 += 1;
                c.1 += usize::from(i.is_open());
            }
        }
        // One that shares an inside says how much is there, too.
        for s in self.items.values().filter(|i| i.same.is_some()) {
            let there = out.get(self.source(&s.id)).copied().unwrap_or_default();
            if self.source(&s.id) != s.id {
                out.insert(s.id.clone(), there);
            }
        }
        out
    }

    /// The boxes around one item, the nearest first. For many items at once a `Tree` is quicker.
    pub fn around(&self, id: &str) -> impl Iterator<Item = &str> {
        let up = |i: &str| self.get(i).and_then(|i| i.inside.as_deref());
        std::iter::successors(up(id), move |b| up(b)).take(self.items.len())
    }
    /// Whether the way up from an item leads back to it.
    fn holds_itself(&self, id: &str) -> bool {
        self.around(id).any(|b| b == id)
    }

    /// Whether an item can move into a box: it is there, can hold something, and is not in the item itself.
    pub fn takes(&self, box_: &str, id: &str) -> bool {
        self.get(box_).is_some_and(|b| can_hold(b.kind)) && !self.is_piece(box_) && box_ != id && !self.around(box_).any(|b| b == id) && !(self.has_shares() && (self.source(id) == box_ || self.leads_to(id, box_)))
    }

    // One inside for several boxes

    fn has_shares(&self) -> bool {
        self.items.values().any(|i| i.same.is_some())
    }
    /// Where the inside of a box really is: in itself, or in the one it shares it with.
    pub fn source<'a>(&'a self, id: &'a str) -> &'a str {
        self.sources(id).last().unwrap_or(id)
    }
    /// The box itself, the one it names, the one that one names, and so on. A wrong file may lead round in a circle.
    fn sources<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        let next = |b: &&'a str| self.get(b)?.same.as_deref().filter(|s| self.items.contains_key(*s));
        std::iter::successors(Some(id), next).take(self.items.len() + 1)
    }
    /// The boxes that say they have the inside of this one, oldest first.
    pub fn sharers(&self, id: &str) -> Vec<&Item> {
        let mut all: Vec<&Item> = self.items.values().filter(|i| i.same.as_deref() == Some(id)).collect();
        all.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
        all
    }
    /// Whether one gets from the inside of one box to another item, going into every box on the way.
    fn leads_to(&self, from: &str, to: &str) -> bool {
        let mut inside: HashMap<&str, Vec<&str>> = HashMap::new();
        self.items.values().filter_map(|i| Some((i.inside.as_deref()?, i.id.as_str()))).for_each(|(b, i)| inside.entry(b).or_default().push(i));
        let (mut next, mut seen) = (vec![self.source(from)], HashSet::new());
        while let Some(b) = next.pop() {
            if !seen.insert(b) {
                continue;
            }
            for i in inside.get(b).into_iter().flatten() {
                if *i == to {
                    return true;
                }
                next.push(self.source(i));
            }
        }
        false
    }
    /// Why a box cannot have the inside of another one, if so.
    pub fn no_share(&self, id: &str, with: &str) -> Option<&'static str> {
        let real = self.source(with);
        if !self.get(with).is_some_and(|b| can_hold(b.kind)) {
            Some("that cannot have anything inside")
        } else if self.sources(with).any(|b| b == id) {
            Some("that is its own inside")
        } else if self.items.values().any(|i| i.inside.as_deref() == Some(id)) {
            Some("it has things of its own inside")
        } else if self.leads_to(real, id) {
            Some("it would be inside itself")
        } else {
            None
        }
    }
    /// Before a box goes for good: if others share its inside, that moves to the oldest of them which stays, and the rest share it from
    /// there. The same for boxes further in. Returns what changed, as (id, before, after).
    pub fn hand_over(&mut self, id: &str) -> Vec<(String, Fields, Fields)> {
        if !self.has_shares() {
            return vec![];
        }
        let mut given: Vec<String> = vec![];
        let mut done = vec![];
        loop {
            let going: HashSet<String> = [id.to_string()].into_iter().chain(self.deep(id)).collect();
            let next = going.iter().filter(|b| !given.contains(b)).find_map(|b| {
                let stay: Vec<String> = self.sharers(b).into_iter().filter(|s| !going.contains(&s.id)).map(|s| s.id.clone()).collect();
                (!stay.is_empty()).then(|| (b.clone(), stay))
            });
            let Some((from, stay)) = next else { return done };
            // One that only shares itself leaves nothing but the way to the real one.
            let further = self.items[&from].same.clone();
            let heir = further.clone().unwrap_or_else(|| stay[0].clone());
            let kids: Vec<String> = self.items.values().filter(|i| i.inside.as_deref() == Some(&from)).map(|i| i.id.clone()).collect();
            let mut set = |id: &str, field: &str, v: Value| {
                let i = self.items.get_mut(id).unwrap();
                let was = i.clone();
                let _ = i.set(field, &v);
                let (before, after) = was.difference(i);
                done.push((id.to_string(), before, after));
            };
            for s in &stay {
                set(s, "same", if *s == heir { Value::Null } else { json!(heir) });
            }
            kids.iter().for_each(|k| set(k, "inside", json!(heir)));
            given.push(from);
        }
    }

    /// Sends home what lives in a box that is not there, in something that cannot hold it, or in itself. Says which.
    pub fn mend(&mut self) -> Vec<String> {
        // The same for a shared inside: what is really in a box comes before what it says it shares.
        let shares: Vec<(String, String)> = self.in_order().iter().filter_map(|i| Some((i.id.clone(), i.same.clone()?))).collect();
        for (id, with) in shares {
            let real = self.source(&with).to_string();
            let wrong = !can_hold(self.items[&id].kind) || self.no_share(&id, &with).is_some();
            self.items.get_mut(&id).unwrap().same = (!wrong).then_some(real);
        }
        if !self.has_levels() {
            return vec![];
        }
        let mut sent = vec![];
        let ids: Vec<String> = self.in_order().iter().filter(|i| i.inside.is_some()).map(|i| i.id.clone()).collect();
        for id in ids {
            let b = self.items[&id].inside.as_deref().unwrap();
            if !self.get(b).is_some_and(|b| can_hold(b.kind)) || self.is_piece(b) || self.holds_itself(&id) {
                self.items.get_mut(&id).unwrap().inside = None;
                sent.push(id);
            }
        }
        sent
    }
}

// Where the inside is drawn in its box, while one zooms in. Only the page draws that. The formula is here as well because
// the tests write the numbers from it that the page has to come to.
#[cfg(test)]
pub use room::{Room, room};
#[cfg(test)]
mod room {
    use crate::model::Rect;

    /// The title keeps so much of the height of a box, and there is so much air around the rest.
    const TITLE: f64 = 0.31;
    const AIR: f64 = 0.05;
    /// One note in a big box is not blown up.
    const LEAST: (f64, f64) = (900.0, 520.0);

    /// A point of the inside is drawn at `x + px * scale`, `y + py * scale`.
    pub struct Room {
        pub scale: f64,
        pub x: f64,
        pub y: f64,
    }

    /// `inside` is the bounds of what is in the box, in its own coordinates.
    pub fn room(box_: &Rect, inside: Option<Rect>) -> Room {
        let b = inside.unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let (w, h) = (b.w.max(LEAST.0), b.h.max(LEAST.1));
        let (rw, rh) = (box_.w * (1.0 - 2.0 * AIR), box_.h * (1.0 - TITLE - AIR));
        let scale = (rw / w).min(rh / h);
        Room { scale, x: box_.cx() - b.cx() * scale, y: box_.y + box_.h * TITLE + rh / 2.0 - b.cy() * scale }
    }
}
