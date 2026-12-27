//! A working copy of the board on which one agent step is worked out before anything is applied.
//! Knows which section holds what, finds free spots, grows sections and makes room, and never
//! moves anything a person is holding.

use crate::look::{outer, pad, pad_above};
use crate::model::{Board, Item, Kind, Rect};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

pub const PAD: f64 = 24.0;
/// Closest two items may be, and the distance left when one has to step aside.
const NEAR: f64 = 18.0;
const ASIDE: f64 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dir {
    Right,
    Left,
    Above,
    Below,
    Any,
}

#[derive(Clone)]
pub struct Desk<'a> {
    pub board: Board,
    pub held: &'a HashSet<String>,
    /// Items a person has moved without this agent knowing yet. They keep their place too.
    pub kept: HashSet<String>,
    /// The same for size.
    pub sized: HashSet<String>,
    /// Which section each item sits in. Kept by name, so growing a section cannot swallow a neighbour.
    pub parent: HashMap<String, String>,
    /// Existing items that stepped aside to make room.
    pub pushed: BTreeSet<String>,
    /// New things that have a line across the board above them.
    pub rules: HashSet<String>,
    /// Rows of forms this board may follow.
    pub forms: Vec<crate::page::Rows>,
    /// What an agent said about where new sections stand to each other.
    pub hints: Vec<(String, Dir, String)>,
}

/// The frame of a section around what is in it.
pub fn around(all: &Rect, s: &Item) -> Rect {
    let r = all.grow(pad(s));
    let more = pad_above(s) - pad(s);
    Rect::new(r.x, r.y - more, r.w, r.h + more)
}

impl<'a> Desk<'a> {
    pub fn new(board: &Board, held: &'a HashSet<String>, kept: HashSet<String>, sized: HashSet<String>) -> Self {
        let mut parent = HashMap::new();
        let homes = board.homes();
        for item in board.items.values() {
            let inside = match (item.kind, item.start.or(item.end)) {
                (Kind::Arrow, Some(p)) => board.section_at(&Rect::new(p[0], p[1], 0.0, 0.0), None),
                (Kind::Arrow, None) => None,
                _ => homes.get(&item.id).and_then(|p| board.get(p)),
            };
            if let Some(s) = inside {
                parent.insert(item.id.clone(), s.id.clone());
            }
        }
        Desk { board: board.clone(), held, kept, sized, parent, pushed: BTreeSet::new(), rules: HashSet::new(), forms: vec![], hints: vec![] }
    }

    /// The room an item takes, a section with the name above it.
    pub fn rect(&self, id: &str) -> Rect {
        self.board.get(id).map_or(Rect::new(0.0, 0.0, 0.0, 0.0), outer)
    }
    /// The item alone, which is where arrows end.
    pub fn bare(&self, id: &str) -> Rect {
        self.board.get(id).map_or(Rect::new(0.0, 0.0, 0.0, 0.0), Item::rect)
    }
    /// Puts an item so that its room begins there.
    pub fn set_down(&mut self, id: &str, at: (f64, f64)) {
        if let Some(i) = self.board.items.get_mut(id) {
            (i.x, i.y) = (at.0, at.1 + crate::look::over(i));
        }
    }

    /// The item and, for a section, everything in it.
    pub fn unit(&self, id: &str) -> Vec<String> {
        let mut all = vec![id.to_string()];
        let mut at = 0;
        while at < all.len() {
            let here = all[at].clone();
            let mut children: Vec<String> =
                self.parent.iter().filter(|(_, p)| **p == here).map(|(c, _)| c.clone()).collect();
            children.sort();
            all.extend(children);
            at += 1;
        }
        all
    }

    /// True if a person's hand, or a move this agent does not know of, keeps any of it where it is.
    pub fn is_fixed(&self, id: &str) -> bool {
        self.unit(id).iter().any(|i| self.held.contains(i) || self.kept.contains(i) || self.board.get(i).is_some_and(|i| i.exact))
    }

    /// Moves something because somebody said so, also what stays put otherwise.
    pub fn move_as_said(&mut self, id: &str, x: f64, y: f64) -> bool {
        let unit = self.unit(id);
        let exact: Vec<String> = unit.into_iter().filter(|i| self.board.get(i).is_some_and(|i| i.exact)).collect();
        exact.iter().for_each(|i| self.board.items.get_mut(i).unwrap().exact = false);
        let done = self.move_unit(id, x, y);
        exact.iter().for_each(|i| self.board.items.get_mut(i).unwrap().exact = true);
        done
    }
    /// Moves an item, with its contents if it is a section. Refuses if any of it is fixed.
    pub fn move_unit(&mut self, id: &str, x: f64, y: f64) -> bool {
        let r = self.rect(id);
        let (dx, dy) = ((x - r.x).round(), (y - r.y).round());
        if dx == 0.0 && dy == 0.0 {
            return true;
        }
        if self.is_fixed(id) {
            return false;
        }
        for i in self.unit(id) {
            self.board.shift(&i, dx, dy);
        }
        true
    }

    /// The item itself, or the section around it, that lies directly in `level` (`None` is the open board).
    pub fn at_level(&self, id: &str, level: Option<&str>) -> Option<String> {
        let mut at = id.to_string();
        for _ in 0..50 {
            match self.parent.get(&at) {
                p if p.map(String::as_str) == level => return Some(at),
                Some(p) => at = p.clone(),
                None => return None,
            }
        }
        None
    }

    fn ancestors(&self, parent: Option<&str>) -> Vec<String> {
        let mut out = vec![];
        let mut at = parent.map(str::to_string);
        while let Some(id) = at {
            at = self.parent.get(&id).cloned();
            out.push(id);
            if out.len() > 50 {
                break;
            }
        }
        out
    }

    /// What a new thing in `parent` must stay clear of.
    fn walls(&self, parent: Option<&str>, skip: &HashSet<String>) -> Vec<Rect> {
        let own = self.ancestors(parent);
        self.board.solids().filter(|i| !own.contains(&i.id) && !skip.contains(&i.id)).map(outer).collect()
    }

    /// The free spot for a `w` by `h` thing nearest to where it is wanted.
    pub fn free_spot(
        &self, w: f64, h: f64, want: (f64, f64), dir: Dir, parent: Option<&str>, skip: &HashSet<String>,
    ) -> (f64, f64) {
        let walls = self.walls(parent, skip);
        let free = |x: f64, y: f64| {
            let r = Rect::new(x, y, w, h).grow(NEAR);
            !walls.iter().any(|b| b.touches(&r))
        };
        if free(want.0, want.1) {
            return want;
        }
        let near = |v: &mut Vec<f64>, to: f64, most: usize| {
            v.sort_by(|a, b| (a - to).abs().total_cmp(&(b - to).abs()));
            v.dedup();
            v.truncate(most);
        };
        let mut xs: Vec<f64> = walls.iter().flat_map(|b| [b.right() + ASIDE, b.x - ASIDE - w]).collect();
        let mut ys: Vec<f64> = walls.iter().flat_map(|b| [b.bottom() + ASIDE, b.y - ASIDE - h]).collect();
        xs.push(want.0);
        ys.push(want.1);
        match dir {
            Dir::Right => xs.retain(|x| *x >= want.0),
            Dir::Left => xs.retain(|x| *x <= want.0),
            Dir::Below => ys.retain(|y| *y >= want.1),
            Dir::Above => ys.retain(|y| *y <= want.1),
            Dir::Any => {}
        }
        near(&mut xs, want.0, 80);
        near(&mut ys, want.1, 80);
        let mut spots: Vec<(f64, f64, f64)> = vec![];
        for &x in &xs {
            for &y in &ys {
                let (dx, dy) = (x - want.0, y - want.1);
                // Going back over where you came from is a little worse than going on.
                let (ax, ay) = (if dx < 0.0 { -dx * 1.1 } else { dx }, if dy < 0.0 { -dy * 1.1 } else { dy });
                let cost = match dir {
                    Dir::Right | Dir::Left => ax * 2.0 + ay,
                    Dir::Above | Dir::Below => ax + ay * 2.0,
                    Dir::Any => ax + ay,
                };
                spots.push((cost, x, y));
            }
        }
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        spots.iter().find(|s| free(s.1, s.2)).map(|s| (s.1, s.2)).unwrap_or_else(|| {
            let right = walls.iter().map(Rect::right).fold(want.0, f64::max);
            (right + ASIDE, want.1)
        })
    }

    /// Next spot inside a section, in reading order. May lie outside its present edge: call `settle` after.
    pub fn spot_inside(&self, section: &str, w: f64, h: f64, skip: &HashSet<String>) -> (f64, f64) {
        let Some(s) = self.board.get(section) else { return (0.0, 0.0) };
        let (left, top) = (s.x + pad(s), s.y + pad_above(s));
        let inside: Vec<Rect> = self
            .parent
            .iter()
            .filter(|(c, p)| *p == section && !skip.contains(*c))
            .filter_map(|(c, _)| self.board.get(c).filter(|i| i.is_solid()).map(outer))
            .collect();
        let Some(all) = Rect::around(&inside) else { return (left, top) };
        let gap = 24.0;
        let free = |x: f64, y: f64| !inside.iter().any(|b| b.touches(&Rect::new(x, y, w, h).grow(NEAR)));
        let mut xs = vec![left];
        xs.extend(inside.iter().map(|b| b.right() + gap));
        let mut ys = vec![top];
        ys.extend(inside.iter().flat_map(|b| [b.y, b.bottom() + gap]));
        ys.sort_by(f64::total_cmp);
        xs.sort_by(f64::total_cmp);
        for &y in &ys {
            for &x in &xs {
                if x + w <= s.x + s.w - pad(s) + 1.0 && y + h <= s.y + s.h - pad(s) + 1.0 && free(x, y) {
                    return (x, y);
                }
            }
        }
        // Full: grow to whichever side keeps the section closest to a comfortable landscape shape.
        let (wide, tall) = ((all.right() + gap, inside[0].y.min(all.y)), (left, all.bottom() + gap));
        let skew = |right: f64, bottom: f64| ((right - left) / (bottom - top).max(1.0) / 2.4).ln().abs();
        let a = skew(wide.0 + w, all.bottom().max(wide.1 + h));
        let b = skew(all.right().max(tall.0 + w), tall.1 + h);
        if a <= b { (wide.0, all.y) } else { tall }
    }

    /// After something in a section changed: grow the section around it, then make room outside.
    pub fn settle(&mut self, id: &str) {
        let mut at = Some(id.to_string());
        let mut guard = 0;
        while let Some(id) = at {
            self.make_room(&id);
            let up = self.parent.get(&id).cloned();
            if let Some(s) = &up {
                self.enclose(s);
            }
            at = up;
            guard += 1;
            if guard > 50 {
                break;
            }
        }
    }

    fn enclose(&mut self, section: &str) {
        if self.held.contains(section) {
            return;
        }
        let inside: Vec<Rect> = self
            .parent
            .iter()
            .filter(|(_, p)| *p == section)
            .filter_map(|(c, _)| self.board.get(c).filter(|i| i.is_solid()).map(outer))
            .collect();
        let (Some(all), Some(s)) = (Rect::around(&inside), self.board.items.get_mut(section)) else { return };
        let need = around(&all, s);
        let r = s.rect().union(&need);
        (s.x, s.y, s.w, s.h) = (r.x, r.y, r.w, r.h);
    }

    /// Makes a section exactly as big as its contents need.
    pub fn shrink_wrap(&mut self, section: &str) {
        if self.held.contains(section) {
            return;
        }
        if self.kept.contains(section) || self.sized.contains(section) {
            return self.enclose(section);
        }
        let first = self.unit(section).into_iter().skip(1);
        let inside: Vec<Rect> = first.filter_map(|c| self.board.get(&c).filter(|i| i.is_solid()).map(outer)).collect();
        let (Some(all), Some(s)) = (Rect::around(&inside), self.board.items.get_mut(section)) else { return };
        let title = crate::look::text_width(&s.text, crate::look::font_size(s.kind, s.size), crate::look::Role::Heading) + 12.0;
        let r = around(&all, s);
        (s.x, s.y, s.w, s.h) = (r.x, r.y, r.w.max(crate::look::up(title.min(320.0), 24.0)), r.h);
    }

    /// Neighbours on the same level that now overlap `id` step aside, and so on outward.
    /// Each neighbour only ever moves one way, so this always comes to rest.
    fn make_room(&mut self, id: &str) {
        let level = self.parent.get(id).cloned();
        let peers: Vec<String> = self
            .board
            .solids()
            .filter(|i| self.parent.get(&i.id) == level.as_ref())
            .map(|i| i.id.clone())
            .collect();
        let mut ways: HashMap<String, Dir> = HashMap::new();
        let mut queue = VecDeque::from([id.to_string()]);
        let mut moves = 0;
        while let Some(by) = queue.pop_front() {
            for other in &peers {
                if *other == by || !self.rect(&by).grow(NEAR - 2.0).touches(&self.rect(other)) {
                    continue;
                }
                moves += 1;
                if moves > 4000 {
                    return;
                }
                let (r, o) = (self.rect(&by), self.rect(other));
                let way = ways.get(other).or(ways.get(&by)).copied().unwrap_or_else(|| {
                    [
                        (r.right() - o.x, Dir::Right),
                        (r.bottom() - o.y, Dir::Below),
                        ((o.right() - r.x) * 1.4, Dir::Left),
                        ((o.bottom() - r.y) * 1.4, Dir::Above),
                    ]
                    .into_iter()
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap()
                    .1
                });
                if other != id && !self.is_fixed(other) {
                    self.step_aside(other, &r, way);
                    ways.insert(other.clone(), way);
                    queue.push_back(other.clone());
                } else if by != id {
                    // Pushed onto something that has to stay: go past it.
                    let way = ways[&by];
                    self.step_aside(&by, &o, way);
                    queue.push_back(by.clone());
                    break;
                }
            }
        }
    }

    fn step_aside(&mut self, id: &str, from: &Rect, way: Dir) {
        let r = self.rect(id);
        let gap = ASIDE - 1.0;
        let to = match way {
            Dir::Right => (from.right() + gap, r.y),
            Dir::Left => (from.x - gap - r.w, r.y),
            Dir::Above => (r.x, from.y - gap - r.h),
            _ => (r.x, from.bottom() + gap),
        };
        if self.move_unit(id, to.0, to.1) {
            self.pushed.insert(id.into());
        }
    }
}
