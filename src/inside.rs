//! Boxes inside boxes. An item says which box it lives in, and every box with something in it is a level of its own,
//! with its own coordinates: two items on different levels cannot be compared by their places. So whoever asks what is
//! near what, takes one level as a board of its own (`Board::level`) and puts the outcome back.

use crate::model::{Board, Item, Kind};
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
    matches!(kind, Kind::Box | Kind::Note | Kind::Text | Kind::Image)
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
        let mut out = Board { form: self.form.clone(), ..Default::default() };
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
        for i in self.solids().filter(|i| i.inside.is_some() && !matches!(i.kind, Kind::Section | Kind::Pen)) {
            for b in tree.around(&i.id) {
                let c = out.entry(b.into()).or_default();
                c.0 += 1;
                c.1 += usize::from(i.is_open());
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
        self.get(box_).is_some_and(|b| can_hold(b.kind)) && box_ != id && !self.around(box_).any(|b| b == id)
    }

    /// Sends home what lives in a box that is not there, in something that cannot hold it, or in itself. Says which.
    pub fn mend(&mut self) -> Vec<String> {
        if !self.has_levels() {
            return vec![];
        }
        let mut sent = vec![];
        let ids: Vec<String> = self.in_order().iter().filter(|i| i.inside.is_some()).map(|i| i.id.clone()).collect();
        for id in ids {
            let b = self.items[&id].inside.as_deref().unwrap();
            if !self.get(b).is_some_and(|b| can_hold(b.kind)) || self.holds_itself(&id) {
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
