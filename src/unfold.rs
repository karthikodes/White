//! Levels of a board: the same boxes, opened in place. A pure function from a board, a level and what somebody opened by
//! hand to where each thing is drawn. The board itself never changes, and with level 1 everything is where it is stored.
//!
//! An opened box needs more room and pushes the others away. Left stays left, above stays above, no gap gets smaller, and a
//! row stays a row: what could move or stay takes the middle. If nothing opens, nothing moves. It returns an ordinary flat board in which opened boxes are sections, so
//! pictures and exports need nothing else. When all of it gets too wide to be read at once, a row with an opened box in it, or
//! one inside an opened box, goes on in a second line. The page does the same; `web/tests/inside-cases.json` keeps the two equal.

use crate::inside::Tree;
use crate::look::over;
use crate::model::{Board, Item, Kind, Rect};
use crate::page::{CLEAR, LINES, MANY, fits};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The name of an opened box stands in a band at the top. There is some air around what is inside.
pub const BAND: f64 = 52.0;
pub const SIDE: f64 = 36.0;

#[derive(Debug, Default)]
pub struct View {
    /// Flat: everything that can be seen, in one set of coordinates.
    pub board: Board,
    /// Boxes that are open now.
    pub open: HashSet<String>,
    /// Arrows that stand for several, with how many.
    pub count: BTreeMap<String, usize>,
}

/// How wide rows may be on the level itself, and in the boxes that are open on it.
type Shape = (f64, f64);
const ONE_LINE: Shape = (f64::INFINITY, f64::INFINITY);

/// One thing on one axis: where it starts, how long it is, and how much longer it gets. Some keep the edge they have.
#[derive(Clone, Copy, Debug)]
struct Span {
    start: f64,
    size: f64,
    more: f64,
    edge: bool,
}

/// How far each thing moves so that everything that came before another one still does, with the same gap at least.
/// Between the least it has to move and the most it could, it takes the middle. Also returns how much longer it all gets.
fn spread(spans: &[Span]) -> (Vec<f64>, f64) {
    let tenth = |v: f64| (v * 10.0).round() as i64;
    let start: Vec<i64> = spans.iter().map(|s| tenth(s.start)).collect();
    let end: Vec<i64> = spans.iter().map(|s| tenth(s.start + s.size)).collect();
    let n = spans.len();
    let mut begin: HashMap<i64, usize> = HashMap::new();
    start.iter().for_each(|s| *begin.entry(*s).or_default() += 1);
    let sorted = |key: &dyn Fn(usize) -> (i64, i64)| {
        let mut all: Vec<usize> = (0..n).collect();
        all.sort_by_key(|&k| key(k));
        all
    };
    let (by_start, by_end) = (sorted(&|k| (start[k], end[k])), sorted(&|k| (end[k], start[k])));
    // From the left: behind everything that ends before it.
    let mut low = vec![0.0f64; n];
    let (mut done, mut most) = (0, 0.0f64);
    for &b in &by_start {
        while done < n && end[by_end[done]] <= start[b] && start[by_end[done]] < start[b] {
            most = most.max(low[by_end[done]] + spans[by_end[done]].more);
            done += 1;
        }
        low[b] = most;
    }
    let all = (0..n).map(|k| low[k] + spans[k].more).fold(0.0, f64::max);
    // From the right: before everything that starts behind it.
    let mut high = vec![0.0f64; n];
    let (mut done, mut least) = (n, all);
    for &a in by_end.iter().rev() {
        while done > 0 && start[by_start[done - 1]] >= end[a] && start[by_start[done - 1]] > start[a] {
            least = least.min(high[by_start[done - 1]]);
            done -= 1;
        }
        high[a] = if spans[a].edge && begin[&start[a]] > 1 { low[a] } else { least - spans[a].more };
    }
    ((0..n).map(|k| (low[k] + high[k]) / 2.0).collect(), all)
}

/// Something that is placed: an item, or a loose end of an arrow (0 its start, 1 its end).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Thing<'a>(&'a str, Option<usize>);

struct Unfolding<'a> {
    board: &'a Board,
    shape: Shape,
    /// How often a row goes on in another line, on the level itself and deeper.
    breaks: (i32, i32),
    levels: HashMap<Option<&'a str>, Vec<&'a Item>>,
    level: usize,
    chosen: &'a HashMap<String, bool>,
    /// New places, in the coordinates of each thing's own level.
    places: HashMap<Thing<'a>, Rect>,
    /// All of what is in a box that is open, with the names of sections.
    bounds: HashMap<Option<&'a str>, Rect>,
    open: HashSet<&'a str>,
}

impl<'a> Unfolding<'a> {
    fn opens(&self, id: &str, depth: usize) -> bool {
        self.levels.contains_key(&Some(id)) && self.chosen.get(id).copied().unwrap_or(depth + 1 < self.level)
    }

    /// Works out the inside of a box, or the page, and returns its bounds.
    fn level(&mut self, box_: Option<&'a str>, depth: usize) -> Option<Rect> {
        let items = self.levels.get(&box_)?.clone();
        let sections: Vec<&Item> = items.iter().copied().filter(|i| i.kind == Kind::Section).collect();
        // The smallest section around, as `Board::parent` says it.
        let home = |r: &Rect, me: Option<&Item>| {
            let around = sections.iter().filter(|s| me.is_none_or(|i| i.id != s.id)).filter(|s| match me {
                Some(i) if i.kind == Kind::Section => s.w * s.h > i.w * i.h && s.rect().grow(1.0).contains(r),
                _ => s.rect().has(r.cx(), r.cy()),
            });
            around.min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)).then_with(|| a.id.cmp(&b.id))).map(|s| s.id.as_str())
        };
        let mut groups: HashMap<Option<&str>, Vec<(Thing<'a>, Rect)>> = HashMap::new();
        for i in items {
            if i.is_solid() {
                groups.entry(home(&i.rect(), Some(i))).or_default().push((Thing(&i.id, None), i.rect()));
            }
            for (n, p) in [i.start, i.end].iter().enumerate().filter(|_| !i.is_solid()) {
                if let Some(p) = p {
                    let r = Rect::new(p[0], p[1], 0.0, 0.0);
                    groups.entry(home(&r, None)).or_default().push((Thing(&i.id, Some(n)), r));
                }
            }
        }
        let mut shifts = HashMap::new();
        self.group(None, &groups, depth, &mut shifts);
        // A section carries what is in it.
        let mut bounds: Option<Rect> = None;
        let mut next: Vec<(Option<&str>, f64, f64)> = vec![(None, 0.0, 0.0)];
        while let Some((section, dx, dy)) = next.pop() {
            for (t, r) in groups.get(&section).into_iter().flatten() {
                let (sx, sy, w, h): (f64, f64, f64, f64) = shifts[t];
                let r = Rect::new(r.x + dx + sx, r.y + dy + sy, w, h);
                self.places.insert(*t, r);
                // The name of a section stands above it, and needs room as well: the name of the box around it is right there.
                let over = if t.1.is_none() { over(&self.board.items[t.0]) } else { 0.0 };
                let r = Rect::new(r.x, r.y - over, r.w, r.h + over);
                bounds = Some(bounds.map_or(r, |b| b.union(&r)));
                if t.1.is_none() && groups.contains_key(&Some(t.0)) && section != Some(t.0) {
                    next.push((Some(t.0), dx + sx, dy + sy));
                }
            }
        }
        if let Some(b) = bounds {
            self.bounds.insert(box_, b);
        }
        bounds
    }

    /// The things in one section, or on the level outside of all sections. Returns how much more room they need.
    fn group(
        &mut self, section: Option<&str>, groups: &HashMap<Option<&str>, Vec<(Thing<'a>, Rect)>>, depth: usize,
        shifts: &mut HashMap<Thing<'a>, (f64, f64, f64, f64)>,
    ) -> (f64, f64) {
        let Some(things) = groups.get(&section) else { return (0.0, 0.0) };
        let mut more = vec![(0.0, 0.0); things.len()];
        for (k, (t, r)) in things.iter().enumerate().filter(|(_, (t, _))| t.1.is_none()) {
            if groups.contains_key(&Some(t.0)) && section != Some(t.0) {
                more[k] = self.group(Some(t.0), groups, depth, shifts);
            } else if self.opens(t.0, depth) {
                self.open.insert(t.0);
                let inner = self.level(Some(t.0), depth + 1).unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
                more[k] = ((inner.w + 2.0 * SIDE - r.w).max(0.0), (inner.h + BAND + SIDE - r.h).max(0.0));
            }
        }
        if let Some((at, w, h)) = self.lines(things, &more, depth) {
            shifts.extend(things.iter().map(|t| t.0).zip(at));
            return (w, h);
        }
        // The parts of a page keep the edge they share.
        let edge = |t: &Thing| t.1.is_none() && matches!(self.board.items[t.0].kind, Kind::Section | Kind::Table | Kind::Text);
        let axis = |start: &dyn Fn(&Rect) -> f64, size: &dyn Fn(&Rect) -> f64, m: &dyn Fn(&(f64, f64)) -> f64| {
            spread(&things.iter().zip(&more).map(|((t, r), g)| Span { start: start(r), size: size(r), more: m(g), edge: edge(t) }).collect::<Vec<_>>())
        };
        let (x, w) = axis(&|r| r.x, &|r| r.w, &|g| g.0);
        let (y, h) = axis(&|r| r.y, &|r| r.h, &|g| g.1);
        for (k, (t, r)) in things.iter().enumerate() {
            shifts.insert(*t, (x[k], y[k], r.w + more[k].0, r.h + more[k].1));
        }
        (w, h)
    }

    /// Boxes in one row that would get too wide go on in lines below, each from the left, as few as will do and about equally
    /// long. Returns how far each thing moves and how large it is, and how much more room all of them need.
    fn lines(&mut self, things: &[(Thing<'a>, Rect)], more: &[(f64, f64)], depth: usize) -> Option<(Vec<(f64, f64, f64, f64)>, f64, f64)> {
        let most = if depth == 0 { self.shape.0 } else { self.shape.1 };
        let plain = |t: &Thing| t.1.is_none() && matches!(self.board.items[t.0].kind, Kind::Box | Kind::Note | Kind::Image);
        if most.is_infinite() || things.len() < 2 || depth == 0 && more.iter().all(|m| m.0 <= 0.0) || !things.iter().all(|t| plain(&t.0)) {
            return None;
        }
        let mut row: Vec<usize> = (0..things.len()).collect();
        row.sort_by(|a, b| things[*a].1.x.total_cmp(&things[*b].1.x).then_with(|| things[*a].0.0.cmp(things[*b].0.0)));
        let r = |k: usize| &things[row[k]].1;
        let n = row.len();
        if (1..n).any(|k| r(k).x < r(k - 1).right() || (r(k).cy() - r(k - 1).cy()).abs() * 2.0 > r(k).h.min(r(k - 1).h)) {
            return None;
        }
        let wide: Vec<f64> = (0..n).map(|k| r(k).w + more[row[k]].0).collect();
        let gap: Vec<f64> = (0..n).map(|k| if k == 0 { 0.0 } else { r(k).x - r(k - 1).right() }).collect();
        let was = r(n - 1).right() - r(0).x;
        let widest = wide.iter().copied().fold(0.0, f64::max);
        let most = most.max(widest).max(if depth == 0 { was } else { 0.0 });
        // Where each line begins, when none may be wider than this.
        let begins = |most: f64| {
            let (mut out, mut x) = (vec![0], wide[0]);
            for k in 1..n {
                x += gap[k] + wide[k];
                if x > most + 0.01 {
                    out.push(k);
                    x = wide[k];
                }
            }
            out
        };
        let mut first = begins(most);
        if first.len() < 2 {
            return None;
        }
        if n <= 40 {
            let mut widths: Vec<f64> = vec![];
            for a in 0..n {
                let mut x = wide[a];
                widths.push(x);
                for b in a + 1..n {
                    x += gap[b] + wide[b];
                    widths.push(x);
                }
            }
            widths.retain(|w| *w >= widest && *w < most);
            widths.sort_by(f64::total_cmp);
            if let Some(even) = widths.into_iter().map(begins).find(|f| f.len() == first.len()) {
                first = even;
            }
        }
        let top = (0..n).map(|k| r(k).y).fold(f64::INFINITY, f64::min);
        let high = (0..n).map(|k| r(k).bottom()).fold(f64::NEG_INFINITY, f64::max) - top;
        let mut at = vec![(0.0, 0.0, 0.0, 0.0); n];
        let (mut y, mut all) = (top, 0.0f64);
        for (l, a) in first.iter().enumerate() {
            let line = *a..first.get(l + 1).copied().unwrap_or(n);
            let tall = line.clone().map(|k| r(k).h + more[row[k]].1).fold(0.0, f64::max);
            let mut x = r(0).x;
            for k in line.clone() {
                x += if k == *a { 0.0 } else { gap[k] };
                let h = r(k).h + more[row[k]].1;
                at[row[k]] = (x - r(k).x, y + (tall - h) / 2.0 - r(k).y, wide[k], h);
                x += wide[k];
            }
            all = all.max(x - r(0).x);
            y += tall + LINES;
        }
        let breaks = if depth == 0 { &mut self.breaks.0 } else { &mut self.breaks.1 };
        *breaks += first.len() as i32 - 1;
        Some((at, (all - was).max(0.0), (y - LINES - top - high).max(0.0)))
    }

    /// The widths of rows at which all of it can be shown the largest. As long as everything can be read, nothing breaks.
    fn best(&mut self, start: Option<&'a str>) {
        let size = |all: &mut Unfolding<'a>, shape: Shape| {
            (all.shape, all.breaks) = (shape, (0, 0));
            all.level(start, 0).map_or(1.0, |r| fits(r.w, r.h))
        };
        let mut most = size(self, ONE_LINE);
        if most >= CLEAR || self.open.is_empty() || self.places.len() > MANY {
            return;
        }
        let mut best = ONE_LINE;
        for outer in [f64::INFINITY, 2400.0, 2000.0, 1600.0, 1200.0] {
            for inner in [f64::INFINITY, 1100.0, 800.0, 500.0] {
                let mut worth = size(self, (outer, inner)).min(CLEAR);
                (0..self.breaks.0).for_each(|_| worth *= 0.95);
                (0..self.breaks.1).for_each(|_| worth *= 0.98);
                if worth > most * 1.02 {
                    (most, best) = (worth, (outer, inner));
                }
            }
        }
        size(self, best);
    }
}

/// `inside` is the box to start in, `None` for the page. Level 1 opens nothing, 2 every box once, and so on. `chosen` says
/// of single boxes whether they are open, whatever the level.
pub fn unfold(board: &Board, tree: &Tree, inside: Option<&str>, level: usize, chosen: &HashMap<String, bool>) -> View {
    let mut levels: HashMap<Option<&str>, Vec<&Item>> = HashMap::new();
    // The pieces of a drawing are no level: they lie in it as they are, and are put there at the end.
    let mut pieces: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for i in board.items.values().filter(|i| i.is_solid() || i.from.is_none() || i.to.is_none()) {
        if let Some(d) = board.drawing_of(i) {
            pieces.entry(&d.id).or_default().push(i);
            continue;
        }
        levels.entry(i.inside.as_deref()).or_default().push(i);
    }
    let start = inside.and_then(|b| board.items.get_key_value(b)).map(|(k, _)| k.as_str());
    let mut all = Unfolding { board, shape: ONE_LINE, breaks: (0, 0), levels, level, chosen, places: HashMap::new(), bounds: HashMap::new(), open: HashSet::new() };
    all.best(start);

    // From the outside in, each level gets its place in the box around it.
    let mut view = View { board: Board { form: board.form.clone(), snug: board.snug, palette: board.palette.clone(), ..Default::default() }, ..Default::default() };
    let mut next = vec![(start, 0.0, 0.0)];
    while let Some((box_, dx, dy)) = next.pop() {
        for i in all.levels.get(&box_).into_iter().flatten() {
            let mut out = Item { inside: None, ..(*i).clone() };
            if i.is_solid() {
                let r = all.places[&Thing(&i.id, None)];
                (out.x, out.y, out.w, out.h) = (r.x + dx, r.y + dy, r.w, r.h);
            }
            for (n, p) in [&mut out.start, &mut out.end].into_iter().enumerate() {
                if let (Some(p), Some(r)) = (p, all.places.get(&Thing(&i.id, Some(n)))) {
                    *p = [r.x + dx, r.y + dy];
                }
            }
            if all.open.contains(i.id.as_str()) {
                out.kind = Kind::Section;
                let inner = all.bounds[&Some(i.id.as_str())];
                next.push((Some(&i.id), out.x + (out.w - inner.w) / 2.0 - inner.x, out.y + BAND - inner.y));
                view.open.insert(i.id.clone());
                view.board.walls.insert(i.id.clone());
            }
            view.board.items.insert(i.id.clone(), out);
        }
    }
    draw_pieces(&mut view.board, &pieces);
    arrows(board, tree, &mut view);
    in_layers(board, &mut view.board);
    // What the colours mean is said once for the whole page, and holds inside a box as well.
    if let Some(l) = board.get(crate::chalk::LEGEND) {
        view.board.items.insert(l.id.clone(), l.clone());
    }
    view.board.inner = board.counts(tree).into_iter().filter(|(id, _)| view.board.items.contains_key(id) && !view.open.contains(id)).collect();
    view.board.sums = crate::facts::sums(board).into_iter().filter(|(id, _)| view.board.items.contains_key(id)).collect();
    let name = |id: &str| board.get(id).map_or(String::new(), crate::office::name_of);
    view.board.shares = view.board.items.values().filter(|i| i.same.is_some() && board.source(&i.id) != i.id).map(|i| (i.id.clone(), (board.source(&i.id).to_string(), name(board.source(&i.id))))).collect();
    view
}

/// Puts the pieces of every drawing one sees at its place.
fn draw_pieces(view: &mut Board, pieces: &BTreeMap<&str, Vec<&Item>>) {
    for (drawing, all) in pieces {
        let Some((ox, oy)) = view.get(drawing).map(crate::free::origin) else { continue };
        for i in all {
            let mut out = Item { inside: None, x: i.x + ox, y: i.y + oy, ..(*i).clone() };
            for p in [&mut out.start, &mut out.end].into_iter().flatten() {
                *p = [p[0] + ox, p[1] + oy];
            }
            view.pieces.insert(i.id.clone(), drawing.to_string());
            view.items.insert(i.id.clone(), out);
        }
    }
}
/// The pieces of a drawing lie on each other in their order, and all of them where the drawing lies among the other things.
fn in_layers(board: &Board, view: &mut Board) {
    if view.pieces.is_empty() {
        return;
    }
    let mut order: Vec<(i64, String, u8, i64, String)> = view.items.values().map(|i| match view.pieces.get(&i.id).and_then(|d| board.get(d)) {
        Some(d) => (d.z, d.id.clone(), 1, i.z, i.id.clone()),
        None => (i.z, i.id.clone(), 0, 0, String::new()),
    }).collect();
    order.sort();
    for (k, (_, home, piece, _, id)) in order.into_iter().enumerate() {
        view.items.get_mut(if piece == 1 { &id } else { &home }).unwrap().z = k as i64;
    }
}

/// Arrows end at the nearest thing one can see. Several that fall together become one, which knows how many it is. One that
/// somebody drew between the two boxes speaks for them and is not counted: it says the same in general. For the same reason
/// it goes, if it has no words, when its box is open and one can see a finer one.
fn arrows(board: &Board, tree: &Tree, view: &mut View) {
    let shown: HashSet<String> = view.board.solids().map(|i| i.id.clone()).collect();
    let seen = |id: &str| [id].into_iter().chain(tree.around(id)).find(|i| shown.contains(*i)).map(str::to_string);
    let mut joined: Vec<(String, String, bool, Item, usize)> = vec![];
    let mut at: HashMap<(String, String), usize> = HashMap::new();
    let mut own = vec![];
    for a in board.in_order().into_iter().filter(|a| a.kind == Kind::Arrow) {
        let ends = match (&a.from, &a.to) {
            (None, None) => continue,
            (f, t) => (f.as_deref().map(seen), t.as_deref().map(seen)),
        };
        let (from, to) = match ends {
            (Some(Some(f)), Some(Some(t))) => (f, t),
            // One end is loose: that has a place of its own.
            (Some(Some(f)), None) if view.board.get(&a.id).is_some() => {
                own.push(Item { from: Some(f), ..view.board.items[&a.id].clone() });
                continue;
            }
            (None, Some(Some(t))) if view.board.get(&a.id).is_some() => {
                own.push(Item { to: Some(t), ..view.board.items[&a.id].clone() });
                continue;
            }
            _ => {
                view.board.items.remove(&a.id);
                continue;
            }
        };
        // Not between a box and what is in it.
        if from == to || tree.is_within(&from, &to) || tree.is_within(&to, &from) {
            continue;
        }
        let real = a.from.as_ref() == Some(&from) && a.to.as_ref() == Some(&to);
        let new = Item { from: Some(from.clone()), to: Some(to.clone()), ..a.clone() };
        if real {
            // Two that somebody drew between the same two things stay two. The first one speaks for the hidden ones.
            match at.get(&(from.clone(), to.clone())) {
                Some(&k) if !joined[k].2 => (joined[k].2, joined[k].3) = (true, new),
                Some(_) => joined.push((from, to, true, new, 0)),
                None => {
                    at.insert((from.clone(), to.clone()), joined.len());
                    joined.push((from, to, true, new, 0));
                }
            }
            continue;
        }
        match at.get(&(from.clone(), to.clone())) {
            Some(&k) => {
                let (.., real, first, count) = &mut joined[k];
                *count += 1;
                if !*real {
                    // It can only say what all of them say.
                    if first.text != new.text {
                        first.text = String::new();
                    }
                    if first.color != new.color {
                        first.color = "ink".into();
                    }
                    if first.style != new.style {
                        first.style = crate::model::Style::Fill;
                    }
                    if first.heads != new.heads {
                        first.heads = crate::model::Heads::End;
                    }
                    (first.meaning, first.done) = (first.meaning.filter(|m| new.meaning == Some(*m)), first.done.filter(|d| new.done == Some(*d)));
                }
            }
            None => {
                at.insert((from.clone(), to.clone()), joined.len());
                joined.push((from, to, false, new, 1));
            }
        }
    }
    let general = |j: &(String, String, bool, Item, usize)| j.2 && j.3.text.is_empty() && (view.open.contains(&j.0) || view.open.contains(&j.1));
    let mut told: HashMap<(&str, &str), bool> = joined.iter().filter(|j| general(j)).map(|j| ((j.0.as_str(), j.1.as_str()), false)).collect();
    if !told.is_empty() {
        let starts: HashSet<&str> = told.keys().map(|p| p.0).collect();
        for (from, to, ..) in &joined {
            for f in [from.as_str()].into_iter().chain(tree.around(from)).filter(|f| starts.contains(f)) {
                for t in [to.as_str()].into_iter().chain(tree.around(to)).filter(|t| (f, *t) != (from, to)) {
                    told.entry((f, t)).and_modify(|v| *v = true);
                }
            }
        }
    }
    let gone: HashSet<String> = joined.iter().filter(|j| general(j) && told[&(j.0.as_str(), j.1.as_str())]).map(|j| j.3.id.clone()).collect();
    joined.retain(|j| !gone.contains(&j.3.id));
    for i in own.into_iter().chain(joined.into_iter().map(|(.., mut a, n)| {
        if n > 1 {
            a.text = if a.text.is_empty() { n.to_string() } else { format!("{} ({n})", a.text) };
            view.count.insert(a.id.clone(), n);
        }
        a
    })) {
        view.board.items.insert(i.id.clone(), i);
    }
}
