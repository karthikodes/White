//! The compact way to lay out a board (COMPACT.md). Things stand in rows that fill the same width, so their edges are on common lines
//! and there are no holes. What follows something stands right below it or right beside it, with a short arrow between them.
//!
//! The place of everything follows from what is on the board and in which order it was written, and from nothing else. So the same board
//! always comes out the same, and it can be laid out anew after each change. What a person has moved stays where it is.

use crate::desk::Dir;
use crate::kin::{self, is_line};
use crate::look::{self, Role, look, text_width};
use crate::model::{Align, Board, Item, Kind, Rect, Shape, Size, Style};
use crate::snug::{self, PAD};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// Between two things with an arrow, below each other and beside each other.
const DOWN: f64 = 30.0;
const ACROSS: f64 = 38.0;
/// Between sections or boxes in one row that ways lead to: room for an arrow to pass.
const LANES: f64 = 26.0;
/// Between things that have nothing to do with each other.
const TILE: f64 = 12.0;
/// Before a new part of the board.
const PART: f64 = 26.0;
/// Below a row with a box that has something inside.
const FOOT: f64 = 14.0;
/// Around a table or a chart that stands by itself.
pub const CARD: (f64, f64) = (16.0, 13.0);
/// The window a board should fill, and how large it is shown there at most.
const WINDOW: (f64, f64) = (1180.0, 880.0);
/// Wider than this no line is easy to read.
const WIDE: f64 = 460.0;
/// How wide a board is that is read on a phone, held upright. Its words are then about as large as those of a message.
const PHONE: f64 = 400.0;

thread_local!(static FOR_PHONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
/// Whatever is laid out in `act` becomes one narrow column, as high as it needs.
pub fn for_phone<T>(act: impl FnOnce() -> T) -> T {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            FOR_PHONE.set(self.0);
        }
    }
    let _back = Back(FOR_PHONE.replace(true));
    act()
}

pub fn is_card(board: &Board, i: &Item) -> bool {
    i.snug && i.kind == Kind::Table && board.parent(&i.id).is_none()
}
fn is_frame(i: &Item) -> bool {
    i.kind == Kind::Box && i.shape == Shape::Frame
}
/// A heading with nothing below it.
pub fn hidden(i: &Item) -> bool {
    i.snug && i.kind == Kind::Text && i.no == "0"
}
fn is_heading(i: &Item) -> bool {
    i.kind == Kind::Text && matches!(i.size, Size::L | Size::Xl)
}

/// Several things in one row, or one that holds others.
#[derive(Clone, Debug)]
enum Block {
    One(usize),
    /// Things that arrows join, in ranks from top to bottom.
    Flow(Vec<Vec<usize>>),
    /// Several notes after each other: the lines of one card.
    Notes(Vec<usize>),
    /// Parts of the same kind, side by side (`kin.rs`).
    Kin(Rc<Kin>),
    /// Notes of the same kind, each with what is joined to it: all beside each other and equally wide, or all below each other.
    Same(Vec<Block>),
    /// A heading on the board and what stands below it.
    Part(usize, Vec<Block>),
}
/// Parts of the same kind, and what of each stands on which line. No lines if one of them is too special for that.
#[derive(Debug)]
struct Kin {
    parts: Vec<usize>,
    lines: Vec<Vec<Option<Vec<usize>>>>,
    /// Below which lines an arrow goes on to the next.
    ways: Vec<bool>,
    /// Between two of them: more where an arrow leads from one to the next.
    gap: f64,
    /// Each leads to the next, as months do: rows of three or four, and from the end of a row to the start of the next.
    chain: bool,
    /// Joined by arrows, which need their room.
    joined: bool,
}
/// One row of a group: so many blocks, side by side with these widths, or one high thing with rows of others beside it.
struct Row {
    many: usize,
    h: f64,
    how: How,
    /// Parts in even columns: all of them are as high as the row.
    even: bool,
}
enum How {
    Side(Vec<f64>),
    /// How wide the left half is, which blocks are in it and in the right one, and the rows of both.
    Split(f64, [Vec<Block>; 2], Vec<Row>, Vec<Row>),
}
/// A line of a flow: whether its arrows run across, and what stands below its shortest thing.
struct Line {
    ids: Vec<usize>,
    across: bool,
    below: Option<(usize, usize)>,
    /// Boxes that stand alone in their lines are all as wide as the widest of them.
    wide: f64,
}

/// Heights and widths of things that have been measured before. One more line on a large board leaves all others as they are, and measuring
/// words is nearly all the work there is.
#[derive(Default)]
struct Known(HashMap<(u64, i32), f64>, HashMap<u64, (f64, f64, f64)>);
impl Known {
    fn put<K: std::hash::Hash + Eq, V>(&mut self, which: impl Fn(&mut Known) -> &mut HashMap<K, V>, k: K, v: V) {
        let m = which(self);
        // A few megabytes at most.
        if m.len() > 200_000 { m.clear() }
        m.insert(k, v);
    }
}
static KNOWN: std::sync::LazyLock<std::sync::Mutex<Known>> = std::sync::LazyLock::new(Default::default);

struct Lay<'a> {
    items: Vec<&'a Item>,
    kids: HashMap<usize, Vec<usize>>,
    /// Which things arrows join, and how wide the words between them are.
    edges: Vec<(usize, usize, f64)>,
    parent: Vec<Option<usize>>,
    /// Sections in which a person has moved something: they keep what is in them as it is.
    firm: HashSet<usize>,
    high: RefCell<HashMap<(usize, i64), f64>>,
    range: RefCell<HashMap<usize, (f64, f64, f64)>>,
    looks: RefCell<HashMap<usize, u64>>,
    out: RefCell<HashMap<usize, Rect>>,
    /// How much of the last group on the board stays empty, as a height over the whole width.
    waste: RefCell<f64>,
    /// How high blocks are, by what they begin with.
    blocks_high: RefCell<HashMap<(u8, usize, usize, i64), f64>>,
    /// Which way the steps run in each group, and the groups in which they have to run down because others beside them do.
    even: std::cell::Cell<bool>,
    ran: RefCell<HashMap<(Option<usize>, usize), bool>>,
    down: HashSet<(bool, Option<usize>)>,
    /// Boxes with something inside.
    holds: HashSet<usize>,
    /// Arrows whose words found no free place, with what they need, and groups in which that was not enough.
    tight: Vec<(usize, usize, f64)>,
    air: HashMap<Option<usize>, f64>,
}

impl Lay<'_> {
    fn up_to(&self, mut i: usize, group: Option<usize>) -> Option<usize> {
        loop {
            if self.parent[i] == group {
                return Some(i);
            }
            i = self.parent[i]?;
        }
    }
    /// The arrows between things of one group, each pair once.
    fn joins(&self, ids: &[usize], group: Option<usize>) -> Vec<(usize, usize, f64)> {
        let here: HashSet<usize> = ids.iter().copied().collect();
        let mut out: Vec<(usize, usize, f64)> = vec![];
        for (a, b, w) in &self.edges {
            let (Some(a), Some(b)) = (self.up_to(*a, group), self.up_to(*b, group)) else { continue };
            if a == b || !here.contains(&a) || !here.contains(&b) {
                continue;
            }
            match out.iter_mut().find(|e| (e.0, e.1) == (a, b)) {
                Some(e) => e.2 = e.2.max(*w),
                None => out.push((a, b, *w)),
            }
        }
        out
    }

    // How wide something may be: at least, best, at most

    fn range(&self, i: usize) -> (f64, f64, f64) {
        if let Some(r) = self.range.borrow().get(&i) {
            return *r;
        }
        let known = self.looks(i);
        let r = known.and_then(|k| KNOWN.lock().unwrap().1.get(&k).copied()).unwrap_or_else(|| self.range_of(i));
        if let Some(k) = known { KNOWN.lock().unwrap().put(|m| &mut m.1, k, r) }
        self.range.borrow_mut().insert(i, r);
        r
    }
    fn range_of(&self, k: usize) -> (f64, f64, f64) {
        let i = self.items[k];
        let word = |i: &Item| {
            let (left, right, _, _) = look::sides(i);
            let size = look::size_as(i, look::role(i));
            i.text.split(|c: char| c.is_whitespace()).map(|w| text_width(w, size, Role::Name)).fold(0.0, f64::max).min(180.0) + left + right + 2.0
        };
        match i.kind {
            _ if i.exact || matches!(i.kind, Kind::Pen | Kind::Drawing | Kind::Image) || self.firm.contains(&k) => (i.w, i.w, i.w),
            Kind::Box if is_frame(i) => { let w = 98f64.max((crate::rich::natural(i) + 6.0).min(190.0)).ceil(); (w, w, w) }
            Kind::Box if snug::is_row(i) => {
                let (left, right, _, _) = look::sides(i);
                let own = crate::rich::natural(i);
                let best = (left + right + own.min(if own > 330.0 { 260.0 } else { 330.0 }) + 3.0).max(104.0);
                // A short name is not broken.
                let least = if own < 140.0 && !i.text.contains('\n') { best } else { word(i).max(best * 0.62).max(96.0).min(best) };
                (least, best.ceil(), f64::INFINITY)
            }
            Kind::Note if is_line(i) => (190.0, (crate::rich::natural(i) + 60.0).clamp(190.0, 400.0).ceil(), f64::INFINITY),
            Kind::Note => (word(i).max(130.0).max((crate::rich::natural(i) * 0.7).min(230.0)).max(if snug::aside(i).is_some() { let (l, r, _, _) = look::sides(i); l + r + crate::rich::natural(i).min(130.0) } else { 0.0 }), (crate::rich::natural(i) + 34.0).clamp(150.0, 260.0).ceil(), f64::INFINITY),
            Kind::Box => { let mut one = i.clone(); look::fit(&mut one, false); (one.w, one.w, (one.w * 1.25).ceil()) }
            Kind::Text if is_heading(i) => ((crate::rich::natural(i) + snug::figures_wide(i) + 4.0).min(if i.size == Size::Xl { 520.0 } else { 260.0 }), (crate::rich::natural(i) + snug::figures_wide(i) + 4.0).min(700.0), f64::INFINITY),
            Kind::Text => (110.0, (crate::rich::natural(i) + 4.0).min(300.0), f64::INFINITY),
            Kind::Table if crate::chart::is(i) => {
                let (w, _) = crate::plot::usual(i);
                let card = self.card(k).0;
                let least = if i.style == Style::Compare { crate::plot::whole(i) } else { w * 0.6 }.max(crate::plot::least(i).0);
                (least + card, least.max(w * 0.9) + card, if i.style == Style::Compare { 600.0 } else { f64::INFINITY })
            }
            Kind::Table => { let w: f64 = crate::table::usual(i).iter().sum::<f64>().max(120.0); let card = self.card(k).0; (w + card, w * 1.15 + card, (w * 1.6).max(w + 140.0) + card) }
            Kind::Section => {
                let kids = self.kids.get(&k).cloned().unwrap_or_default();
                let (name, quiet) = snug::heading(i);
                let head = text_width(name, snug::heading_size(i), Role::Name).max(text_width(&quiet, 13.5, Role::Words)) + 2.0 * PAD + 10.0 + snug::heading_tag(i);
                let (mut min, mut best) = (head.min(if i.tag.is_empty() { 200.0 } else { 300.0 }), head.min(330.0).max(150.0));
                for b in self.blocks(&kids, Some(k)) {
                    let r = self.block_range(&b, Some(k));
                    (min, best) = (min.max(r.0 + 2.0 * PAD), best.max(r.1 + 2.0 * PAD));
                }
                // Many small things without an order stand beside each other.
                if self.joins(&kids, Some(k)).is_empty() && !kids.iter().all(|c| is_line(self.items[*c])) && i.lay != "list" && i.lay != "column" && kids.len() > 3 {
                    best = best.max(kids.iter().map(|c| self.range(*c).1).fold(0.0, f64::max) * 2.0 + TILE + 2.0 * PAD);
                }
                if i.lay == "row" {
                    best = best.max(kids.iter().map(|c| self.range(*c).1 + ACROSS).sum::<f64>());
                    min = min.max((kids.iter().map(|c| self.range(*c).0 + TILE).sum::<f64>() + 2.0 * PAD).min(1100.0));
                }
                (min.max(best * 0.72), best, f64::INFINITY)
            }
            _ => (i.w, i.w, i.w),
        }
    }
    /// The room a table that stands by itself needs around it.
    fn card(&self, k: usize) -> (f64, f64) {
        if self.items[k].kind == Kind::Table && self.parent[k].is_none() { (2.0 * CARD.0, 2.0 * CARD.1) } else { (0.0, 0.0) }
    }

    /// What all measures of a thing follow from, as one number. A section has none: it follows from what is in it.
    fn looks(&self, k: usize) -> Option<u64> {
        let i = self.items[k];
        if i.exact || self.firm.contains(&k) || matches!(i.kind, Kind::Section | Kind::Pen | Kind::Drawing | Kind::Image) {
            return None;
        }
        Some(*self.looks.borrow_mut().entry(k).or_insert_with(|| {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let bare = Item { id: String::new(), inside: None, x: 0.0, y: 0.0, w: 0.0, h: 0.0, z: 0, by: String::new(), edited_by: String::new(), color: String::new(), hue: String::new(), ..i.clone() };
            let mut h = DefaultHasher::new();
            (format!("{bare:?}"), self.parent[k].is_none()).hash(&mut h);
            h.finish()
        }))
    }
    fn high(&self, k: usize, w: f64) -> f64 {
        // It gets a whole width in the end, and never a smaller one than this.
        let w = w.floor();
        let key = (k, (w * 2.0).round() as i64);
        if let Some(h) = self.high.borrow().get(&key) {
            return *h;
        }
        let known = self.looks(k).map(|l| (l, w as i32));
        if let Some(h) = known.and_then(|k| KNOWN.lock().unwrap().0.get(&k).copied()) {
            self.high.borrow_mut().insert(key, h);
            return h;
        }
        let i = self.items[k];
        let one = |w: f64| Item { w, h: 8.0, ..i.clone() };
        let h = match i.kind {
            _ if i.exact || matches!(i.kind, Kind::Pen | Kind::Drawing | Kind::Image) || self.firm.contains(&k) => i.h,
            Kind::Table if crate::chart::is(i) => { let card = self.card(k); let mut o = one(w - card.0); o.h = crate::plot::usual(i).1; o.h.max(crate::plot::least(&o).1) + card.1 }
            Kind::Table => { let card = self.card(k); look::height_for(&one(w - card.0)) + card.1 }
            Kind::Section => {
                let kids = self.kids.get(&k).cloned().unwrap_or_default();
                let inner = if kids.is_empty() { 30.0 } else { self.group(&kids, Some(k), w - 2.0 * PAD, None) };
                snug::band(&one(w)) + inner + PAD
            }
            _ if crate::draw::layers::is(i) => crate::draw::layers::USUAL + crate::draw::layers::below(&one(w)),
            _ if snug::is_row(i) && i.style != Style::Bare => look::height_for(&one(w)).max(42.0),
            _ => look::height_for(&one(w)),
        }
        .ceil();
        self.high.borrow_mut().insert(key, h);
        if let Some(k) = known { KNOWN.lock().unwrap().put(|m| &mut m.0, k, h) }
        h
    }
    /// May become higher than it needs, so that a row has one lower edge.
    fn stretches(&self, k: usize) -> bool {
        let i = self.items[k];
        !i.exact && !self.firm.contains(&k) && (i.kind == Kind::Section || snug::is_row(i) || i.kind == Kind::Table && crate::chart::is(i))
    }
    /// Nothing is pulled up only to fill a hole: a little, so that a row ends on one line, and no more.
    fn up_to_high(&self, k: usize, own: f64, h: f64) -> f64 {
        let i = self.items[k];
        let most = if i.kind == Kind::Section { (own * 0.12).max(40.0) } else if i.kind == Kind::Table { own * 0.25 } else { (own * 0.4).max(28.0) };
        if h - own <= most { h } else { own }
    }
    fn put(&self, k: usize, x: f64, y: f64, w: f64, h: f64) {
        let i = self.items[k];
        let own = self.high(k, w);
        let h = if self.even.replace(false) { h } else { self.up_to_high(k, own, h) };
        let mut r = if self.stretches(k) { Rect::new(x, y, w, h.max(own)) } else { Rect::new(x, y + if matches!(i.kind, Kind::Text | Kind::Table) || is_frame(i) || h - own > 24.0 { 0.0 } else { ((h - own) / 2.0).max(0.0) }, w, own) };
        if i.kind == Kind::Section && !self.firm.contains(&k) {
            let kids = self.kids.get(&k).cloned().unwrap_or_default();
            if !kids.is_empty() {
                let top = snug::band(&Item { w, ..i.clone() });
                self.group(&kids, Some(k), w - 2.0 * PAD, Some((x + PAD, y + top, r.h - top - PAD)));
            }
        }
        let card = self.card(k);
        r = Rect::new(r.x + card.0 / 2.0, r.y + card.1 / 2.0, r.w - card.0, r.h - card.1);
        self.out.borrow_mut().insert(k, r);
    }

    // What belongs together

    fn blocks(&self, ids: &[usize], group: Option<usize>) -> Vec<Block> {
        let joins = self.joins(ids, group);
        let lay = group.map_or("", |g| self.items[g].lay.as_str());
        if joins.is_empty() || lay == "list" {
            let all = self.with_notes(ids.iter().map(|i| Block::One(*i)).collect());
            return if lay.is_empty() || lay == "row" { self.with_kin(all) } else { all };
        }
        // Frames beside each other are one strip of pictures, also when only the last one leads on.
        let strips = self.strips(ids);
        let mut root: HashMap<usize, usize> = ids.iter().map(|i| (*i, *i)).collect();
        fn find(root: &HashMap<usize, usize>, mut i: usize) -> usize {
            while root[&i] != i { i = root[&i]; }
            i
        }
        let ties = joins.iter().map(|e| (e.0, e.1)).chain(strips.iter().flat_map(|s| s.windows(2).map(|w| (w[0], w[1]))));
        for (a, b) in ties {
            let (a, b) = (find(&root, a), find(&root, b));
            if a != b {
                let (first, other) = if ids.iter().position(|i| *i == a) < ids.iter().position(|i| *i == b) { (a, b) } else { (b, a) };
                root.insert(other, first);
            }
        }
        let mut out: Vec<(usize, Vec<usize>)> = vec![];
        for i in ids {
            let r = find(&root, *i);
            match out.iter_mut().find(|o| o.0 == r) {
                Some(o) => o.1.push(*i),
                None => out.push((r, vec![*i])),
            }
        }
        self.alike(self.with_kin(self.with_notes(out.into_iter().map(|(_, all)| if all.len() == 1 { Block::One(all[0]) } else if let Some(k) = self.joined_kin(&all, &joins).or_else(|| self.chain(&all, &joins, lay)) { Block::Kin(k) } else { Block::Flow(self.ranks(&all, &joins)) }).collect())))
    }
    /// Three ideas are three of the same, also if an arrow leads to one of them.
    fn alike(&self, all: Vec<Block>) -> Vec<Block> {
        let kind = |b: &Block| match b { Block::One(i) => Some(*i), Block::Flow(r) if r[0].len() == 1 => Some(r[0][0]), _ => None }.filter(|i| self.items[*i].kind == Kind::Note && !self.firm.contains(i)).and_then(|i| self.items[i].meaning);
        all.chunk_by(|a, b| kind(a).is_some() && kind(a) == kind(b)).flat_map(|run| if run.len() > 1 && run.iter().any(|b| matches!(b, Block::Flow(_))) { vec![Block::Same(run.to_vec())] } else { run.to_vec() }).collect()
    }
    /// The width of each if they stand beside each other.
    fn same_columns(&self, all: &[Block], group: Option<usize>, w: f64) -> Option<f64> {
        let cw = (w - TILE * (all.len() - 1) as f64) / all.len() as f64;
        (all.len() < 5 && all.iter().all(|b| self.block_range(b, group).0 <= cw)).then_some(cw)
    }
    /// Parts after each other that have the same names in them become one block.
    fn with_kin(&self, all: Vec<Block>) -> Vec<Block> {
        let part = |b: &Block| match b { Block::One(i) if self.items[*i].kind == Kind::Section && !self.firm.contains(i) && self.kids.contains_key(i) => Some(*i), _ => None };
        let mut out: Vec<Block> = vec![];
        for run in all.chunk_by(|a, b| part(a).is_some() && part(b).is_some()) {
            let parts: Vec<usize> = run.iter().filter_map(part).collect();
            if parts.len() < 2 {
                out.extend(run.iter().cloned());
                continue;
            }
            let cells: Vec<Vec<Vec<usize>>> = parts.iter().map(|p| self.cells(*p)).collect();
            let names: Vec<Vec<String>> = parts.iter().zip(&cells).map(|(p, c)| kin::keys(self.items[*p], &c.iter().map(|c| self.items[c[0]]).collect::<Vec<_>>())).collect();
            let mut at = 0;
            for (from, many) in kin::runs(&names) {
                out.extend(run[at..from].iter().cloned());
                at = from + many;
                out.push(Block::Kin(Rc::new(self.kin(&parts[from..at], &cells[from..at], &names[from..at]))));
            }
            out.extend(run[at..].iter().cloned());
        }
        out
    }
    /// Parts of one kind that somebody has joined with lines, each with the next.
    fn joined_kin(&self, all: &[usize], joins: &[(usize, usize, f64)]) -> Option<Rc<Kin>> {
        let next = |a: usize, b: usize| all.iter().position(|i| *i == a)?.abs_diff(all.iter().position(|i| *i == b)?).eq(&1).then_some(());
        if all.len() > 4 || !all.iter().all(|i| self.items[*i].kind == Kind::Section && self.kids.contains_key(i)) || !joins.iter().filter(|j| all.contains(&j.0)).all(|j| next(j.0, j.1).is_some()) {
            return None;
        }
        let cells: Vec<Vec<Vec<usize>>> = all.iter().map(|p| self.cells(*p)).collect();
        let names: Vec<Vec<String>> = all.iter().zip(&cells).map(|(p, c)| kin::keys(self.items[*p], &c.iter().map(|c| self.items[c[0]]).collect::<Vec<_>>())).collect();
        let wide = joins.iter().filter(|j| all.contains(&j.0)).map(|j| j.2).fold(0.0, f64::max);
        (kin::runs(&names) == [(0, all.len())]).then(|| Rc::new(Kin { joined: true, gap: ACROSS.max(if wide > 0.0 { wide + 26.0 } else { 0.0 }), ..self.kin(all, &cells, &names) }))
    }
    /// Three and more narrow parts, each joined with the next by an arrow between the parts themselves, and nothing else. Wide ones, each with
    /// something of its own in it, go from top to bottom like other steps.
    fn chain(&self, all: &[usize], joins: &[(usize, usize, f64)], lay: &str) -> Option<Rc<Kin>> {
        let ours: Vec<_> = joins.iter().filter(|j| all.contains(&j.0)).collect();
        let part = |i: &usize| self.items[*i].kind == Kind::Section && self.kids.contains_key(i) && !self.firm.contains(i) && self.range(*i).0 <= 360.0;
        let own = |a: usize, b: usize| self.edges.iter().filter(|e| self.up_to(e.0, self.parent[a]) == Some(a) && self.up_to(e.1, self.parent[a]) == Some(b)).all(|e| (e.0, e.1) == (a, b));
        if all.len() < 3 || lay == "column" || ours.len() + 1 != all.len() || !all.iter().all(part) || !ours.iter().all(|j| own(j.0, j.1)) {
            return None;
        }
        let mut order = vec![*all.iter().find(|i| !ours.iter().any(|j| j.1 == **i))?];
        while let Some(j) = ours.iter().find(|j| j.0 == order[order.len() - 1]) {
            if order.contains(&j.1) { return None }
            order.push(j.1);
        }
        let wide = ours.iter().map(|j| j.2).fold(0.0, f64::max);
        (order.len() == all.len()).then(|| Rc::new(Kin { parts: order, lines: vec![], ways: vec![], joined: true, gap: ACROSS.max(if wide > 0.0 { wide + 26.0 } else { 0.0 }), chain: true }))
    }
    /// What is in a part, notes after each other as one.
    fn cells(&self, part: usize) -> Vec<Vec<usize>> {
        self.kids.get(&part).map_or(vec![], |k| k.chunk_by(|a, b| is_line(self.items[*a]) && is_line(self.items[*b])).map(<[usize]>::to_vec).collect())
    }
    fn kin(&self, parts: &[usize], cells: &[Vec<Vec<usize>>], names: &[Vec<String>]) -> Kin {
        let (at, many) = kin::lines(names);
        let mut ways = vec![false; many];
        let mut plain = parts.iter().all(|p| matches!(self.items[*p].lay.as_str(), "" | "column"));
        for (k, p) in parts.iter().enumerate() {
            let line = |i: usize| cells[k].iter().position(|c| c.contains(&i)).map(|c| at[k][c]);
            let joins = self.joins(self.kids.get(p).map_or(&[], |k| k), Some(*p));
            for (a, b, _) in &joins {
                let (Some(a), Some(b)) = (line(*a), line(*b)) else { continue };
                // Only steps that go on to the next one, or past a line that this part has nothing on.
                plain &= a < b && !at[k].iter().any(|l| *l > a && *l < b);
                (a..b).for_each(|l| ways[l] = true);
            }
        }
        let mut lines = vec![vec![None; parts.len()]; many];
        cells.iter().enumerate().for_each(|(k, c)| c.iter().enumerate().for_each(|(n, c)| lines[at[k][n]][k] = Some(c.clone())));
        Kin { parts: parts.to_vec(), lines: if plain { lines } else { vec![] }, ways, gap: parts.first().map_or(TILE, |p| self.tile(self.parent[*p])), joined: false, chain: false }
    }

    // Parts of the same kind

    /// How wide one of them is: at least, and best.
    fn kin_range(&self, k: &Kin) -> (f64, f64) {
        if k.lines.is_empty() {
            return k.parts.iter().map(|p| self.range(*p)).fold((0.0, 0.0), |m, r| (m.0.max(r.0), m.1.max(r.1)));
        }
        let cells = k.lines.iter().flatten().flatten().flatten().map(|i| self.range(*i)).fold((0.0f64, 0.0f64), |m, r| (m.0.max(r.0), m.1.max(r.1)));
        let head = k.parts.iter().map(|p| { let i = self.items[*p]; text_width(snug::heading(i).0, snug::heading_size(i), Role::Name) + snug::heading_tag(i) + 2.0 * PAD + 10.0 }).fold(0.0, f64::max);
        let least = (cells.0.min(230.0) + 2.0 * PAD).max(head.min(262.0));
        (least, (cells.1.min(300.0) + 2.0 * PAD).max(least).max(head.min(330.0)))
    }
    /// So many of them in a row, and how wide each is then. Three are never two and one below them.
    fn kin_columns(&self, k: &Kin, w: f64) -> (usize, f64) {
        let (n, (least, best)) = (k.parts.len(), self.kin_range(k));
        let cell = |c: usize| (w - k.gap * (c - 1) as f64) / c as f64;
        let good = |c: usize| match n { _ if k.chain => c < 5 && (n > 4 || c == n || n == 4 && c == 2), _ if k.joined => c == n, 0..=3 | 5 => c == n, 4 => c != 3, 6 => c == 6 || c == 3 || c == 2, _ => c > 2 };
        // Among very many the order of the columns is no question of a hole at the end any more.
        let from = if n > 24 && !k.chain { (2..=7).rev().find(|c| cell(*c) >= least.max(best * 0.85)).unwrap_or(2) } else { 2 };
        let c = (from..=if n > 24 && !k.chain { from } else { n.min(7) }).filter(|c| (n > 24 && !k.chain || good(*c)) && cell(*c) >= least).min_by_key(|c| {
            let h: f64 = k.parts.chunks(*c).map(|row| self.kin_high(k, row, cell(*c)) + k.gap.min(TILE)).sum();
            (h * (1.0 + 0.3 * ((c - n % c) % c) as f64 / n as f64)).round() as i64
        });
        c.map_or((1, w.min(best * 2.0)), |c| (c, cell(c)))
    }
    fn kin_below(&self, k: &Kin) -> f64 {
        if k.joined { DOWN } else { k.gap }
    }
    /// How high a row of them is.
    fn kin_high(&self, k: &Kin, row: &[usize], w: f64) -> f64 {
        if k.lines.is_empty() {
            return row.iter().map(|p| self.high(*p, w)).fold(0.0, f64::max);
        }
        let band = row.iter().map(|p| snug::band(&Item { w, ..self.items[*p].clone() })).fold(0.0, f64::max);
        band + self.kin_lines(k, row, w).last().map_or(0.0, |l| l.1 + l.2) + PAD
    }
    /// The lines that this row of them has something on: which, from where, and how high.
    fn kin_lines(&self, k: &Kin, row: &[usize], w: f64) -> Vec<(usize, f64, f64)> {
        let here: Vec<usize> = row.iter().map(|p| k.parts.iter().position(|q| q == p).unwrap()).collect();
        let (mut out, mut y, mut way): (Vec<(usize, f64, f64)>, f64, bool) = (vec![], 0.0, false);
        for (n, line) in k.lines.iter().enumerate() {
            let h = here.iter().filter_map(|k| line[*k].as_ref()).map(|c| self.cell_high(c, w - 2.0 * PAD)).fold(0.0, f64::max);
            if h > 0.0 {
                y += if out.is_empty() { 0.0 } else if way { DOWN } else { 9.0 };
                out.push((n, y, h));
                if here.iter().filter_map(|k| line[*k].as_ref()).flatten().any(|i| self.holds.contains(i)) { y += FOOT - 3.0 }
                (y, way) = (y + h, false);
            }
            way |= k.ways[n];
        }
        out
    }
    fn cell_high(&self, cell: &[usize], w: f64) -> f64 {
        cell.iter().map(|i| self.high(*i, w)).sum()
    }
    fn kin_put(&self, k: &Kin, (x0, y0, w): (f64, f64, f64)) {
        let (c, cw) = self.kin_columns(k, w);
        let mut y = y0;
        for row in k.parts.chunks(c) {
            let h = self.kin_high(k, row, cw);
            let lines = if k.lines.is_empty() { vec![] } else { self.kin_lines(k, row, cw) };
            let band = row.iter().map(|p| snug::band(&Item { w: cw, ..self.items[*p].clone() })).fold(0.0, f64::max);
            for (n, p) in row.iter().enumerate() {
                let (from, to) = ((x0 + n as f64 * (cw + k.gap)).round(), (x0 + n as f64 * (cw + k.gap) + cw).round());
                if k.lines.is_empty() {
                    self.even.set(k.chain);
                    self.put(*p, from, y, to - from, h);
                    self.even.set(false);
                    continue;
                }
                self.out.borrow_mut().insert(*p, Rect::new(from, y, to - from, h));
                let own = k.parts.iter().position(|q| q == p).unwrap();
                for (line, top, high) in &lines {
                    let Some(cell) = &k.lines[*line][own] else { continue };
                    let (x, w, mut y) = (from + PAD, to - from - 2.0 * PAD, y + band + top);
                    if let [one] = cell[..] {
                        self.put(one, x, y, w, *high);
                        continue;
                    }
                    for i in cell {
                        let h = self.high(*i, w);
                        self.out.borrow_mut().insert(*i, Rect::new(x, y, w, h));
                        y += h;
                    }
                }
            }
            y += h + self.kin_below(k);
        }
    }
    fn with_notes(&self, all: Vec<Block>) -> Vec<Block> {
        let mut out: Vec<Block> = vec![];
        for b in all {
            match (&b, out.last_mut()) {
                (Block::One(i), Some(Block::Notes(l))) if is_line(self.items[*i]) => l.push(*i),
                (Block::One(i), _) if is_line(self.items[*i]) => out.push(Block::Notes(vec![*i])),
                _ => out.push(b),
            }
        }
        out
    }
    fn strips(&self, ids: &[usize]) -> Vec<Vec<usize>> {
        let mut out: Vec<Vec<usize>> = vec![];
        let mut open = false;
        for i in ids {
            if !is_frame(self.items[*i]) {
                open = false;
            } else if open {
                out.last_mut().unwrap().push(*i);
            } else {
                out.push(vec![*i]);
                open = true;
            }
        }
        out.retain(|s| s.len() > 1);
        out
    }
    /// From top to bottom: everything below all that leads to it. Ways back do not count.
    fn ranks(&self, ids: &[usize], joins: &[(usize, usize, f64)]) -> Vec<Vec<usize>> {
        let n = ids.len();
        let at: HashMap<usize, usize> = ids.iter().enumerate().map(|(k, i)| (*i, k)).collect();
        let mut next: Vec<Vec<usize>> = vec![vec![]; n];
        for (a, b, _) in joins {
            if let (Some(a), Some(b)) = (at.get(a), at.get(b)) {
                next[*a].push(*b);
            }
        }
        // Deep first, from what nothing leads to. An arrow to something one is still in the middle of leads back.
        let mut into = vec![0; n];
        next.iter().flatten().for_each(|b| into[*b] += 1);
        let mut state = vec![0u8; n];
        let mut keep: Vec<(usize, usize)> = vec![];
        let order: Vec<usize> = (0..n).filter(|k| into[*k] == 0).chain((0..n).filter(|k| into[*k] > 0)).collect();
        for start in order {
            let mut way = vec![(start, 0usize)];
            if state[start] == 0 { state[start] = 1 } else { continue }
            while let Some((k, m)) = way.last_mut() {
                let k = *k;
                if let Some(t) = next[k].get(*m).copied() {
                    *m += 1;
                    if state[t] != 1 {
                        keep.push((k, t));
                    }
                    if state[t] == 0 {
                        state[t] = 1;
                        way.push((t, 0));
                    }
                } else {
                    state[k] = 2;
                    way.pop();
                }
            }
        }
        let mut rank = vec![0usize; n];
        for _ in 0..n {
            let mut moved = false;
            for (a, b) in &keep {
                if rank[*b] <= rank[*a] {
                    rank[*b] = rank[*a] + 1;
                    moved = true;
                }
            }
            if !moved { break }
        }
        // A beginning stands right above what it leads to.
        for k in 0..n {
            if into[k] == 0 {
                if let Some(t) = keep.iter().filter(|e| e.0 == k).map(|e| rank[e.1]).min() {
                    rank[k] = t.saturating_sub(1);
                }
            }
        }
        for s in self.strips(ids) {
            let r = s.iter().map(|i| rank[at[i]]).max().unwrap_or(0);
            let r = s.iter().map(|i| rank[at[i]]).filter(|_| true).min().unwrap_or(0).max(s.iter().filter(|i| !next[at[*i]].is_empty()).map(|i| rank[at[i]]).max().unwrap_or(r));
            s.iter().filter(|i| into[at[*i]] == 0).for_each(|i| rank[at[i]] = r);
        }
        let most = rank.iter().max().map_or(0, |m| m + 1);
        let mut rows: Vec<Vec<usize>> = (0..most).map(|r| (0..n).filter(|k| rank[*k] == r).collect()).collect();
        rows.retain(|r: &Vec<usize>| !r.is_empty());
        // Those that are joined stand below each other: each row follows the middle of its neighbours, a few times down and up.
        let place = |rows: &Vec<Vec<usize>>| { let mut p = vec![0.0; n]; rows.iter().for_each(|r| r.iter().enumerate().for_each(|(k, i)| p[*i] = (k as f64 + 0.5) / r.len() as f64)); p };
        let crossings = |rows: &Vec<Vec<usize>>| {
            let p = place(rows);
            let mut c = 0;
            for (x, (a, b)) in keep.iter().enumerate() {
                for (d, e) in &keep[x + 1..] {
                    if rank[*a] == rank[*d] && rank[*b] == rank[*e] && (p[*a] - p[*d]) * (p[*b] - p[*e]) < 0.0 { c += 1 }
                }
            }
            c
        };
        let mut best = (crossings(&rows), rows.clone());
        for turn in 0..6 {
            let p = place(&rows);
            for row in &mut rows {
                let mean = |k: usize| {
                    let near: Vec<f64> = keep.iter().filter_map(|(a, b)| if turn % 2 == 0 { (*b == k).then(|| p[*a]) } else { (*a == k).then(|| p[*b]) }).collect();
                    if near.is_empty() { p[k] } else { near.iter().sum::<f64>() / near.len() as f64 }
                };
                let mut keys: Vec<(f64, usize)> = row.iter().map(|k| (mean(*k), *k)).collect();
                keys.sort_by(|a, b| (a.0 * 1000.0).round().total_cmp(&(b.0 * 1000.0).round()).then(a.1.cmp(&b.1)));
                *row = keys.into_iter().map(|k| k.1).collect();
            }
            let c = crossings(&rows);
            if c < best.0 {
                best = (c, rows.clone());
            }
        }
        best.1.into_iter().map(|r| r.into_iter().map(|k| ids[k]).collect()).collect()
    }

    fn block_range(&self, b: &Block, group: Option<usize>) -> (f64, f64, f64) {
        match b {
            Block::Kin(k) => {
                let (n, (least, best)) = (k.parts.len() as f64, self.kin_range(k));
                let row = |c: f64, w: f64| c * w + (c - 1.0) * k.gap;
                // Up to six stand in one row if there is any way to.
                if k.chain {
                    return (row(if n < 5.0 { n } else { 3.0 }, least), row(n.min(4.0), best), f64::INFINITY);
                }
                let few = if n < 4.0 || n == 5.0 || k.joined { n } else if n == 4.0 { 2.0 } else { 3.0 };
                (row(few, least), row(if n > 6.0 { (n / 2.0).ceil().min(5.0) } else { n }, best), f64::INFINITY)
            }
            Block::Same(all) => {
                let r: Vec<_> = all.iter().map(|b| self.block_range(b, group)).collect();
                (r.iter().map(|r| r.0).fold(0.0, f64::max), r.iter().map(|r| r.1).fold(0.0, f64::max) * r.len() as f64 + TILE * (r.len() - 1) as f64, f64::INFINITY)
            }
            Block::Part(head, all) => {
                let own = self.range(*head);
                all.iter().map(|b| self.block_range(b, group)).fold((own.0, own.1, 0.0f64), |m, r| (m.0.max(r.0), m.1.max(r.1), m.2.max(r.2)))
            }
            Block::One(i) => { let r = self.range(*i); if group.is_none() && self.items[*i].kind == Kind::Box && snug::is_row(self.items[*i]) && !self.firm.contains(i) { (r.0, r.1, (r.1 * 2.0).max(340.0)) } else { r } }
            Block::Notes(l) => l.iter().map(|i| self.range(*i)).fold((0.0, 0.0, f64::INFINITY), |m, r| (m.0.max(r.0), m.1.max(r.1), r.2)),
            Block::Flow(ranks) => {
                let gap = LANES;
                let sum = |f: &dyn Fn(usize) -> f64| ranks.iter().map(|r| r.iter().map(|i| f(*i)).sum::<f64>() + gap * (r.len() - 1) as f64).fold(0.0, f64::max);
                let (min, best) = (sum(&|i| self.range(i).0), sum(&|i| self.range(i).1));
                // Words beside an arrow need their room, and those of a way there and back stand at both sides.
                let all: Vec<usize> = ranks.iter().flatten().copied().collect();
                let joins = self.joins(&all, group);
                let said = joins.iter().filter(|e| e.2 > 0.0).map(|e| if joins.iter().any(|o| (o.0, o.1) == (e.1, e.0)) { 2.0 * e.2 + 46.0 } else { e.2 + 54.0 }).fold(0.0, f64::max);
                let (min, best) = (min.max(said), best.max(said));
                let sections = ranks.iter().flatten().any(|i| self.items[*i].kind == Kind::Section);
                // Bars that are much longer than their words say nothing more.
                (min, best, if sections || group.is_some() { f64::INFINITY } else { (best * if ranks.iter().flatten().any(|i| self.items[*i].text.contains('\n')) { 2.2 } else { 1.25 }).max(420.0) })
            }
        }
    }

    // Lines of a flow

    /// Whose steps should run the same way: those in all sections of one level, and those on it.
    fn family(&self, group: Option<usize>) -> (bool, Option<usize>) {
        (group.is_some(), group.and_then(|g| self.parent[g]))
    }
    fn lines(&self, ranks: &[Vec<usize>], group: Option<usize>, w: f64) -> Vec<Line> {
        let all: Vec<usize> = ranks.iter().flatten().copied().collect();
        let joins = self.joins(&all, group);
        let lay = group.map_or("", |g| self.items[g].lay.as_str());
        let small = |i: usize| !matches!(self.items[i].kind, Kind::Section | Kind::Table);
        // Parts of a plan that follow each other stand side by side as well.
        let alike = |a: usize, b: usize| small(a) && small(b) || self.items[a].kind == Kind::Section && self.items[b].kind == Kind::Section;
        let label = |a: usize, b: usize| joins.iter().filter(|e| (e.0, e.1) == (a, b) || (e.1, e.0) == (a, b)).map(|e| e.2).fold(0.0, f64::max);
        let gap = |a: usize, b: usize| ACROSS.max(label(a, b) + self.beside(&joins, a, b));
        // Either all steps run across, or they stand below each other. A way that turns every now and then is hard to follow.
        let lay = if self.down.contains(&self.family(group)) { "column" } else { lay };
        let body = ranks.iter().position(|r| !r.iter().all(|i| is_frame(self.items[*i]))).unwrap_or(0);
        let straight = ranks[body..].iter().all(|r| r.len() == 1 || r.iter().any(|i| !small(*i))) || ranks.len() <= 3;
        let mut out: Vec<Line> = vec![];
        let mut k = 0;
        while k < ranks.len() {
            // Steps that follow each other one by one share a line if all of them have room in it.
            let strip = ranks[k].len() > 1 && ranks[k].iter().all(|i| is_frame(self.items[*i])) && joins.iter().filter(|e| ranks[k].contains(&e.0)).all(|e| Some(&e.0) == ranks[k].last());
            let mut end = k + 1;
            if (ranks[k].len() == 1 || strip) && ranks[k].iter().all(|i| small(*i) || self.items[*i].kind == Kind::Section) && lay != "column" && (straight || strip || self.items[ranks[k][0]].kind == Kind::Section) {
                while end < ranks.len() && ranks[end].len() == 1 && alike(*ranks[k].last().unwrap(), ranks[end][0]) && joins.iter().any(|e| e.0 == *ranks[end - 1].last().unwrap() && e.1 == ranks[end][0]) && !joins.iter().any(|e| ranks[k..end - 1].iter().flatten().any(|i| e.0 == *i) && e.1 == ranks[end][0]) {
                    end += 1;
                }
                // What many ways leave from is as wide as all that comes after it, so that each of them is short.
                // And so is what sends ways with words in different directions.
                let many = |r: &Vec<usize>| r.len() > 2 || r.len() == 2 && r.iter().all(|b| label(*ranks[end - 1].last().unwrap(), *b) > 0.0);
                if end > k + 1 && ranks.get(end).is_some_and(many) {
                    end -= 1;
                }
            }
            let wide = |to: usize| {
                let ids: Vec<usize> = ranks[k..to].iter().flatten().copied().collect();
                ids.iter().map(|i| { let r = self.range(*i); if self.items[*i].kind == Kind::Section { (r.0 + r.1) / 2.0 } else { r.1 } }).sum::<f64>() + (1..ids.len()).map(|n| if strip && n < ranks[k].len() { TILE } else { gap(ids[n - 1], ids[n]) }).sum::<f64>()
            };
            if end > k + 1 && wide(end) > w {
                if strip && wide(k + 2) <= w {
                    end = k + 2;
                } else {
                    // Then all of them stand below each other.
                    out.extend(ranks[k..end].iter().map(|r| Line { ids: r.clone(), across: false, below: None, wide: 0.0 }));
                    k = end;
                    continue;
                }
            }
            out.push(Line { ids: ranks[k..end].iter().flatten().copied().collect(), across: end > k + 1, below: None, wide: 0.0 });
            k = end;
        }
        out
    }
    /// What an arrow that runs across needs beside its words: its head, and two heads if another one comes back.
    fn beside(&self, joins: &[(usize, usize, f64)], a: usize, b: usize) -> f64 {
        if [(a, b), (b, a)].iter().all(|p| joins.iter().any(|e| (e.0, e.1) == *p)) { 46.0 } else { 26.0 }
    }
    fn gaps(&self, line: &Line, joins: &[(usize, usize, f64)]) -> Vec<f64> {
        line.ids.windows(2).map(|p| {
            if is_frame(self.items[p[0]]) && is_frame(self.items[p[1]]) {
                return TILE;
            }
            let own = match joins.iter().find(|e| (e.0, e.1) == (p[0], p[1]) || (e.1, e.0) == (p[0], p[1])) {
                Some(_) => { let words = joins.iter().filter(|e| (e.0, e.1) == (p[0], p[1]) || (e.1, e.0) == (p[0], p[1])).map(|e| e.2).fold(0.0, f64::max); ACROSS.max(if words > 0.0 { words + self.beside(joins, p[0], p[1]) } else { 0.0 }) }
                None => LANES,
            };
            own + self.room(&[p[0]], &[p[1]], self.parent[p[0]]) + self.air.get(&self.parent[p[0]]).copied().unwrap_or(0.0)
        }).collect()
    }

    /// Shares a width so that a row is as low as it can be, and fills it.
    fn share(&self, ids: &[usize], w: f64) -> Vec<f64> {
        let n = ids.len();
        // A box is not much wider than its words need.
        let ranges: Vec<(f64, f64, f64)> = ids.iter().map(|i| self.range(*i)).zip(ids).map(|(r, i)| if self.items[*i].kind == Kind::Box && r.2.is_infinite() { (r.0, r.1, if n == 1 { (r.1 * 2.0).max(340.0) } else { (r.1 * 2.0).max(190.0) }) } else { r }).collect();
        let sum = |v: &[f64]| v.iter().sum::<f64>();
        let least: Vec<f64> = ranges.iter().map(|r| r.0).collect();
        if sum(&least) >= w {
            // Too narrow for all of them. Nobody gets less than its share.
            return least.iter().map(|m| m * w / sum(&least)).collect();
        }
        let tallest = |ws: &[f64]| ids.iter().zip(ws).map(|(i, w)| self.high(*i, *w)).fold(0.0, f64::max);
        // Equal shares look best, if they are no worse.
        let even: Vec<f64> = vec![w / n as f64; n];
        let same = ids.iter().all(|i| self.items[*i].kind == self.items[ids[0]].kind) && self.items[ids[0]].kind != Kind::Section;
        let fits = even.iter().zip(&ranges).all(|(w, r)| *w >= r.0 && *w <= r.2);
        // Otherwise the highest gets more, as long as that helps.
        let mut ws = least.clone();
        let step = (w - sum(&ws)) / 28.0;
        for _ in 0..28 {
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|a, b| self.high(ids[*b], ws[*b]).total_cmp(&self.high(ids[*a], ws[*a])));
            let left = w - sum(&ws);
            let k = order[0];
            if ws[k] + step > ranges[k].2 || self.high(ids[k], (ws[k] + left).min(ranges[k].2)) >= self.high(ids[k], ws[k]) {
                break;
            }
            ws[k] += step;
        }
        if same && fits && tallest(&even) <= tallest(&ws) + 3.0 {
            return even;
        }
        // The rest goes to all, to each as much as it has to say.
        for _ in 0..6 {
            let left = w - sum(&ws);
            if left < 0.5 {
                break;
            }
            let open: Vec<usize> = (0..n).filter(|k| ws[*k] < ranges[*k].2 - 0.5).collect();
            // First up to the best width of each, and then on.
            let need: Vec<f64> = (0..n).map(|k| if open.contains(&k) { (ranges[k].1 - ws[k]).max(0.0) } else { 0.0 }).collect();
            let (weights, much) = if sum(&need) > 0.5 { let s = sum(&need); (need, left.min(s)) } else { ((0..n).map(|k| if open.contains(&k) { ranges[k].1 } else { 0.0 }).collect(), left) };
            let all = sum(&weights);
            if all <= 0.0 {
                break;
            }
            for k in 0..n {
                ws[k] = (ws[k] + much * weights[k] / all).min(ranges[k].2);
            }
        }
        ws
    }

    /// Lays out one line and returns how high it is. Without a place it only measures.
    fn line(&self, line: &Line, joins: &[(usize, usize, f64)], w: f64, at: Option<(f64, f64, f64)>) -> f64 {
        let gaps = self.gaps(line, joins);
        let mut ws = self.share(&line.ids, w - gaps.iter().sum::<f64>());
        if line.wide > 0.0 { ws[0] = ws[0].max(line.wide.min(w)) }
        let hs: Vec<f64> = line.ids.iter().zip(&ws).map(|(i, w)| self.high(*i, *w)).collect();
        let below = |k: usize| line.below.filter(|b| b.0 == k).map_or(0.0, |b| DOWN + self.high(b.1, ws[k]));
        let h = (0..hs.len()).map(|k| hs[k] + below(k)).fold(0.0, f64::max);
        let Some((mut x, y, more)) = at else { return h };
        // What is not wide enough for the line stands in its middle.
        x += ((w - ws.iter().sum::<f64>() - gaps.iter().sum::<f64>()) / 2.0).max(0.0);
        let h = h + more;
        for (k, i) in line.ids.iter().enumerate() {
            let (from, to) = (x.round(), (x + ws[k]).round());
            let b = below(k);
            // What is much lower than its neighbours in a row of steps stands in the middle, where the arrow goes.
            let (own, room) = (self.high(*i, to - from), h - b);
            let y0 = if line.across && self.up_to_high(*i, own, room) < room { y + ((room - own) / 2.0).round() } else { y };
            self.put(*i, from, y0, to - from, room - (y0 - y) * 2.0);
            if let Some((_, under)) = line.below.filter(|b| b.0 == k) {
                // Right below the thing itself, which ends where what is in it ends.
                let own = b - DOWN;
                let end = self.out.borrow().get(i).map_or(y + h - b, |r| r.bottom());
                self.put(under, from, end + DOWN, to - from, own);
            }
            x += ws[k] + gaps.get(k).copied().unwrap_or(0.0);
        }
        h
    }

    fn flow(&self, ranks: &[Vec<usize>], group: Option<usize>, w: f64, at: Option<(f64, f64, f64)>) -> f64 {
        let mut lines = self.lines(ranks, group, w);
        let all: Vec<usize> = ranks.iter().flatten().copied().collect();
        let joins = self.joins(&all, group);
        // Where two ways of different length end in one thing, it stands below the shorter one.
        if let [.., before, last] = &lines[..] {
            if last.ids.len() == 1 && before.ids.len() == 2 && !before.across && before.ids.iter().all(|i| self.items[*i].kind == Kind::Section && joins.iter().any(|e| (e.0, e.1) == (*i, last.ids[0]))) && self.items[last.ids[0]].kind != Kind::Section {
                let ws = self.share(&before.ids, w - self.gaps(before, &joins).iter().sum::<f64>());
                let hs: Vec<f64> = before.ids.iter().zip(&ws).map(|(i, w)| self.high(*i, *w)).collect();
                let k = usize::from(hs[1] < hs[0]);
                if hs[1 - k] - hs[k] >= DOWN + self.high(last.ids[0], ws[k]) && ws[k] >= self.range(last.ids[0]).0 {
                    let one = last.ids[0];
                    lines.pop();
                    lines.last_mut().unwrap().below = Some((k, one));
                }
            }
        }
        let single = |l: &Line| l.ids.len() == 1 && self.items[l.ids[0]].kind == Kind::Box && self.range(l.ids[0]).2.is_infinite();
        let wide = lines.iter().filter(|l| single(l)).map(|l| (self.range(l.ids[0]).1 * 2.0).max(340.0)).fold(0.0, f64::max);
        let said = joins.iter().filter(|e| e.2 > 0.0).map(|e| if joins.iter().any(|o| (o.0, o.1) == (e.1, e.0)) { 2.0 * e.2 + 46.0 } else { 0.0 }).fold(0.0, f64::max);
        let wide = wide.max(said);
        // In a part they fill it.
        // From where three and more ways with words leave, each has to find its own.
        let hub = |i: usize| joins.iter().filter(|e| e.0 == i && e.2 > 0.0).count() > 2;
        lines.iter_mut().filter(|l| single(l)).for_each(|l| l.wide = if group.is_some() || hub(l.ids[0]) { w } else { wide });
        let air = self.air.get(&group).copied().unwrap_or(0.0);
        let gap = |a: &Line, b: &Line| {
            // Arrows that have to step aside need a little more room, each its own line.
            let many = a.ids.iter().filter(|i| joins.iter().filter(|e| e.0 == **i && b.ids.contains(&e.1)).count() > 0).count().min(b.ids.len());
            // Words need some, too, where a part begins below them.
            let said = joins.iter().any(|e| e.2 > 0.0 && a.ids.contains(&e.0) && b.ids.contains(&e.1) && self.items[e.1].kind == Kind::Section);
            let foot = if a.ids.iter().any(|i| self.holds.contains(i)) { FOOT } else { 0.0 };
            foot + air + DOWN + if many > 2 { 8.0 * (many - 2).min(3) as f64 } else if said { 6.0 } else { 0.0 }
        };
        // An arrow with words may pass several lines, and any of the gaps may be the one it needs.
        let room = |k: usize| if self.tight.is_empty() { 0.0 } else { self.room(&lines[..=k].iter().flat_map(|l| l.ids.clone()).collect::<Vec<_>>(), &lines[k + 1..].iter().flat_map(|l| l.ids.clone()).collect::<Vec<_>>(), group) };
        let gaps: Vec<f64> = (1..lines.len()).map(|k| gap(&lines[k - 1], &lines[k]) + room(k - 1)).collect();
        let hs: Vec<f64> = lines.iter().map(|l| self.line(l, &joins, w, None)).collect();
        let h = hs.iter().sum::<f64>() + gaps.iter().sum::<f64>();
        let Some((x, y, room)) = at else { return h };
        if ranks.len() > 1 {
            self.ran.borrow_mut().insert((group, all[0]), lines.iter().any(|l| l.across));
        }
        // A little of what is left over goes into the lines themselves.
        let more = ((room - h) / lines.len() as f64).clamp(0.0, 12.0);
        let mut top = y;
        for (k, l) in lines.iter().enumerate() {
            self.line(l, &joins, w, Some((x, top, more)));
            top += hs[k] + more + gaps.get(k).copied().unwrap_or(0.0);
        }
        h
    }

    // A whole group

    fn block_high(&self, b: &Block, group: Option<usize>, w: f64) -> f64 {
        let (kind, first, many) = match b {
            Block::One(i) => return self.high(*i, w),
            Block::Notes(l) => return self.note_columns(l, group, w).iter().map(|(l, w)| l.iter().map(|i| self.high(*i, *w)).sum()).fold(0.0, f64::max),
            Block::Same(all) => return match self.same_columns(all, group, w) {
                Some(cw) => all.iter().map(|b| self.block_high(b, group, cw)).fold(0.0, f64::max),
                None => all.iter().map(|b| self.block_high(b, group, w)).sum::<f64>() + TILE * (all.len() - 1) as f64,
            },
            Block::Flow(ranks) => (0, ranks[0][0], ranks.len()),
            Block::Kin(k) => (1, k.parts[0], k.parts.len()),
            Block::Part(head, all) => (2, *head, all.len()),
        };
        let key = (kind, first, many, (w * 2.0).round() as i64);
        if let Some(h) = self.blocks_high.borrow().get(&key) {
            return *h;
        }
        let h = match b {
            Block::Flow(ranks) => self.flow(ranks, group, w, None),
            Block::Kin(k) => { let ((c, cw), gap) = (self.kin_columns(k, w), self.kin_below(k)); k.parts.chunks(c).map(|row| self.kin_high(k, row, cw) + gap).sum::<f64>() - gap }
            Block::Part(head, all) => self.high(*head, w) + if all.is_empty() { 0.0 } else { self.under(*head) + self.rows_high(&self.rows(all, group, w, false).0, all, group) },
            _ => 0.0,
        };
        self.blocks_high.borrow_mut().insert(key, h);
        h
    }
    /// A long list in a wide part stands in two columns.
    fn note_columns<'b>(&self, l: &'b [usize], group: Option<usize>, w: f64) -> Vec<(&'b [usize], f64)> {
        let half = ((w - LANES) / 2.0).floor();
        let free = group.is_some_and(|g| self.items[g].lay.is_empty() || self.items[g].lay == "grid");
        if l.len() < 8 || !free || half < 230.0 || !l.iter().all(|i| self.high(*i, half) <= self.high(*i, w)) {
            return vec![(l, w)];
        }
        let (a, b) = l.split_at(l.len().div_ceil(2));
        vec![(a, half), (b, half)]
    }
    fn block_put(&self, b: &Block, group: Option<usize>, (x, y, w, h): (f64, f64, f64, f64)) {
        match b {
            Block::One(i) => self.put(*i, x, y, w, h),
            Block::Notes(l) => {
                // On the board the card reaches down as far as its neighbours, and its last line with it.
                let all = self.block_high(b, group, w);
                let more = if group.is_none() && h - all <= (all * 0.4).max(28.0) { (h - all).max(0.0) } else { 0.0 };
                let mut x = x;
                for (l, w) in self.note_columns(l, group, w) {
                    let mut y = y;
                    for (k, i) in l.iter().enumerate() {
                        let own = self.high(*i, w) + if k + 1 == l.len() { more } else { 0.0 };
                        self.out.borrow_mut().insert(*i, Rect::new(x, y, w, own));
                        y += own;
                    }
                    x += w + LANES;
                }
            }
            Block::Flow(ranks) => { self.flow(ranks, group, w, Some((x, y, h))); }
            Block::Same(all) => {
                let columns = self.same_columns(all, group, w);
                // Their upper edges meet, and their own heights are the same.
                let first = |b: &Block, w: f64| match b { Block::One(i) => self.high(*i, w), Block::Flow(r) => self.high(r[0][0], w), _ => 0.0 };
                let (mut x, mut y) = (x, y);
                for b in all {
                    let bw = columns.unwrap_or(w);
                    let own = self.block_high(b, group, bw);
                    let high = if columns.is_some() { all.iter().map(|b| first(b, bw)).fold(0.0, f64::max) } else { own };
                    self.block_put(b, group, (x, y, bw, if matches!(b, Block::One(_)) { high } else { own }));
                    if let Block::Flow(r) = b {
                        let mut out = self.out.borrow_mut();
                        let one = out.get_mut(&r[0][0]).unwrap();
                        (one.x, one.w) = (x, bw);
                    }
                    if columns.is_some() { x += bw + TILE } else { y += own + TILE }
                }
            }
            Block::Kin(k) => self.kin_put(k, (x, y, w)),
            Block::Part(head, all) => {
                let own = self.high(*head, w);
                self.put(*head, x, y, w, own);
                if !all.is_empty() {
                    self.put_rows(all, &self.rows(all, group, w, false).0, group, (x, y + own + self.under(*head), w, 0.0));
                }
            }
        }
    }
    /// The same as `share`, for blocks.
    fn share_blocks(&self, all: &[&Block], group: Option<usize>, w: f64) -> Option<Vec<f64>> {
        let n = all.len();
        let ranges: Vec<(f64, f64, f64)> = all.iter().map(|b| self.block_range(b, group)).collect();
        let sum = |v: &[f64]| v.iter().sum::<f64>();
        if n > 1 && ranges.iter().map(|r| r.0).sum::<f64>() > w {
            return None;
        }
        if n == 1 {
            return Some(vec![w.min(ranges[0].2.max(ranges[0].0))]);
        }
        let even = vec![w / n as f64; n];
        let tallest = |ws: &[f64]| all.iter().zip(ws).map(|(b, w)| self.block_high(b, group, *w)).fold(0.0, f64::max);
        let fits = even.iter().zip(&ranges).all(|(w, r)| *w >= r.0 && *w <= r.2);
        let mut ws: Vec<f64> = ranges.iter().map(|r| r.0).collect();
        let step = (w - sum(&ws)) / 20.0;
        for _ in 0..20 {
            let hs: Vec<f64> = all.iter().zip(&ws).map(|(b, w)| self.block_high(b, group, *w)).collect();
            let k = (0..n).max_by(|a, b| hs[*a].total_cmp(&hs[*b])).unwrap();
            let left = w - sum(&ws);
            if ws[k] + step > ranges[k].2 || self.block_high(all[k], group, (ws[k] + left).min(ranges[k].2)) >= hs[k] {
                break;
            }
            ws[k] += step;
        }
        // Sections beside each other are equally wide if that costs little: then their edges meet from row to row.
        let sections = all.iter().all(|b| matches!(b, Block::One(i) if self.items[*i].kind == Kind::Section)) && ranges.iter().map(|r| r.1).fold(0.0, f64::max) <= 1.8 * ranges.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
        if fits && tallest(&even) <= tallest(&ws) + if sections { 60.0 } else { 3.0 } {
            return Some(even);
        }
        for _ in 0..6 {
            let left = w - sum(&ws);
            let weights: Vec<f64> = (0..n).map(|k| if ws[k] < ranges[k].2 - 0.5 { ranges[k].1 } else { 0.0 }).collect();
            if left < 0.5 || sum(&weights) <= 0.0 {
                break;
            }
            (0..n).for_each(|k| ws[k] = (ws[k] + left * weights[k] / sum(&weights)).min(ranges[k].2));
        }
        Some(ws)
    }
    /// Four and more parts of one kind, such as the days of a week, stand in even columns: how many of the blocks from here on, their rows, and
    /// what stays empty.
    fn even(&self, all: &[Block], group: Option<usize>, w: f64) -> Option<(usize, Vec<Row>, f64)> {
        let tile = self.tile(group);
        let kind = |b: &Block| match b { Block::One(i) if self.items[*i].kind == Kind::Section && self.kids.get(i).is_some_and(|k| k.iter().any(|k| self.items[*k].kind == Kind::Box)) => Some(self.range(*i)), _ => None };
        // And so do four and more boxes, such as ten machines with a number each.
        let small = |b: &Block| match b { Block::One(i) if self.items[*i].kind == Kind::Box && snug::is_row(self.items[*i]) && !self.firm.contains(i) => Some(self.range(*i)), _ => None };
        let boxes: Vec<_> = all.iter().map_while(small).collect();
        let ranges: Vec<_> = if boxes.len() > 3 { boxes.clone() } else { all.iter().map_while(kind).collect() };
        let many = ranges.len();
        if many < 3 {
            return None;
        }
        let (least, best) = ranges.iter().fold((0.0f64, 0.0f64), |m, r| (m.0.max(r.0), m.1.max(r.1)));
        let cell = |c: usize| (w - tile * (c - 1) as f64) / c as f64;
        // As many as have room, and rather no hole in the last row. Three are never two and one below them.
        let c = (2..=many.min(7)).filter(|c| cell(*c) >= least.max(best * 0.8) && (many > 3 || *c == 3)).min_by_key(|c| ((c - many % c) % c, usize::MAX - c))?;
        if boxes.len() > 3 && ranges.iter().any(|r| r.2 < cell(c)) {
            return None;
        }
        let (cw, mut waste) = (cell(c), 0.0);
        let rows = all[..many].chunks(c).map(|row| {
            let hs: Vec<f64> = row.iter().map(|b| self.block_high(b, group, cw)).collect();
            let h = hs.iter().copied().fold(0.0, f64::max);
            waste += 0.45 * hs.iter().map(|o| (h - o) * cw).sum::<f64>() / w + (c - row.len()) as f64 * h / c as f64;
            Row { many: row.len(), h, how: How::Side(vec![cw; row.len()]), even: true }
        }).collect();
        Some((many, rows, waste))
    }
    /// Which blocks stand beside each other: the lowest board without holes, in the order they were written, and how much stays empty.
    /// `halves`: something high may also have several rows of other things beside it.
    fn rows(&self, all: &[Block], group: Option<usize>, w: f64, halves: bool) -> (Vec<Row>, f64) {
        let (n, tile) = (all.len(), self.tile(group));
        let lay = group.map_or("", |g| self.items[g].lay.as_str());
        let forced = match lay { "column" | "list" => Some(1), "row" => Some(n), _ => None };
        let plain = |b: &Block| match b { Block::One(i) => !matches!(self.items[*i].kind, Kind::Section | Kind::Table | Kind::Text) && is_frame(self.items[*i]) == matches!(&all[0], Block::One(o) if is_frame(self.items[*o])), _ => false };
        // Small things of one kind come in even rows, so that they line up from row to row.
        if forced.is_none() && n > 1 && all.iter().all(plain) {
            let most = all.iter().map(|b| self.block_range(b, group)).fold((0.0f64, 0.0f64), |m, r| (m.0.max(r.0), m.1.max(r.1)));
            let columns = (1..=n.min(6)).rev().find(|c| (w - tile * (*c - 1) as f64) / *c as f64 >= most.1.min(w)).unwrap_or(1);
            // Rather one column less than a last row with a single thing in it.
            let columns = (columns.saturating_sub(1).max(1)..=columns).rev().min_by_key(|c| if n % c == 0 { 0 } else { c - n % c }).unwrap_or(columns);
            let cell = ((w - tile * (columns - 1) as f64) / columns as f64).min(all.iter().map(|b| self.block_range(b, group).2).fold(f64::INFINITY, f64::min));
            return (all.chunks(columns).map(|row| Row { many: row.len(), even: false, how: How::Side(vec![cell; row.len()]), h: row.iter().map(|b| self.block_high(b, group, cell)).fold(0.0, f64::max) }).collect(), 0.0);
        }
        let most = forced.unwrap_or(if n > 40 { 3 } else { 4 });
        // Somebody has asked for one row. It is one if there is any room for it.
        if lay == "row" && n > 1 {
            if let Some(ws) = self.share_blocks(&all.iter().collect::<Vec<_>>(), group, w - tile * (n - 1) as f64) {
                let h = all.iter().zip(&ws).map(|(b, w)| self.block_high(b, group, *w)).fold(0.0, f64::max);
                return (vec![Row { many: n, h, how: How::Side(ws), even: false }], 0.0);
            }
        }
        let halves = halves && forced.is_none() && (3..=16).contains(&n);
        // The cheapest way to the end, from each block on: what it costs, the rows from here to the next choice, and what stays empty.
        let mut best: Vec<(f64, Vec<Row>, f64)> = (0..=n).map(|_| (0.0, vec![], 0.0)).collect();
        for from in (0..n).rev() {
            best[from].0 = f64::INFINITY;
            let starts = from == 0 || !matches!((&all[from - 1], &all[from]), (Block::One(a), Block::One(b)) if self.items[*a].kind == Kind::Section && self.items[*b].kind == Kind::Section);
            if let Some((many, rows, waste)) = if forced.is_none() && starts { self.even(&all[from..], group, w) } else { None } {
                best[from] = (self.rows_high(&rows, &all[from..], group) + TILE + waste * 0.9 + best[from + many].0, rows, waste);
                continue;
            }
            for many in 1..=most.min(n - from) {
                let row: Vec<&Block> = all[from..from + many].iter().collect();
                // Words between the things stand alone, and so does what has to fill the width.
                let words = |b: &&Block| matches!(b, Block::One(i) if self.items[*i].kind == Kind::Text && !is_heading(self.items[*i]));
                // And a large grid fills a row in any case.
                let grid = |b: &&Block| matches!(b, Block::Kin(k) if k.parts.len() > 6);
                if many > 1 && forced.is_none() && row.iter().any(|b| words(b) || grid(b)) {
                    break;
                }
                let Some(ws) = self.share_blocks(&row, group, w - tile * (many - 1) as f64) else { if many > 1 && forced.is_none() { break } else { continue } };
                let hs: Vec<f64> = row.iter().zip(&ws).map(|(b, w)| self.block_high(b, group, *w)).collect();
                let h = hs.iter().copied().fold(0.0, f64::max);
                // A hole beside a small thing is worse than one in a section.
                let weight = |b: &Block| match b { Block::One(i) if self.items[*i].kind != Kind::Section && self.items[*i].kind != Kind::Table => 1.7, Block::Notes(_) | Block::Part(..) | Block::Same(_) => 2.0, _ => 0.6 };
                let holes: f64 = hs.iter().zip(&ws).zip(&row).map(|((o, w), b)| (h - o) * w * weight(b) * if h > o * 2.0 && weight(b) > 1.5 { 1.6 } else { 1.0 }).sum::<f64>() / w + (1.0 - (ws.iter().sum::<f64>() + tile * (many - 1) as f64) / w).max(0.0) * h * 1.3;
                // Up to four that are compared belong beside each other.
                let apart = row.iter().zip(&ws).any(|(b, w)| matches!(b, Block::Kin(k) if k.parts.len() < 5 && self.kin_columns(k, *w).0 < k.parts.len()));
                let holes = holes + if apart { 0.3 * h } else { 0.0 };
                let cost = h + gap_above(&all[from]) + self.foot(&all[from..from + many]) + 0.9 * holes + best[from + many].0;
                if cost < best[from].0 - 0.01 {
                    best[from] = (cost, vec![Row { many, h, how: How::Side(ws), even: false }], holes);
                }
            }
            if halves {
                self.halves(all, from, group, w, &mut best);
            }
        }
        let (mut out, mut waste, mut at) = (vec![], 0.0, 0);
        while at < n {
            let b = std::mem::take(&mut best[at]);
            waste += b.2;
            at += b.1.iter().map(|r| r.many).sum::<usize>().max(1);
            out.extend(b.1);
        }
        (out, waste)
    }
    /// Only a note or a small round thing that says something about all of it.
    fn is_said(&self, b: &Block) -> bool {
        match b { Block::Notes(_) => true, Block::One(i) => self.items[*i].kind == Kind::Note || self.items[*i].kind == Kind::Box && (self.items[*i].shape == Shape::Pill || snug::is_title(self.items[0])), _ => false }
    }
    /// One high thing with several rows of what comes after it, or before it, at its side.
    fn halves(&self, all: &[Block], from: usize, group: Option<usize>, w: f64, best: &mut [(f64, Vec<Row>, f64)]) {
        const BETWEEN: f64 = 16.0;
        let n = all.len();
        let high = |b: &Block| {
            let wide = self.block_range(b, group).1.min(w);
            !matches!(b, Block::One(i) if !matches!(self.items[*i].kind, Kind::Section | Kind::Table)) && self.block_high(b, group, wide) > 190.0
        };
        let least = |b: &[Block]| b.iter().map(|b| self.block_range(b, group).0).fold(0.0, f64::max);
        let first = high(&all[from]);
        for to in from + 3..=n {
            // A few words before it go to the top of the other side.
            let here = &all[from..to];
            let said = here.iter().take_while(|b| self.is_said(b)).count();
            let picked = (!first && said > 0 && said + 2 < here.len() && high(&here[said])).then(|| ([here[said].clone()].to_vec(), here.iter().enumerate().filter(|(k, _)| *k != said).map(|(_, b)| b.clone()).collect::<Vec<_>>()));
            let ways = [first.then(|| (here[..1].to_vec(), here[1..].to_vec())), high(&all[to - 1]).then(|| (here[..here.len() - 1].to_vec(), here[here.len() - 1..].to_vec())), picked];
            for (a, b) in ways.into_iter().flatten() {
                let (la, lb, left) = (least(&a), least(&b), a.len());
                let one = if left == 1 { &a } else { &b };
                let most = self.block_range(&one[0], group).2;
                let mut seen: Vec<i64> = vec![];
                for part in [0.34, 0.42, 0.5, 0.58, 0.66] {
                    let mut wl = (w - BETWEEN) * part;
                    // What must not become wider leaves the rest to the others.
                    if left == 1 { wl = wl.min(most) } else { wl = wl.max(w - BETWEEN - most) }
                    let (wl, wr) = (wl.round(), w - BETWEEN - wl.round());
                    if wl < la || wr < lb || seen.contains(&(wl as i64)) {
                        continue;
                    }
                    seen.push(wl as i64);
                    let ((ra, ea), (rb, eb)) = (self.rows(&a, group, wl, false), self.rows(&b, group, wr, false));
                    let (ha, hb) = (self.rows_high(&ra, &a, group), self.rows_high(&rb, &b, group));
                    let h = ha.max(hb);
                    let holes = ((h - ha) * wl + (h - hb) * wr) / w * 1.0 + (ea * wl + eb * wr) / w;
                    let cost = h + gap_above(&all[from]) + 0.9 * holes + best[to].0;
                    if cost < best[from].0 - 0.01 {
                        best[from] = (cost, vec![Row { many: to - from, even: false, h, how: How::Split(wl, [a.clone(), b.clone()], ra, rb) }], holes);
                    }
                }
            }
        }
    }
    /// The sign of a box with something inside hangs below it, with two thin lines. Nothing touches them.
    fn foot(&self, row: &[Block]) -> f64 {
        let holds = |i: &usize| self.holds.contains(i);
        let low = |b: &Block| match b { Block::One(i) => holds(i), Block::Flow(r) => r[r.len() - 1].iter().any(holds), _ => false };
        if row.iter().any(low) { FOOT } else { 0.0 }
    }
    /// From one row, whose blocks begin at `from`, to the next one, which begins at `to`.
    fn gap_to(&self, all: &[Block], from: usize, to: usize, group: Option<usize>) -> f64 {
        gap_above(&all[to]) + self.foot(&all[from..to]) + self.air.get(&group).copied().unwrap_or(0.0)
    }
    fn rows_high(&self, rows: &[Row], all: &[Block], group: Option<usize>) -> f64 {
        let (mut h, mut from, mut at) = (0.0, 0, 0);
        for (n, r) in rows.iter().enumerate() {
            h += r.h + if n > 0 { self.gap_to(all, from, at, group) } else { 0.0 };
            (from, at) = (at, at + r.many);
        }
        h
    }
    fn tile(&self, group: Option<usize>) -> f64 {
        TILE + self.air.get(&group).copied().unwrap_or(0.0)
    }
    /// What arrows whose words had no free place need between two things, in either direction.
    fn room(&self, a: &[usize], b: &[usize], group: Option<usize>) -> f64 {
        self.tight.iter().filter(|(f, t, _)| { let (f, t) = (self.up_to(*f, group), self.up_to(*t, group)); let of = |e: Option<usize>, l: &[usize]| e.is_some_and(|e| l.contains(&e)); of(f, a) && of(t, b) || of(f, b) && of(t, a) }).map(|t| t.2).fold(0.0, f64::max)
    }
    /// Gives the blocks of these rows their places. `more` is what each row gets beyond its own height.
    fn put_rows(&self, all: &[Block], rows: &[Row], group: Option<usize>, (x0, y0, w0, more): (f64, f64, f64, f64)) {
        let (mut b, mut y) = (0, y0);
        for (n, row) in rows.iter().enumerate() {
            if n > 0 {
                y += self.gap_to(all, b - rows[n - 1].many, b, group);
            }
            match &row.how {
                How::Side(ws) => {
                    let mut x = 0.0f64;
                    for (m, w) in ws.iter().enumerate() {
                        let (from, to) = (x.round(), (x + w).round());
                        self.even.set(row.even);
                        self.block_put(&all[b + m], group, (x0 + from, y, to - from, row.h + more));
                        self.even.set(false);
                        x += w + self.tile(group);
                    }
                }
                How::Split(wl, [a, c], ra, rb) => {
                    self.put_rows(a, ra, group, (x0, y, *wl, 0.0));
                    self.put_rows(c, rb, group, (x0 + wl + 16.0, y, w0 - wl - 16.0, 0.0));
                }
            }
            b += row.many;
            y += row.h + more;
        }
    }

    /// Lays out what is in a section or on the board, and returns how high it is.
    fn group(&self, ids: &[usize], group: Option<usize>, w: f64, at: Option<(f64, f64, f64)>) -> f64 {
        // The title fills the width. A heading has what comes after it below it.
        let title = ids.first().copied().filter(|i| self.items[*i].size == Size::Xl && is_heading(self.items[*i]));
        let mut all: Vec<Block> = vec![];
        let ids = if title.is_some() { &ids[1..] } else { ids };
        for run in ids.chunk_by(|_, b| !is_heading(self.items[*b])) {
            if is_heading(self.items[run[0]]) { all.push(Block::Part(run[0], self.blocks(&run[1..], group))) } else { all.extend(self.blocks(run, group)) }
        }
        let list = group.is_some_and(|g| self.items[g].lay == "list");
        let (rows, waste) = if all.is_empty() { (vec![], 0.0) } else { self.rows(&all, group, w, self.items.len() <= 300) };
        let head = title.map_or(0.0, |i| self.high(i, w) + if all.is_empty() { 0.0 } else { self.under(i) });
        let own = head + if list { rows.iter().map(|r| r.h).sum::<f64>() + (self.tile(group) - TILE) * (rows.len().max(1) - 1) as f64 } else { self.rows_high(&rows, &all, group) };
        // The sign of an inside in the last row keeps away from the frame of the part, too.
        let last = rows.last().map_or(0, |r| r.many);
        let own = own + if group.is_some() && self.foot(&all[all.len() - last..]) > 0.0 { 7.0 } else { 0.0 };
        *self.waste.borrow_mut() = waste;
        let Some((x0, y0, room)) = at else { return own };
        if let Some(i) = title {
            self.put(i, x0, y0, w, self.high(i, w));
        }
        if list {
            let mut y = y0 + head;
            for (b, r) in all.iter().zip(&rows) {
                // A round thing between the lines keeps its own width.
                let w = match &r.how { How::Side(ws) => ws[0].round(), How::Split(..) => w };
                self.block_put(b, group, (x0, y, w, r.h));
                y += r.h + self.tile(group) - TILE;
            }
            return own;
        }
        // Room that is left over makes each row a little higher.
        let more = ((room - own) / rows.len().max(1) as f64).clamp(0.0, 14.0);
        self.put_rows(&all, &rows, group, (x0, y0 + head, w, more));
        own
    }
    /// The width at which all of it can be shown the largest, and how high it is then.
    fn best_width(&self, tops: &[usize]) -> (f64, f64) {
        let mut best = (f64::NEG_INFINITY, 0.0, 0.0);
        let (heads, others): (Vec<usize>, Vec<usize>) = tops.iter().copied().partition(|k| is_heading(self.items[*k]));
        let blocks = self.blocks(&others, None);
        let least = blocks.iter().map(|b| self.block_range(b, None).0).chain(heads.iter().map(|k| self.range(*k).0)).fold(0.0, f64::max);
        if FOR_PHONE.get() {
            let w = PHONE.max(least);
            return (w, self.group(tops, None, w, None));
        }
        // On a large board each width costs time, and a little more or less of it makes no difference any more.
        let widths: &[f64] = if self.items.len() > 300 { &[1080.0, 1560.0, 2100.0, 2500.0] } else { &[300.0, 380.0, 460.0, 560.0, 660.0, 760.0, 860.0, 960.0, 1080.0, 1200.0, 1360.0, 1560.0, 1800.0, 2100.0, 2500.0] };
        for w in widths.iter().copied() {
            if w < least && w < 2500.0 {
                continue;
            }
            let w = f64::max(w, least);
            let h = self.group(tops, None, w, None);
            let holes = *self.waste.borrow() / h.max(1.0);
            // A board that goes on below is easier to read than one that is too wide.
            let zoom = (WINDOW.0 / (w + 70.0)).min((WINDOW.1 / (h + 70.0)).powf(0.8));
            // Several things together have about the shape of a screen. One line of steps may be as high as it wants.
            let shape = if blocks.len() > 1 { (1.2 * h / w).ln().max((w / h / 1.75).ln()).max(0.0) } else { 0.0 };
            // Larger than usual is no better, and then the rounder shape wins.
            let worth = zoom.min(1.15) - 0.00004 * (w * h).sqrt() - if h > w * 2.2 { 0.05 } else { 0.0 } - 0.6 * holes - 0.3 * shape;
            if worth > best.0 + 0.004 {
                best = (worth, w, h);
            }
        }
        (best.1, best.2)
    }
    fn under(&self, heading: usize) -> f64 {
        if self.items[heading].size == Size::Xl { 18.0 } else { 9.0 }
    }
}

fn gap_above(b: &Block) -> f64 {
    if matches!(b, Block::Part(..)) { PART } else { TILE }
}

/// Things that nobody has placed by hand get their places. `board` is one level, `stay` are those a person holds or has just moved, and
/// `hints` what an agent said about where something stands. Returns whether anything was laid out.
pub fn lay(board: &mut Board, stay: &HashSet<String>, hints: &[(String, Dir, String)], corner: Option<(f64, f64)>) -> bool {
    let mut room = Room::default();
    let before = board.clone();
    if !lay_with(board, stay, hints, corner, &room) {
        return false;
    }
    if !board.arrows().any(|a| a.snug && !a.text.trim().is_empty()) {
        return true;
    }
    // Words of arrows that have no free place get one: first a wider gap where their arrow is, then more air all around it. On a very large
    // board a few tries have to do.
    let rounds = if board.items.len() > 400 { 4 } else { ROUNDS };
    let homes = before.homes();
    let around = |i: &String| { let mut out = vec![]; let mut p = homes.get(i); while let Some(h) = p { out.push(Some(h.clone())); p = homes.get(h); } out.push(None); out };
    let worth = |c: &crate::label::Crowd| c.stuck.len() * 1000 + c.crossed.len();
    let mut best = (crate::route::routes_and_crowded(board).1, board.clone());
    let mut crowd = best.0.clone();
    for round in 0..rounds {
        // On the line of another arrow they can still be read, so there a little more room is all that is tried.
        if worth(&best.0) == 0 || best.0.stuck.is_empty() && round > 4 {
            break;
        }
        for id in if crowd.stuck.is_empty() { &crowd.crossed } else { &crowd.stuck } {
            let Some((Some(f), Some(t))) = before.get(id).map(|a| (a.from.clone(), a.to.clone())) else { continue };
            if round > 1 && !crowd.stuck.is_empty() {
                let common = around(&f).into_iter().find(|g| around(&t).contains(g)).unwrap_or(None);
                *room.air.entry(common).or_insert(0.0) += 10.0;
            }
            *room.pairs.entry((f, t)).or_insert(0.0) += 14.0;
        }
        let mut now = before.clone();
        lay_with(&mut now, stay, hints, corner, &room);
        crowd = crate::route::routes_and_crowded(&now).1;
        if worth(&crowd) < worth(&best.0) {
            best = (crowd.clone(), now);
        }
    }
    *board = best.1;
    true
}
/// So often the layout tries to make room for words.
const ROUNDS: usize = 14;
/// What was not wide enough the last time, by the ids of what an arrow joins, and by group.
#[derive(Default)]
struct Room {
    pairs: BTreeMap<(String, String), f64>,
    air: BTreeMap<Option<String>, f64>,
}
fn lay_with(board: &mut Board, stay: &HashSet<String>, hints: &[(String, Dir, String)], corner: Option<(f64, f64)>, room: &Room) -> bool {
    let all: Vec<Item> = board.solids().filter(|i| i.kind != Kind::Pen || i.exact).cloned().collect();
    // One that is not shown takes no room.
    for i in board.items.values_mut().filter(|i| hidden(i)) {
        (i.w, i.h) = (0.0, 0.0);
    }
    let all: Vec<Item> = all.into_iter().filter(|i| !hidden(i)).collect();
    let fixed = |i: &Item| i.by_hand || stay.contains(&i.id) || i.exact && i.kind != Kind::Drawing;
    if all.is_empty() {
        return false;
    }
    let mut order: Vec<Item> = all;
    // A column that has become too narrow for what is in it, such as the bars of a difference, takes what it needs. Others keep the shares they have.
    for t in order.iter_mut().filter(|i| i.snug && i.kind == Kind::Table && !crate::chart::is(i) && !fixed(i)) {
        let (need, have) = (crate::table::usual(t), t.cols.iter().sum::<f64>().max(1.0));
        let all: f64 = need.iter().sum();
        if t.cols.len() != need.len() || t.cols.iter().zip(&need).any(|(c, n)| c / have * all < n * 0.85) {
            t.cols = need;
        }
    }
    order.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
    for (id, way, other) in hints {
        // The lines of a card stay together in the order they were written in.
        let (Some(a), Some(_)) = (order.iter().position(|i| i.id == *id && !is_line(i)), order.iter().position(|i| i.id == *other)) else { continue };
        let one = order.remove(a);
        let b = order.iter().position(|i| i.id == *other).unwrap();
        order.insert(if matches!(way, Dir::Left | Dir::Above) { b } else { b + 1 }, one);
    }
    // A title begins the board.
    order.sort_by_key(|i| !(i.kind == Kind::Text && i.size == Size::Xl && i.snug));
    let at: HashMap<&str, usize> = order.iter().enumerate().map(|(k, i)| (i.id.as_str(), k)).collect();
    let homes = board.homes();
    let parent: Vec<Option<usize>> = order.iter().map(|i| homes.get(&i.id).and_then(|p| at.get(p.as_str()).copied())).collect();
    let mut kids: HashMap<usize, Vec<usize>> = HashMap::new();
    parent.iter().enumerate().for_each(|(k, p)| if let Some(p) = p { kids.entry(*p).or_default().push(k) });
    let mut firm: HashSet<usize> = HashSet::new();
    for (k, _) in order.iter().enumerate().filter(|(_, i)| fixed(i)) {
        let mut up = parent[k];
        while let Some(p) = up {
            firm.insert(p);
            up = parent[p];
        }
        if order[k].kind == Kind::Section { firm.insert(k); }
    }
    let edges = {
        let mut a: Vec<&Item> = board.arrows().collect();
        a.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
        a.iter().filter_map(|a| Some((*at.get(a.from.as_deref()?)?, *at.get(a.to.as_deref()?)?, if a.text.trim().is_empty() { 0.0 } else { snug::pill(&a.text).0 }))).collect()
    };
    let mut l = Lay { items: order.iter().collect(), kids, edges, parent, firm, high: Default::default(), range: Default::default(), out: Default::default(), waste: Default::default(), blocks_high: Default::default(), looks: Default::default(), even: Default::default(), ran: Default::default(), down: HashSet::new(), holds: HashSet::new(), tight: vec![], air: HashMap::new() };
    l.holds = order.iter().enumerate().filter(|(_, i)| board.inner.contains_key(&i.id)).map(|(k, _)| k).collect();
    l.tight = room.pairs.iter().filter_map(|((f, t), r)| Some((*at.get(f.as_str())?, *at.get(t.as_str())?, *r))).collect();
    l.air = room.air.iter().filter_map(|(g, a)| Some((match g { Some(g) => Some(*at.get(g.as_str())?), None => None }, *a))).collect();
    let tops: Vec<usize> = (0..order.len()).filter(|k| l.parent[*k].is_none() && !fixed(&order[*k])).collect();
    if tops.is_empty() {
        return false;
    }
    let was = Rect::around(&tops.iter().map(|k| look::outer(&order[*k])).collect::<Vec<_>>()).unwrap();
    let walls: Vec<Rect> = order.iter().enumerate().filter(|(k, i)| l.parent[*k].is_none() && fixed(i)).map(|(_, i)| look::outer(i)).collect();
    let mut origin = (was.x, was.y);
    for _ in 0..2 {
        let (w, h) = l.best_width(&tops);
        let (mut x, mut y) = corner.unwrap_or((was.x, was.y));
        if walls.iter().any(|r| r.touches(&Rect::new(x, y, w, h).grow(20.0))) {
            let all = Rect::around(&walls).unwrap();
            (x, y) = (all.x, all.bottom() + 40.0);
        }
        l.out.borrow_mut().clear();
        l.ran.borrow_mut().clear();
        l.group(&tops, None, w, Some((x.round(), y.round(), h)));
        origin = (x.round(), y.round());
        // Steps in parts beside each other run the same way: down, if one of them has no room to run across.
        let ran = l.ran.borrow().clone();
        let mixed: HashSet<_> = ran.iter().filter(|(k, across)| !**across && ran.iter().any(|(o, a)| *a && l.family(o.0) == l.family(k.0))).map(|(k, _)| l.family(k.0)).collect();
        if mixed.is_empty() {
            break;
        }
        l.down = mixed;
        [&l.high].iter().for_each(|c| c.borrow_mut().clear());
        l.blocks_high.borrow_mut().clear();
        l.range.borrow_mut().clear();
    }
    // On whole points, and edges that were common stay so.
    let snap = |k: usize, r: &Rect| if order[k].exact || l.firm.contains(&k) { *r } else { Rect::new(r.x.round(), r.y.round(), (r.x + r.w).round() - r.x.round(), (r.y + r.h).round() - r.y.round()) };
    board.items.values_mut().filter(|i| hidden(i)).for_each(|i| (i.x, i.y) = origin);
    let places: BTreeMap<usize, Rect> = l.out.borrow().iter().map(|(k, r)| (*k, snap(*k, r))).collect();
    let firm = l.firm.clone();
    let ids: Vec<String> = order.iter().map(|i| i.id.clone()).collect();
    let parents = l.parent.clone();
    drop(l);
    for (k, r) in places {
        let old = order[k].rect();
        // What a person has arranged in a section moves along with it.
        if firm.contains(&k) {
            let inside = (0..ids.len()).filter(|i| { let mut p = parents[*i]; while let Some(q) = p { if q == k { return true } p = parents[q]; } false });
            for i in inside {
                board.shift(&ids[i], r.x - old.x, r.y - old.y);
            }
        }
        let i = board.items.get_mut(&ids[k]).unwrap();
        if i.kind == Kind::Table && !crate::chart::is(i) && !i.cols.is_empty() {
            i.cols = order[k].cols.clone();
            let k = r.w / i.cols.iter().sum::<f64>().max(1.0);
            i.cols.iter_mut().for_each(|c| *c = (*c * k * 100.0).round() / 100.0);
        }
        (i.x, i.y, i.w, i.h) = (r.x, r.y, r.w, r.h);
    }
    true
}

// Numbers and colours

/// The order a question gives its ways their colours in.
const WAYS: [&str; 5] = ["orange", "blue", "green", "violet", "teal"];

/// What is in each section and on the board itself, in the order it was written, and which leads to which there.
struct Groups<'a>(HashMap<Option<&'a str>, Group<'a>>);
type Group<'a> = (Vec<&'a Item>, Vec<(usize, usize)>);
impl<'a> Groups<'a> {
    fn new(board: &'a Board, homes: &'a HashMap<String, String>) -> Self {
        let mut all: HashMap<Option<&str>, Group> = HashMap::new();
        for i in board.solids() {
            all.entry(homes.get(&i.id).map(String::as_str)).or_default().0.push(i);
        }
        let mut at: HashMap<&str, (Option<&str>, usize)> = HashMap::new();
        for (g, (items, _)) in &mut all {
            items.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
            at.extend(items.iter().enumerate().map(|(k, i)| (i.id.as_str(), (*g, k))));
        }
        let mut arrows: Vec<&Item> = board.arrows().collect();
        arrows.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
        for a in arrows {
            let (Some(f), Some(t)) = (a.from.as_deref().and_then(|e| at.get(e)), a.to.as_deref().and_then(|e| at.get(e))) else { continue };
            if f.0 == t.0 && f.1 != t.1 {
                all.get_mut(&f.0).unwrap().1.push((f.1, t.1));
            }
        }
        Groups(all)
    }
    fn of(&self, group: Option<&str>) -> Group<'a> {
        self.0.get(&group).cloned().unwrap_or_default()
    }
}
/// How far each thing is from a beginning, on the longest way. Ways back do not count.
fn depths(n: usize, ways: &[(usize, usize)]) -> Vec<usize> {
    let mut deep = vec![0; n];
    let mut on = vec![0u8; n];
    fn go(k: usize, ways: &[(usize, usize)], deep: &mut Vec<usize>, on: &mut Vec<u8>, left: &mut usize) {
        if *left == 0 { return }
        *left -= 1;
        on[k] = 1;
        for (_, b) in ways.iter().filter(|w| w.0 == k) {
            if on[*b] != 1 && deep[*b] < deep[k] + 1 {
                deep[*b] = deep[k] + 1;
                go(*b, ways, deep, on, left);
            }
        }
        on[k] = 2;
    }
    // A tangle has more ways than anybody can count.
    let mut left = 20_000;
    let begins: Vec<usize> = (0..n).filter(|k| !ways.iter().any(|w| w.1 == *k)).collect();
    for k in begins {
        go(k, ways, &mut deep, &mut on, &mut left);
    }
    // Where all of it goes round, it begins with what was written first.
    for k in 0..n {
        if on[k] == 0 { go(k, ways, &mut deep, &mut on, &mut left); }
    }
    deep
}
/// Steps that follow each other, one line of them, each with something to say.
fn steps<'a>(groups: &Groups<'a>, group: Option<&str>) -> Vec<&'a Item> {
    let (all, ways) = groups.of(group);
    if ways.len() < 2 || all.len() > 60 {
        return vec![];
    }
    let row = |k: usize| snug::is_row(all[k]) && all[k].kind == Kind::Box && all[k].icon.is_empty() && all[k].meaning.is_none() && all[k].style != Style::Bare;
    let deep = depths(all.len(), &ways);
    // Back from the farthest one, always to the one just before.
    let Some(mut at) = (0..all.len()).filter(|k| ways.iter().any(|w| w.1 == *k)).max_by(|a, b| deep[*a].cmp(&deep[*b]).then(b.cmp(a))) else { return vec![] };
    let mut spine = vec![at];
    while let Some(w) = ways.iter().find(|w| w.1 == at && deep[w.0] + 1 == deep[at]) {
        at = w.0;
        spine.insert(0, at);
    }
    let boxes: Vec<usize> = spine.iter().copied().filter(|k| row(*k)).collect();
    let says = |k: usize| all[k].text.contains('\n') || !all[k].facts.is_empty() || !all[k].tag.is_empty();
    let full = boxes.iter().filter(|k| says(**k)).count();
    if group.is_some() {
        // In a section all of it is one line of steps, or there are none.
        let others = (0..all.len()).any(|k| all[k].kind != Kind::Text && all[k].kind != Kind::Note && !boxes.contains(&k));
        let line = boxes.windows(2).all(|p| ways.contains(&(p[0], p[1]))) && ways.len() == boxes.len() - usize::from(!boxes.is_empty());
        return if boxes.len() >= 3 && !others && line { boxes.into_iter().map(|k| all[k]).collect() } else { vec![] };
    }
    // Several ways on from one of them, and it is a plan of something and no line of steps.
    let forks = boxes.iter().filter(|k| ways.iter().filter(|w| w.0 == **k && row(w.1)).count() > 1).count();
    if full < 3 || full * 10 < boxes.len() * 6 || forks > 0 { vec![] } else { boxes.into_iter().filter(|k| says(*k)).map(|k| all[k]).collect() }
}
/// Somebody has numbered them already.
fn is_numbered(i: &Item) -> bool {
    let first = i.text.trim_start().split(' ').next().unwrap_or("").trim_end_matches(['.', ':', ')']);
    first.chars().any(|c| c.is_ascii_digit()) && first.len() < 4
}

/// Headings with nothing below them: the next thing in the same part is a heading, too, or there is none. `without` is on its way out.
pub fn empty_headings(board: &Board, without: &[String]) -> Vec<String> {
    let homes = board.homes();
    let within = Groups::new(board, &homes);
    let mut out = vec![];
    for (items, _) in within.0.values() {
        let items: Vec<&&Item> = items.iter().filter(|i| !without.contains(&i.id)).collect();
        out.extend(items.iter().enumerate().filter(|(k, i)| i.snug && i.size == Size::L && is_heading(i) && items.get(k + 1).is_none_or(|n| is_heading(n))).map(|(_, i)| i.id.clone()));
    }
    out.sort();
    out
}
/// The numbers of steps and lists as they should be now: for those that do not have the right one.
pub fn numbers(board: &Board) -> Vec<(String, String)> {
    let mut want: HashMap<&str, String> = HashMap::new();
    let parents = board.homes();
    let within = Groups::new(board, &parents);
    let number = |all: Vec<&Item>| if all.iter().any(|i| is_numbered(i)) { vec![] } else { all.iter().enumerate().map(|(k, i)| (i.id.clone(), (k + 1).to_string())).collect::<Vec<_>>() };
    let mut found: Vec<(String, String)> = number(steps(&within, None));
    // Notes after each other are the lines of one card. On the board itself they bring the card along.
    let mut groups: Vec<Option<&str>> = vec![None];
    groups.extend(board.items.values().filter(|i| i.kind == Kind::Section && i.snug).map(|i| Some(i.id.as_str())));
    for g in groups {
        let all = within.of(g).0;
        for run in all.chunk_by(|a, b| is_line(a) && is_line(b)).filter(|r| is_line(r[0])) {
            found.extend(run.iter().enumerate().map(|(k, i)| (i.id.clone(), format!("{}/{}{}", k + 1, run.len(), if g.is_none() { "/1" } else { "" }))));
        }
    }
    for s in board.items.values().filter(|i| i.kind == Kind::Section && i.snug) {
        if s.lay == "list" {
            let mut all: Vec<&Item> = within.of(Some(&s.id)).0.into_iter().filter(|i| i.kind == Kind::Box && i.snug && i.style == Style::Bare).collect();
            all.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.z.cmp(&b.z)));
            let n = all.len();
            all.iter().enumerate().for_each(|(k, i)| { want.insert(&i.id, format!("{}/{n}", k + 1)); });
        } else {
            found.extend(number(steps(&within, Some(&s.id))));
        }
    }
    for (id, no) in &found {
        want.insert(id, no.clone());
    }
    // `Heat, higher is better` over a table, or as the name of its part, counts for the table.
    let mut tables: Vec<&Item> = board.solids().filter(|i| i.kind == Kind::Table && i.snug && i.style == Style::Fill && crate::wise::aim(i.text.split('\n').next().unwrap_or("")) == 0).collect();
    tables.sort_by(|a, b| a.id.cmp(&b.id));
    for t in tables {
        let part = parents.get(&t.id);
        let above = board.solids().filter(|i| is_heading(i) && parents.get(&i.id) == part && (i.z, &i.id) < (t.z, &t.id)).max_by_key(|i| (i.z, &i.id));
        let mut said = above.map_or(0, |i| crate::wise::aim(&i.text));
        let mut up = part;
        while let Some(p) = up.filter(|_| said == 0) {
            said = crate::wise::aim(&board.items[p].text);
            up = parents.get(p);
        }
        if said != 0 { want.insert(&t.id, if said > 0 { "1" } else { "2" }.into()); }
    }
    // A heading with nothing below it is not shown, unless a person has put it there or it is all there is.
    let empty = empty_headings(board, &[]);
    if board.solids().any(|i| !is_heading(i)) {
        for h in empty.iter().filter(|h| !board.items[*h].by_hand && !board.arrows().any(|a| a.from.as_ref() == Some(h) || a.to.as_ref() == Some(h))) {
            want.insert(h, "0".into());
        }
    }
    board.items.values().filter(|i| i.snug && (matches!(i.kind, Kind::Box | Kind::Note | Kind::Table) || i.kind == Kind::Text && i.size == Size::L)).filter_map(|i| {
        let no = want.get(i.id.as_str()).cloned().unwrap_or_default();
        (no != i.no).then(|| (i.id.clone(), no))
    }).collect()
}

/// What new things wear on a compact board, before they get their places: the ways from a question have a colour each, and it goes
/// through to the end. Boxes in a section with a colour get a little of it.
pub fn dress(board: &mut Board, new: &HashSet<String>) {
    // What is still laid out the old way on this level comes along.
    let pieces: HashSet<String> = board.pieces.keys().cloned().collect();
    for i in board.items.values_mut().filter(|i| !i.exact && !pieces.contains(&i.id)) {
        i.snug = i.uses("snug");
    }
    let ids: Vec<String> = board.items.keys().cloned().collect();
    let parents = board.homes();
    for id in &ids {
        let Some(p) = parents.get(id).and_then(|p| board.get(p)).cloned() else { continue };
        let i = board.items.get_mut(id).unwrap();
        if p.lay == "list" && i.kind == Kind::Box && i.snug && matches!(i.shape, Shape::Rounded | Shape::Rectangle) && new.contains(id) {
            i.style = Style::Bare;
        }
        if i.kind == Kind::Text && new.contains(id) && i.align.is_none() && i.size == Size::M {
            i.align = Some(Align::Center);
        }
    }
    named_frames(board, new, &parents);
    first_title(board, new, &parents);
    timelines(board, new, &parents);
    // Notes in a row become the lines of one card. A single one stays as it is, and may be loud.
    let sections: Vec<String> = ids.iter().filter(|i| board.items[*i].kind == Kind::Section).cloned().collect();
    let run_ids: Vec<Vec<Vec<String>>> = {
        let within = Groups::new(board, &parents);
        let joined: HashSet<&str> = board.arrows().flat_map(|a| [a.from.as_deref(), a.to.as_deref()]).flatten().collect();
        sections.iter().map(|i| Some(i.as_str())).chain([None]).map(|g| {
            let all = within.of(g).0;
            let free = |i: &Item| i.kind == Kind::Note && i.snug && !i.by_hand && matches!(i.style, Style::Outline | Style::Bare) && !joined.contains(i.id.as_str());
            all.chunk_by(|a, b| free(a) && free(b)).flat_map(|r| {
                // Three ideas look the same: if an arrow leads to one of them, all of them are boxes.
                let near = |i: &Item, by: i64| all.iter().position(|o| o.id == i.id).and_then(|k| usize::try_from(k as i64 + by).ok()).and_then(|k| all.get(k)).is_some_and(|o| o.kind == Kind::Note && o.meaning.is_some() && o.meaning == i.meaning && joined.contains(o.id.as_str()));
                let kind = |i: &Item| i.meaning.is_some() && (near(r[0], -1) && r.iter().take_while(|o| o.meaning == r[0].meaning).any(|o| o.id == i.id) || near(r[r.len() - 1], 1) && r.iter().rev().take_while(|o| o.meaning == r[r.len() - 1].meaning).any(|o| o.id == i.id));
                r.chunk_by(|a, b| kind(a) == kind(b)).filter(|r| !kind(r[0])).map(<[&Item]>::to_vec).collect::<Vec<_>>()
            }).filter(|r| r.len() > 1 && r.iter().any(|i| new.contains(&i.id))).map(|r| r.iter().map(|i| i.id.clone()).collect()).collect()
        }).collect()
    };
    for id in run_ids.into_iter().flatten().flatten() {
        board.items.get_mut(&id).unwrap().style = Style::Bare;
    }
    // A single one in a part looks like those in the parts beside it that are of the same kind.
    let alone: Vec<String> = {
        let mut parts: Vec<&Item> = sections.iter().map(|s| &board.items[s]).filter(|s| s.snug).collect();
        parts.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
        let mut inside: HashMap<&str, Vec<&Item>> = HashMap::new();
        board.solids().filter_map(|i| Some((parents.get(&i.id)?, i))).for_each(|(p, i)| inside.entry(p).or_default().push(i));
        inside.values_mut().for_each(|l| l.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id))));
        let mut out = vec![];
        for level in parts.iter().map(|p| parents.get(&p.id)).collect::<HashSet<_>>() {
            let here: Vec<&&Item> = parts.iter().filter(|p| parents.get(&p.id) == level).collect();
            let of = |p: &Item| inside.get(p.id.as_str()).cloned().unwrap_or_default();
            let names: Vec<Vec<String>> = here.iter().map(|p| kin::keys(p, &of(p))).collect();
            for (from, many) in kin::runs(&names) {
                let all: Vec<&Item> = here[from..from + many].iter().flat_map(|p| of(p)).collect();
                if all.iter().any(|i| is_line(i)) {
                    out.extend(all.iter().filter(|i| i.kind == Kind::Note && i.snug && !i.by_hand && i.style == Style::Outline && new.contains(&i.id) && !board.arrows().any(|a| a.from.as_ref() == Some(&i.id) || a.to.as_ref() == Some(&i.id))).map(|i| i.id.clone()));
                }
            }
        }
        out
    };
    for id in alone {
        board.items.get_mut(&id).unwrap().style = Style::Bare;
    }
    hues(board, &parents);
}
/// Nothing is grey only because nobody named a colour. The ways from a question, the parts of a board, steps and the layers of a plan
/// have a colour each, and what is in a part has a little of it.
fn hues(board: &mut Board, parents: &HashMap<String, String>) {
    board.items.values_mut().for_each(|i| i.hue.clear());
    let worn = |i: &Item| if i.color != "ink" { i.color.clone() } else { i.hue.clone() };
    let plain = |i: &Item| i.snug && i.color == "ink" && i.fill.is_empty();
    // Where somebody has given some of them a colour the others get one of those that are left.
    let left = |all: &[&'static str], used: &[&Item]| { let l: Vec<&'static str> = all.iter().copied().filter(|c| !used.iter().any(|i| i.color == *c || i.hue == *c)).collect(); if l.is_empty() { all.to_vec() } else { l } };
    let mut arrows: Vec<Item> = board.arrows().filter(|a| a.snug).cloned().collect();
    arrows.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
    let asks = |i: &Item| i.shape == Shape::Diamond || i.text.split('\n').next().unwrap_or("").trim().ends_with('?');
    let mut questions: Vec<&Item> = board.solids().filter(|i| i.kind != Kind::Section && asks(i)).collect();
    questions.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
    let questions: Vec<String> = questions.iter().map(|i| i.id.clone()).collect();
    for q in &questions {
        let ways: Vec<String> = arrows.iter().filter(|a| a.from.as_ref() == Some(q)).filter_map(|a| a.to.clone()).filter(|t| board.get(t).is_some()).collect();
        if ways.len() < 2 {
            continue;
        }
        let mut used: Vec<String> = ways.iter().map(|t| worn(&board.items[t])).collect();
        for to in ways {
            if plain(&board.items[&to]) && board.items[&to].hue.is_empty() {
                let c = WAYS.iter().find(|c| !used.iter().any(|u| u == *c)).unwrap_or(&WAYS[0]).to_string();
                used.push(c.clone());
                board.items.get_mut(&to).unwrap().hue = c;
            }
        }
    }
    // An arrow has the colour of the way it belongs to: that of what it leads to when a question sends it there, and later that of where it comes from.
    let asked: HashSet<String> = arrows.iter().filter(|a| a.from.as_ref().and_then(|f| board.get(f)).is_some_and(asks)).map(|a| a.id.clone()).collect();
    let colored: HashSet<String> = arrows.iter().filter(|a| asked.contains(&a.id)).filter_map(|a| a.to.clone()).collect();
    for a in arrows.iter().filter(|a| a.color == "ink") {
        let from = a.from.as_ref().filter(|_| !asked.contains(&a.id)).filter(|f| colored.contains(*f));
        let end = if asked.contains(&a.id) { a.to.as_ref() } else { from };
        if let Some(c) = end.and_then(|e| board.get(e)).map(worn) {
            board.items.get_mut(&a.id).unwrap().hue = c;
        }
    }
    // Parts of the board. What is said about the board as a whole stays quiet: notes, words and tables.
    let mut give: Vec<(String, &str)> = vec![];
    {
        let mut parts: Vec<&Item> = board.solids().filter(|i| i.kind == Kind::Section && i.snug && !parents.contains_key(&i.id)).collect();
        parts.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
        if parts.len() > 1 && parts.iter().all(|i| i.hue.is_empty()) {
            // A list has colours of its own, and a part with nothing but a table or questions in it stays quiet.
            let of = |i: &Item| i.kind == Kind::Box || i.kind == Kind::Note && (i.icon == "check" || i.meaning.is_none());
            let mut held: HashSet<&str> = parents.iter().filter(|(k, _)| of(&board.items[*k])).map(|(_, p)| p.as_str()).collect();
            // Steps have a colour each, whatever is in them.
            held.extend(arrows.iter().flat_map(|a| [a.from.as_deref(), a.to.as_deref()]).flatten());
            let full = parts.iter().filter(|s| s.lay != "list" && plain(s) && held.contains(s.id.as_str()));
            let colors = left(&PARTS, &parts);
            give.extend(full.enumerate().map(|(k, i)| (i.id.clone(), colors[k % colors.len()])));
        }
    }
    for (id, c) in give {
        board.items.get_mut(&id).unwrap().hue = c.into();
    }
    // Steps, and the layers of a plan.
    let give: Vec<(String, &str)> = {
        let within = Groups::new(board, parents);
        let (all, ways) = within.of(None);
        let line = steps(&within, None);
        let boxes: Vec<usize> = (0..all.len()).filter(|k| all[*k].kind == Kind::Box && all[*k].shape != Shape::Frame && ways.iter().any(|w| w.0 == *k || w.1 == *k)).collect();
        let these: Vec<&Item> = boxes.iter().map(|k| all[*k]).collect();
        let empty = |all: &[&Item]| all.iter().all(|i| i.hue.is_empty());
        let parts: Vec<&Item> = all.iter().copied().filter(|i| i.kind == Kind::Section).collect();
        let colors = left(&STEPS, &all.iter().copied().filter(|i| i.kind == Kind::Section || i.kind == Kind::Box && i.color != "ink").collect::<Vec<_>>());
        if !line.is_empty() {
            if empty(&line) { line.iter().filter(|i| plain(i)).enumerate().map(|(k, i)| (i.id.clone(), colors[k % colors.len()])).collect() } else { vec![] }
        } else if (boxes.len() > 2 || !boxes.is_empty() && parts.iter().any(|p| !p.hue.is_empty())) && empty(&these) {
            let deep = depths(all.len(), &ways);
            if deep.iter().max().is_some_and(|d| *d > 1) { boxes.iter().filter(|k| plain(all[**k])).map(|k| (all[*k].id.clone(), colors[deep[*k] % colors.len()])).collect() } else { vec![] }
        } else { vec![] }
    };
    for (id, c) in give {
        board.items.get_mut(&id).unwrap().hue = c.into();
    }
    // Steps in a part have one each, too, if it is the only part with steps. Where several have some, the parts are what one compares.
    {
        let within = Groups::new(board, parents);
        let lines: Vec<Vec<&Item>> = board.items.values().filter(|s| s.kind == Kind::Section && s.snug && s.color == "ink").map(|s| steps(&within, Some(&s.id))).filter(|l| !l.is_empty()).collect();
        if let [line] = &lines[..] {
            let give: Vec<(String, &str)> = line.iter().filter(|i| plain(i) && i.hue.is_empty()).enumerate().map(|(k, i)| (i.id.clone(), STEPS[k % STEPS.len()])).collect();
            for (id, c) in give {
                board.items.get_mut(&id).unwrap().hue = c.into();
            }
        }
    }
    // From the outside in, so that a part in a part has it too.
    let mut inner: Vec<&String> = parents.keys().collect();
    inner.sort_by(|a, b| { let size = |i: &String| board.items[i].w * board.items[i].h; size(b).total_cmp(&size(a)).then_with(|| a.cmp(b)) });
    for id in inner.into_iter().cloned().collect::<Vec<_>>() {
        let c = board.get(&parents[&id]).filter(|p| p.snug).map(worn).unwrap_or_default();
        let i = board.items.get_mut(&id).unwrap();
        if !c.is_empty() && plain(i) && i.hue.is_empty() && i.kind == Kind::Box && i.style == Style::Outline {
            i.hue = c;
        }
    }
}
const PARTS: [&str; 6] = ["blue", "violet", "green", "orange", "teal", "yellow"];
const STEPS: [&str; 6] = ["teal", "blue", "violet", "green", "orange", "yellow"];

/// `Mill [40 people, since 1920]` as the first line, with other things after it and no arrow to it, is what the board is about: its title.
fn first_title(board: &mut Board, new: &HashSet<String>, parents: &HashMap<String, String>) {
    if board.solids().any(|i| snug::is_title(i) || !new.contains(&i.id)) {
        return;
    }
    let Some(id) = ({
        let all = Groups::new(board, parents).of(None).0;
        let bare = |i: &Item| i.kind == Kind::Box && i.shape == Shape::Rounded && i.style == Style::Outline && i.color == "ink" && i.icon.is_empty() && i.meaning.is_none() && i.snug && !i.exact;
        let says = |i: &Item| bare(i) && (!i.tag.is_empty() || !i.facts.is_empty() || i.text.contains('\n'));
        let joined = |i: &Item| board.arrows().any(|a| a.from.as_ref() == Some(&i.id) || a.to.as_ref() == Some(&i.id));
        // One of several that look the same is no title.
        let alone = all.iter().filter(|i| i.kind == Kind::Box && !joined(i)).count() == 1;
        all.first().filter(|i| !joined(i) && all.len() > 3 && (says(i) && !(says(all[1]) && !joined(all[1])) || bare(i) && alone && i.text.split(' ').count() > 2) && board.inner.get(&i.id).is_none()).map(|i| i.id.clone())
    }) else { return };
    let i = board.items.get_mut(&id).unwrap();
    let (first, rest) = i.text.split_once('\n').unwrap_or((&i.text, ""));
    let quiet: Vec<String> = [rest.replace('\n', " ")].into_iter().chain(i.tag.split(", ").map(str::to_string)).filter(|w| !w.is_empty()).collect();
    let text = if quiet.is_empty() { first.to_string() } else { format!("{first}\n{}", quiet.join(" \u{b7} ")) };
    let gone = Item::new(&id, Kind::Text);
    *i = Item { text, size: Size::Xl, facts: std::mem::take(&mut i.facts), z: i.z, by: i.by.clone(), snug: true, x: i.x, y: i.y, w: i.w, h: i.h, inside: i.inside.clone(), ..gone };
}
/// The picture of an inside begins with the name of its box and what stands below it, if the inside has no headline of its own.
pub fn head(board: &mut Board, of: &Item) {
    let Some(all) = board.bounds().filter(|_| of.snug && !board.solids().any(snug::is_title)) else { return };
    let (first, rest) = of.text.split_once('\n').unwrap_or((&of.text, ""));
    let quiet: Vec<String> = [rest.replace('\n', " ")].into_iter().chain(of.tag.split(", ").map(str::to_string)).filter(|w| !w.is_empty()).collect();
    let text = if quiet.is_empty() { first.to_string() } else { format!("{first}\n{}", quiet.join(" \u{b7} ")) };
    if first.is_empty() { return }
    let mut i = Item { text, size: Size::Xl, facts: of.facts.clone(), snug: true, w: all.w.max(420.0), ..Item::new("headline", Kind::Text) };
    i.h = look::height_for(&i).ceil();
    (i.x, i.y) = (all.x, all.y - i.h - 18.0);
    board.items.insert(i.id.clone(), i);
}
/// Lines that each begin with a time are one list, in their order.
fn timelines(board: &mut Board, new: &HashSet<String>, parents: &HashMap<String, String>) {
    let time = |t: &str| { let w = t.split([' ', '\n']).next().unwrap_or("").trim_end_matches(':'); w.split_once([':', '.']).is_some_and(|(h, m)| (1..3).contains(&h.len()) && m.len() == 2 && h.parse::<u32>().is_ok_and(|h| h < 25) && m.parse::<u32>().is_ok_and(|m| m < 60)) };
    let mut found = vec![];
    for s in board.items.values().filter(|s| s.kind == Kind::Section && s.snug && s.lay.is_empty() && new.contains(&s.id)) {
        let kids: Vec<&Item> = parents.iter().filter(|(_, p)| **p == s.id).filter_map(|(k, _)| board.get(k)).filter(|k| k.kind != Kind::Note).collect();
        let joined = board.arrows().any(|a| kids.iter().any(|k| a.from.as_ref() == Some(&k.id) || a.to.as_ref() == Some(&k.id)));
        if kids.len() > 2 && !joined && kids.iter().all(|k| k.kind == Kind::Box && time(&k.text)) {
            found.push((s.id.clone(), kids.iter().map(|k| k.id.clone()).collect::<Vec<_>>()));
        }
    }
    for (s, kids) in found {
        board.items.get_mut(&s).unwrap().lay = "list".into();
        kids.iter().for_each(|k| board.items.get_mut(k).unwrap().style = Style::Bare);
    }
}

/// `Frame 1`, `New picture`: what goes in or comes out of a line of steps is drawn as a small picture.
fn named_frames(board: &mut Board, new: &HashSet<String>, parents: &HashMap<String, String>) {
    const WHAT: [&str; 7] = ["frame", "image", "picture", "photo", "video", "scan", "screenshot"];
    let ends: Vec<String> = {
        let (all, ways) = Groups::new(board, parents).of(None);
        let is = |i: &Item| {
            let name = i.text.split('\n').next().unwrap_or("").to_lowercase();
            let words: Vec<&str> = name.split_whitespace().collect();
            i.kind == Kind::Box && i.shape == Shape::Rounded && new.contains(&i.id) && i.facts.is_empty() && i.tag.is_empty() && !i.exact && words.len() <= 3 && words.iter().any(|w| WHAT.contains(&w.trim_end_matches('s')))
        };
        (0..all.len()).filter(|k| is(all[*k]) && ways.iter().any(|w| w.0 == *k || w.1 == *k) && !(ways.iter().any(|w| w.0 == *k) && ways.iter().any(|w| w.1 == *k))).map(|k| all[k].id.clone()).collect()
    };
    for id in ends {
        let i = board.items.get_mut(&id).unwrap();
        i.shape = Shape::Frame;
        if i.icon.is_empty() {
            i.icon = "image".into();
        }
    }
}

/// What somebody pasted at a place is laid out by itself, with its middle there, and stays.
pub fn settle_at(before: &Board, after: &mut Board, at: (f64, f64)) {
    let tree = after.tree();
    for level in after.levels() {
        if level.as_deref().and_then(|l| after.get(l)).is_some_and(|l| l.kind == Kind::Drawing) {
            continue;
        }
        let mut now = after.level(&tree, level.as_deref());
        now.items.retain(|id, _| before.get(id).is_none());
        let ids: HashSet<String> = now.items.keys().cloned().collect();
        if ids.is_empty() || now.items.values().any(|i| i.by_hand) {
            continue;
        }
        dress(&mut now, &ids);
        numbers(&now).into_iter().for_each(|(id, no)| now.items.get_mut(&id).unwrap().no = no);
        if !lay(&mut now, &HashSet::new(), &[], Some((0.0, 0.0))) {
            continue;
        }
        let r = now.bounds().unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let solids: Vec<String> = now.solids().map(|i| i.id.clone()).collect();
        for id in solids {
            now.shift(&id, (at.0 - r.cx()).round(), (at.1 - r.cy()).round());
            now.items.get_mut(&id).unwrap().by_hand = true;
        }
        for (id, item) in now.items {
            let old = after.items[&id].clone();
            for (field, v) in old.difference(&item).1 {
                let _ = after.items.get_mut(&id).unwrap().set(&field, &v);
            }
        }
    }
}

/// The boxes in a part wear what a list wears, or what boxes wear if it is none.
pub fn as_list(board: &mut Board, section: &str) {
    let Some(list) = board.get(section).filter(|s| s.kind == Kind::Section).map(|s| s.lay == "list") else { return };
    let inside: Vec<String> = board.homes().into_iter().filter(|(_, s)| s == section).map(|(i, _)| i).collect();
    for id in inside {
        let i = board.items.get_mut(&id).unwrap();
        if i.kind == Kind::Box && i.snug && matches!(i.style, Style::Bare | Style::Outline) && matches!(i.shape, Shape::Rounded | Shape::Rectangle) {
            i.style = if list { Style::Bare } else { Style::Outline };
        }
    }
}

/// Lays out what has changed on a compact board, each level by itself. `all_of`: levels that are laid out anyway.
pub fn settle(before: &Board, after: &mut Board, stay: &HashSet<String>, hints: &[(String, Dir, String)], again: &HashSet<String>, all_of: &HashSet<crate::inside::Level>) {
    let new: HashSet<String> = after.items.keys().filter(|i| before.get(i).is_none() || again.contains(*i)).cloned().collect();
    let tree = after.tree();
    let old = before.tree();
    let counts = after.counts(&tree);
    for level in after.levels() {
        if level.as_deref().and_then(|l| after.get(l)).is_some_and(|l| l.kind == Kind::Drawing) {
            continue;
        }
        let flat = after.level(&tree, level.as_deref());
        let was = before.level(&old, level.as_deref());
        if !all_of.contains(&level) && was.items == flat.items {
            continue;
        }
        let mut now = flat.clone();
        now.inner = counts.iter().filter(|(id, _)| now.items.contains_key(*id)).map(|(id, n)| (id.clone(), *n)).collect();
        // A part that becomes a list has lines in it, and boxes again when it is none any more.
        let list = |b: &Board, s: &str| b.get(s).is_some_and(|s| s.lay == "list");
        let turned: Vec<String> = now.items.values().filter(|s| s.kind == Kind::Section && before.get(&s.id).is_some() && list(before, &s.id) != list(after, &s.id)).map(|s| s.id.clone()).collect();
        turned.iter().for_each(|s| as_list(&mut now, s));
        dress(&mut now, &new);
        for (id, no) in numbers(&now) {
            now.items.get_mut(&id).unwrap().no = no;
        }
        // A board that is there already keeps its corner.
        let free = |b: &Board| { let homes = b.homes(); Rect::around(&b.solids().filter(|i| !i.by_hand && !stay.contains(&i.id) && !homes.contains_key(&i.id)).map(look::outer).collect::<Vec<_>>()) };
        let corner = free(&was).map(|r| (r.x, r.y));
        lay(&mut now, stay, hints, corner);
        for (id, no) in numbers(&now) {
            now.items.get_mut(&id).unwrap().no = no;
        }
        for (id, item) in now.items {
            let Some(real) = after.items.get_mut(&id) else { continue };
            for (field, v) in flat.items[&id].difference(&item).1 {
                let _ = real.set(&field, &v);
            }
        }
    }
    let _ = (WIDE, look());
}
