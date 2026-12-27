//! Where everything in a chart goes: give it a chart and a size, get marks and words as plain numbers. It knows no colours, only
//! names for them, and it is the same in every look: letters are as wide as in the look where they are widest. A label that does
//! not fit is left out. It is never cut, and never on top of another one or of a line.
//! `web/src/plot.ts` does the same; a test keeps the two equal (`web/tests/chart-cases.json`).

use crate::check::crosses;
use crate::chart::{Chart, Row, full, say, ticks};
use crate::look::{Role, font_size, look};
use crate::model::{Font, Item, Kind, Rect, Style};
use crate::rich;
#[cfg(test)]
use serde_json::{Value, json};

/// Something drawn. What the numbers in `at` are depends on what it is:
/// `bar` x, y, w, h and the side that is round (0 none, 1 top, 2 right, 3 bottom, 4 left, 5 all of a large one, 6 all) · `chip` x, y, size · `dash` and
/// `line` points · `wash` a closed shape · `dot` x, y, r · `arc` x, y, outer and inner radius, from and to in turns, whether it is
/// alone · `rule` and `goal` two points · `arrow` x, y, size, and the way it points (0 up, 1 right, 2 down).
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub what: &'static str,
    /// `one`, `rest`, `s0` to `s5`, `up`, `down`, `hurts`, or a colour as it stands in braces.
    pub ink: String,
    pub at: Vec<f64>,
    /// The row and the series it stands for, -1 for none.
    pub row: i32,
    pub series: i32,
}
/// Some words. `y` is their middle, and `x` their beginning, middle or end (`side` 0, 0.5 or 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub side: f64,
    pub size: f64,
    pub role: Role,
    pub bold: bool,
    /// `text`, `soft`, or `on ` with the ink they stand on.
    pub ink: String,
    /// How wide they are at most.
    pub w: f64,
}
impl Label {
    pub fn rect(&self) -> Rect {
        let h = self.size * if self.role == Role::Heading { 1.3 } else { 1.12 };
        Rect::new(self.x - self.w * self.side, self.y - h / 2.0, self.w, h)
    }
}
/// How a number becomes a place, for whoever pulls a mark: along x or not, where zero is, how far one is, and in which steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub across: bool,
    pub zero: f64,
    pub per: f64,
    pub step: f64,
    /// Where the first row begins, and how much room each has, along the other side. Nothing for places in a field.
    pub from: f64,
    pub slot: f64,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Plan {
    pub marks: Vec<Mark>,
    pub labels: Vec<Label>,
    pub scale: Option<Scale>,
}
impl Plan {
    /// As a list of plain numbers, for the page to compare with.
    #[cfg(test)]
    pub fn table(&self) -> Value {
        let n = |v: f64| { let r = (v.abs() * 100.0).round() / 100.0; if v < 0.0 && r > 0.0 { -r } else { r } };
        json!({
            "marks": self.marks.iter().map(|m| json!([m.what, m.ink, m.row, m.series, m.at.iter().map(|v| n(*v)).collect::<Vec<_>>()])).collect::<Vec<_>>(),
            "labels": self.labels.iter().map(|l| json!([l.text, n(l.x), n(l.y), l.side, n(l.size), l.role, l.bold, l.ink, n(l.w)])).collect::<Vec<_>>(),
            "scale": self.scale.map(|s| json!([s.across, n(s.zero), n(s.per * 1000.0), n(s.step * 1000.0), n(s.from), n(s.slot)])),
        })
    }
}

/// How wide some words are in the look where they are widest.
pub fn wide(text: &str, size: f64, role: Role, bold: bool, font: Font) -> f64 {
    let one = |l: &str| {
        let (f, scale) = crate::paint::paint(l).face(font, role, bold);
        text.chars().map(|c| f.letter(c)).sum::<f64>() * size * scale
    };
    one("day").max(one("notebook"))
}

struct Axis {
    lo: f64,
    hi: f64,
    step: f64,
}
/// Round steps from the lowest to the highest, about `count` of them.
fn axis(min: f64, max: f64, count: f64, whole: bool) -> Axis {
    let span = if max > min { max - min } else { 1.0 };
    let (raw, mut p) = (span / count, 1.0);
    while p * 10.0 <= raw {
        p *= 10.0;
    }
    while p > raw {
        p /= 10.0;
    }
    let mut step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|k| k * p).find(|s| *s >= raw).unwrap_or(10.0 * p);
    if whole && step < 1.0 {
        step = 1.0;
    }
    let (lo, hi) = ((min / step + 1e-9).floor() * step, (max / step - 1e-9).ceil() * step);
    Axis { lo, hi: if hi > lo { hi } else { lo + step }, step }
}
impl Axis {
    fn ticks(&self) -> Vec<f64> {
        let from = (self.lo / self.step).round();
        (0..=((self.hi - self.lo) / self.step).round() as i32).map(|k| (from + k as f64) * self.step).collect()
    }
}
/// Round steps for somebody who pulls a mark: each a few points of the screen.
fn pull(a: &Axis, per: f64, whole: bool) -> f64 {
    axis(0.0, a.hi - a.lo, ((a.hi - a.lo) * per / 4.0).max(1.0), whole).step
}
/// Whether numbers are so close to each other, and so far from zero, that a line would look flat above zero.
pub fn far(min: f64, max: f64) -> bool {
    (min > 0.0 && max - min < 0.3 * max || max < 0.0 && max - min < -0.3 * min) && max > min
}

/// The most series and parts that have a colour of their own.
pub const MOST: usize = 6;

struct Pen<'a> {
    c: &'a Chart,
    w: f64,
    h: f64,
    /// How high the name is, with everything else below it.
    top: f64,
    /// Letters and distances, compared with a table of the usual size.
    s: f64,
    font: Font,
    out: Plan,
}

impl Pen<'_> {
    fn mark(&mut self, what: &'static str, ink: &str, at: Vec<f64>, row: i32, series: i32) {
        self.out.marks.push(Mark { what, ink: ink.into(), at, row, series });
    }
    fn label(&self, text: &str, x: f64, y: f64, side: f64, size: f64, bold: bool) -> Label {
        let size = size * self.s;
        Label { text: text.into(), x, y, side, size, role: Role::Words, bold, ink: if bold { "text" } else { "soft" }.into(), w: wide(text, size, Role::Words, bold, self.font) }
    }
    /// Whether there is room for some words: inside of the chart, and beside all others.
    fn free(&self, l: &Label) -> bool {
        let r = l.rect();
        !l.text.is_empty() && r.x >= -0.05 && r.y >= self.top - 0.05 && r.right() <= self.w + 0.05 && r.bottom() <= self.h + 0.05 && self.out.labels.iter().all(|o| !o.rect().touches(&Rect::new(r.x - 2.0, r.y, r.w + 4.0, r.h)))
    }
    fn put(&mut self, l: Label) -> bool {
        let free = self.free(&l);
        if free {
            self.out.labels.push(l);
        }
        free
    }
    /// The colour of a series, or of a mark that has one of its own.
    fn ink(&self, row: Option<&Row>, k: usize) -> String {
        let many = self.c.series.len() > 1;
        let own = row.and_then(|r| r.tints[k].clone().or(r.tint.clone().filter(|_| !many))).filter(|t| t != "aim").or_else(|| self.c.series[k].tint.clone().filter(|t| t != "aim"));
        if let Some(t) = own {
            return t;
        }
        if many {
            return if k < MOST { format!("s{k}") } else { "rest".into() };
        }
        if !self.c.aimed() || row.is_none_or(Row::aim) { "one".into() } else { "rest".into() }
    }
    /// Which colour is which series, below the name. Says where that ends.
    fn key(&mut self, line: bool) -> f64 {
        let s = self.s;
        let mut all: Vec<(String, String)> = (0..self.c.series.len().min(MOST)).map(|k| (self.ink(None, k), self.c.series[k].name.clone())).collect();
        if self.c.series.len() > MOST {
            all.push(("rest".into(), if self.c.series.len() == MOST + 1 { self.c.series[MOST].name.clone() } else { "Other".into() }));
        }
        if self.c.series.len() < 2 || all.iter().all(|a| a.1.is_empty()) {
            return self.top;
        }
        let (mut x, mut row, mut found) = (0.0, 0, vec![]);
        for (ink, name) in all.into_iter().filter(|a| !a.1.is_empty()) {
            let long = wide(&name, 13.5 * s, Role::Words, false, self.font);
            if x > 0.0 && x + 20.0 * s + long > self.w {
                (x, row) = (0.0, row + 1);
            }
            found.push((ink, name, x, row));
            x += 40.0 * s + long;
        }
        // In a very low chart the marks matter more than their names.
        let high = 22.0 * s * (row + 1) as f64;
        if self.h - self.top - high < 104.0 * s {
            return self.top;
        }
        for (ink, name, x, row) in found {
            let y = self.top + (14.0 + 22.0 * row as f64) * s;
            let l = self.label(&name, x + 20.0 * s, y, 0.0, 13.5, false);
            if self.put(l) {
                let (what, at) = if line { ("dash", vec![x, y, x + 14.0 * s, y]) } else { ("chip", vec![x, y - 6.0 * s, 12.0 * s]) };
                self.mark(what, &ink, at, -1, -1);
            }
        }
        self.top + high
    }
    /// The names of rows below their places, on several lines if that helps, or only some of them. Returns how many lines, and for
    /// each row which.
    fn names(&self, left: f64, slot: f64) -> (usize, Vec<Vec<String>>) {
        let (n, size) = (self.c.rows.len(), 12.5 * self.s);
        let broken: Vec<Vec<String>> = self.c.rows.iter().map(|r| self.broken(&r.name, slot - 8.0 * self.s, 12.5, false, if self.h - self.top > 170.0 * self.s { 3 } else { 1 })).collect();
        let there = self.c.rows.iter().filter(|r| !r.name.is_empty()).count();
        if broken.iter().filter(|b| !b.is_empty()).count() * 3 >= there * 2 {
            return (broken.iter().map(Vec::len).max().unwrap_or(1).max(1), broken);
        }
        let long: Vec<f64> = self.c.rows.iter().map(|r| wide(&r.name, size, Role::Words, false, self.font)).collect();
        // Every second, third ... name, always with the last one.
        for every in 2..=n {
            let mut end = f64::NEG_INFINITY;
            let fits = (0..n).filter(|k| (n - 1 - k) % every == 0 && !self.c.rows[*k].name.is_empty()).all(|k| {
                let w = long[k];
                let x = (left + (k as f64 + 0.5) * slot - w / 2.0).min(self.w - w).max(0.0);
                let ok = x >= end + 10.0 * self.s && w <= self.w;
                end = x + w;
                ok
            });
            if fits {
                return (1, (0..n).map(|k| if (n - 1 - k) % every == 0 && !self.c.rows[k].name.is_empty() { vec![self.c.rows[k].name.clone()] } else { vec![] }).collect());
            }
        }
        (1, vec![vec![]; n])
    }
    /// Words on at most `most` lines, or nothing if they do not fit. No word is cut.
    fn broken(&self, text: &str, room: f64, size: f64, bold: bool, most: usize) -> Vec<String> {
        let mut lines: Vec<String> = vec![];
        for word in text.split(' ').filter(|w| !w.is_empty()) {
            let long = |t: &str| wide(t, size * self.s, Role::Words, bold, self.font);
            if long(word) > room {
                return vec![];
            }
            match lines.last_mut().filter(|l| long(&format!("{l} {word}")) <= room) {
                Some(l) => {
                    l.push(' ');
                    l.push_str(word);
                }
                None => lines.push(word.into()),
            }
        }
        if lines.len() > most { vec![] } else { lines }
    }
    fn below(&mut self, names: &[Vec<String>], left: f64, slot: f64, base: f64) {
        for (k, lines) in names.iter().enumerate() {
            for (n, t) in lines.iter().enumerate() {
                let mut l = self.label(t, left + (k as f64 + 0.5) * slot, base + (14.5 + 15.0 * n as f64) * self.s, 0.5, 12.5, false);
                l.x = l.x.min(self.w - l.w / 2.0).max(l.w / 2.0);
                self.put(l);
            }
        }
    }
    /// The line of a goal, with gaps where words stand.
    fn goal_line(&mut self, a: (f64, f64), b: (f64, f64)) {
        let flat = a.1 == b.1;
        let mut gaps: Vec<(f64, f64)> = self.out.labels.iter().map(|l| l.rect().grow(1.5)).filter(|r| if flat { r.y < a.1 && r.bottom() > a.1 } else { r.x < a.0 && r.right() > a.0 }).map(|r| if flat { (r.x, r.right()) } else { (r.y, r.bottom()) }).collect();
        gaps.sort_by(|p, q| p.0.total_cmp(&q.0));
        let (mut from, to) = if flat { (a.0, b.0) } else { (a.1, b.1) };
        for (lo, hi) in gaps.into_iter().chain([(to, to)]) {
            if lo.min(to) - from > 3.0 {
                let end = lo.min(to);
                self.mark("goal", "soft", if flat { vec![from, a.1, end, a.1] } else { vec![a.0, from, a.0, end] }, -1, -1);
            }
            from = from.max(hi);
        }
    }
    /// The same quiet lines and numbers for everything that stands on an axis to the left.
    fn rules(&mut self, axis: &Axis, left: f64, y: impl Fn(f64) -> f64) {
        let all = axis.ticks();
        for (v, t) in all.iter().zip(ticks(&all, axis.step, &self.c.format)) {
            self.mark("rule", "", vec![left, y(*v), self.w, y(*v)], -1, -1);
            let l = self.label(&t, left - 9.0 * self.s, y(*v), 1.0, 12.5, false);
            self.put(l);
        }
    }
    fn gutter(&self, axis: &Axis) -> f64 {
        ticks(&axis.ticks(), axis.step, &self.c.format).iter().map(|t| wide(t, 12.5 * self.s, Role::Words, false, self.font)).fold(0.0, f64::max) + 9.0 * self.s
    }

    /// Columns, side by side or on top of each other, steps of a waterfall, and lines: everything with its names below.
    fn upright(&mut self, beside: bool) {
        let (s, kind, rows) = (self.s, self.c.kind, &self.c.rows);
        let (n, many) = (rows.len().max(1), self.c.series.len());
        let (line, stacked, steps) = (kind == Style::Line, kind == Style::Stacked, kind == Style::Waterfall);
        // Numbers stand over the marks. Below a name they need a little more room than below the key.
        let top = self.key(line);
        let top = top + if top > self.top { 21.0 } else { 26.0 } * s;
        // From where to where each mark goes.
        let mut spans: Vec<Vec<Option<(f64, f64)>>> = vec![];
        let mut now = 0.0;
        for r in rows {
            let (mut up, mut down) = (0.0, 0.0);
            spans.push(r.values.iter().map(|v| {
                let v = (*v)?;
                if steps {
                    let from = if r.total { 0.0 } else { now };
                    now = from + v;
                    Some((from, now))
                } else if stacked {
                    let to = if v < 0.0 { &mut down } else { &mut up };
                    *to += v;
                    Some((*to - v, *to))
                } else {
                    Some((0.0, v))
                }
            }).collect());
        }
        let all = || spans.iter().flatten().flatten().flat_map(|a| [a.0, a.1]);
        let ends = || spans.iter().flatten().flatten().map(|a| a.1);
        let goal = self.c.goal.as_ref().map(|g| g.0);
        let (mut min, mut max) = if line { (ends().fold(f64::INFINITY, f64::min), ends().fold(f64::NEG_INFINITY, f64::max)) } else { (all().fold(0.0, f64::min), all().fold(0.0, f64::max)) };
        if !min.is_finite() {
            (min, max) = (0.0, 0.0);
        }
        if let Some(g) = goal {
            (min, max) = (min.min(g), max.max(g));
        }
        let lifted = line && far(min, max);
        if !lifted {
            (min, max) = (min.min(0.0), max.max(0.0));
        }
        let whole = self.c.format.decimals == 0;
        // Room to the right for the name of the goal, if it finds none in the chart.
        let name = self.c.goal.as_ref().map(|g| self.label(&g.1, 0.0, 0.0, 0.0, 13.5, true)).filter(|l| l.w < self.w * 0.45);
        let right = self.w - name.as_ref().filter(|_| beside).map_or(0.0, |l| l.w + 8.0 * s);
        // The dot at the end of a line stays inside, however many rows there are.
        let right = if line { right - (7.0 * s - (right - 40.0 * s) / n as f64 / 2.0).max(0.0) } else { right };
        // Numbers stand on the marks if there is room for all of them. Then no axis is needed.
        let thick = |slot: f64| if many > 1 && !stacked { (20.0 * s * (slot / (90.0 * s)).clamp(1.0, 1.8)).min(slot * 0.7 / many as f64) } else { (30.0 * s * (slot / (80.0 * s)).clamp(1.0, 1.8)).min(slot * 0.72) };
        let told = !line && !stacked && {
            let slot = right / n as f64;
            let room = if many > 1 { thick(slot) + 2.0 - 3.0 * s } else { slot - 4.0 * s };
            rows.iter().flat_map(|r| &r.said).all(|t| wide(t, 13.5 * s, Role::Words, true, self.font) <= room)
        };
        let less = told && min < 0.0;
        let (mut base, mut left, mut lines) = (self.h - 26.0 * s, 0.0, vec![]);
        let mut a = axis(min, max, 3.0, whole);
        for _ in 0..2 {
            let low = base - if less { 16.0 * s } else { 0.0 };
            // Without an axis nobody sees the steps, and small ones leave less room empty.
            a = axis(min, max, if told { 10.0 } else { ((low - top) / (55.0 * s)).clamp(2.0, 8.0) }, whole);
            left = if told { 0.0 } else { self.gutter(&a) };
            let (count, found) = self.names(left, (right - left) / n as f64);
            base = self.h - (26.0 + 15.0 * (count - 1) as f64) * s;
            lines = found;
        }
        let low = base - if less { 16.0 * s } else { 0.0 };
        let slot = (right - left) / n as f64;
        let per = (low - top).max(1.0) / (a.hi - a.lo);
        let y = |v: f64| low - (v - a.lo) * per;
        self.out.scale = Some(Scale { across: false, zero: y(0.0), per: -per, step: pull(&a, per, whole), from: left, slot });
        if told {
            self.mark("rule", "", vec![0.0, y(0.0), right, y(0.0)], -1, -1);
        } else {
            self.rules(&a, left, y);
            if a.lo < 0.0 && a.hi > 0.0 {
                self.mark("rule", "", vec![left, y(0.0), self.w, y(0.0)], -1, -1);
            }
        }
        let first = self.out.marks.len();
        let mid = |k: usize| left + (k as f64 + 0.5) * slot;
        if line {
            self.lines(&mid, &y, lifted);
        } else {
            let t = thick(slot);
            let between = (t * 0.1).min(2.0);
            let across = if many > 1 && !stacked { many as f64 * t + (many - 1) as f64 * between } else { t };
            let mut lifts = vec![];
            let mut was: Option<(f64, f64)> = None;
            for (n, r) in rows.iter().enumerate() {
                let (tops, lows) = (spans[n].iter().rposition(|v| v.is_some_and(|v| v.1 > v.0)), spans[n].iter().rposition(|v| v.is_some_and(|v| v.1 < v.0)));
                for (k, span) in spans[n].iter().enumerate() {
                    let Some((from, to)) = *span else { continue };
                    let x = mid(n) - across / 2.0 + if many > 1 && !stacked { k as f64 * (t + between) } else { 0.0 };
                    let (hi, lo) = (y(from.max(to)), y(from.min(to)));
                    let ink = if steps { self.step_ink(r, to < from) } else { self.ink(Some(r), k) };
                    // A thin gap between two that lie on each other. What is "Other" looks like one.
                    let gap = if stacked && from != 0.0 && k <= MOST { ((lo - hi) * 0.5).min(2.0) } else { 0.0 };
                    let side = if stacked && Some(k) != if to < from { lows } else { tops } { 0.0 } else if steps && !r.total { 6.0 } else if to < from { 3.0 } else { 1.0 };
                    let (top, high) = if to < from { (hi + gap, lo - hi - gap) } else { (hi, lo - hi - gap) };
                    if let Some((x0, y0)) = was.filter(|_| steps) {
                        self.mark("rule", "", vec![x0, y0, x, y0], -1, -1);
                    }
                    was = Some((x + t, y(to)));
                    self.mark("bar", &ink, vec![x, top, t, high, side], n as i32, k as i32);
                    if !stacked && (told || r.aim()) {
                        let down = to < 0.0 || to < from && from <= 0.0;
                        lifts.push(self.label(&r.said[k], x + t / 2.0, if down { lo + 11.5 * s } else { hi - 11.5 * s }, 0.5, 13.5, true));
                    }
                }
                if stacked && spans[n].iter().any(Option::is_some) {
                    let hi = spans[n].iter().flatten().map(|v| v.1).fold(0.0, f64::max);
                    let sum = r.values.iter().flatten().sum();
                    for t in [full(sum, &self.c.format), say(sum, &self.c.format)] {
                        let l = self.label(&t, mid(n), y(hi) - 11.5 * s, 0.5, 13.5, true);
                        if l.w <= slot - 2.0 && self.put(l) {
                            break;
                        }
                    }
                }
            }
            for l in lifts {
                let r = l.rect();
                if told || self.out.marks.iter().all(|m| m.what != "bar" || !Rect::new(m.at[0], m.at[1], m.at[2], m.at[3]).touches(&r)) {
                    self.put(l);
                }
            }
        }
        self.below(&lines, left, slot, base);
        let (Some(g), Some(name)) = (goal, name) else {
            if let Some(g) = goal {
                self.goal_line((left, y(g)), (right, y(g)));
            }
            return;
        };
        let at = y(g);
        if beside {
            self.put(Label { x: right + 8.0 * s, y: at, ..name });
        } else {
            let clear = |l: &Label, marks: &[Mark]| {
                let r = l.rect().grow(1.5);
                marks.iter().all(|m| match m.what {
                    "bar" => !Rect::new(m.at[0], m.at[1], m.at[2], m.at[3]).touches(&r),
                    "dot" => !Rect::new(m.at[0], m.at[1], 0.0, 0.0).grow(m.at[2] + 1.0).touches(&r),
                    "line" => m.at.chunks(2).zip(m.at.chunks(2).skip(1)).all(|(a, b)| !crosses((a[0], a[1]), (b[0], b[1]), r)),
                    _ => true,
                })
            };
            let mut found = false;
            for (x, side, y) in [(left + 6.0 * s, 0.0, at - 11.5 * s), (right - 2.0 * s, 1.0, at - 11.5 * s), (left + 6.0 * s, 0.0, at + 11.5 * s), (right - 2.0 * s, 1.0, at + 11.5 * s)] {
                let l = Label { x, y, side, ..name.clone() };
                if clear(&l, &self.out.marks[first..]) && self.put(l) {
                    found = true;
                    break;
                }
            }
            if !found {
                // There is no room for it in the chart, so it stands beside it.
                self.out = Plan::default();
                return self.upright(true);
            }
        }
        self.goal_line((left, at), (right, at));
    }
    fn step_ink(&self, r: &Row, down: bool) -> String {
        let own = r.tints[0].clone().or(r.tint.clone()).filter(|t| t != "aim");
        own.unwrap_or(if r.total { "one" } else if down { "down" } else { "up" }.into())
    }
    fn lines(&mut self, mid: &dyn Fn(usize) -> f64, y: &dyn Fn(f64) -> f64, lifted: bool) {
        let (s, rows, many) = (self.s, &self.c.rows, self.c.series.len());
        let mut ends = vec![];
        // The first series lies on top.
        for k in (0..many).rev() {
            let ink = if many > 1 || self.c.series[k].tint.is_some() { self.ink(None, k) } else { "one".into() };
            let mut part: Vec<(usize, f64, f64)> = vec![];
            for n in 0..=rows.len() {
                if let Some(v) = rows.get(n).and_then(|r| r.values[k]) {
                    part.push((n, mid(n), y(v)));
                    continue;
                }
                let run = std::mem::take(&mut part);
                let (Some(a), Some(b)) = (run.first(), run.last()) else { continue };
                if run.len() == 1 {
                    // One alone between two gaps would not be seen as a line.
                    self.mark("dot", &ink, vec![a.1, a.2, 4.0 * s], a.0 as i32, k as i32);
                    continue;
                }
                let points: Vec<f64> = run.iter().flat_map(|p| [p.1, p.2]).collect();
                if many == 1 && !lifted {
                    self.mark("wash", &ink, [&points[..], &[b.1, y(0.0), a.1, y(0.0)]].concat(), -1, k as i32);
                }
                self.mark("line", &ink, points, -1, k as i32);
            }
            let last = rows.iter().rposition(|r| r.values[k].is_some());
            for (n, r) in rows.iter().enumerate().filter(|(n, r)| k < MOST && (Some(*n) == last || r.aim())) {
                if let Some(v) = r.values[k] {
                    self.mark("dot", &ink, vec![mid(n), y(v), 5.5 * s], n as i32, k as i32);
                    ends.push((n, k, mid(n), y(v)));
                }
            }
        }
        // The highest one first, so that it gets the place above it.
        ends.sort_by(|a, b| (a.0, a.3).partial_cmp(&(b.0, b.3)).unwrap().then(a.1.cmp(&b.1)));
        for (n, k, x, at) in ends {
            for (dx, dy, side) in [(0.0, -16.5, 0.5), (0.0, 16.5, 0.5), (11.0, 0.0, 0.0)] {
                let l = self.label(&rows[n].said[k], x + dx * s, at + dy * s, side, 13.5, true);
                let r = l.rect().grow(1.0);
                let clear = self.out.marks.iter().all(|m| match m.what {
                    "line" => m.at.chunks(2).zip(m.at.chunks(2).skip(1)).all(|(a, b)| !crosses((a[0], a[1]), (b[0], b[1]), r)),
                    "dot" => m.row == n as i32 && m.series == k as i32 || !Rect::new(m.at[0], m.at[1], 0.0, 0.0).grow(m.at[2]).touches(&r),
                    _ => true,
                });
                // Below, the names of the rows begin.
                if clear && r.bottom() < self.h - 24.0 * s && self.put(l) {
                    break;
                }
            }
        }
    }

    /// Lying bars, with their names to the left.
    fn lying(&mut self) {
        let (s, rows, many) = (self.s, &self.c.rows, self.c.series.len());
        let n = rows.len().max(1);
        let goal = self.c.goal.clone();
        let mut top = self.key(false) + 8.0 * s;
        let goal = goal.filter(|_| self.h - top > 80.0 * s);
        if goal.is_some() {
            top += 19.0 * s;
        }
        let numbers = || rows.iter().flat_map(|r| r.values.iter().flatten());
        let whole = self.c.format.decimals == 0;
        let (min, max) = (numbers().fold(0.0, |a: f64, v| a.min(*v)).min(goal.as_ref().map_or(0.0, |g| g.0)), numbers().fold(0.0, |a: f64, v| a.max(*v)).max(goal.as_ref().map_or(0.0, |g| g.0)));
        let fits = |low: f64| {
            let step = ((low - top) / n as f64).min(52.0 * s * if many > 1 { many as f64 } else { 1.0 });
            let each = (step * if many > 1 { 0.78 } else { 0.61 } / many as f64).min(if many > 1 { 24.0 } else { 30.0 } * s);
            (step, each)
        };
        let said = |r: &Row| r.said.iter().zip(&r.values).filter(|(_, v)| v.is_some()).map(|(t, _)| wide(t, 13.5 * s, Role::Words, true, self.font)).fold(0.0, f64::max) + 9.0 * s;
        let room = (self.w * 0.42).min(200.0 * s);
        // With numbers beside the bars, or where they find no room, with an axis below.
        let (mut told, mut low, mut step, mut each, mut over, mut left, mut after, mut before) = (true, 0.0, 0.0, 0.0, false, 0.0, 0.0, 0.0);
        let mut names: Vec<Vec<String>> = vec![];
        for with in [true, false] {
            told = with;
            low = (self.h - if told { 4.0 } else { 24.0 } * s).max(top + 4.0);
            (step, each) = fits(low);
            let lines = ((step - 4.0 * s) / (15.0 * s)).floor().clamp(1.0, 3.0) as usize;
            names = rows.iter().map(|r| self.broken(&r.name, room, 13.5, false, lines)).collect();
            // Long names stand over their bars, where they have all the room.
            let thin = ((step - 26.0 * s) / (many as f64 * 1.1)).min(22.0 * s);
            over = step >= 34.0 * s && (many < 2 || thin >= 15.0 * s) && rows.iter().zip(&names).any(|(r, n)| n.is_empty() && !r.name.is_empty());
            if over {
                each = thin;
                names = rows.iter().map(|r| self.broken(&r.name, self.w, 13.5, false, 1)).collect();
            }
            let most = |of: &dyn Fn(&Row) -> f64| rows.iter().map(of).fold(0.0, f64::max);
            let names_wide = names.iter().flatten().map(|t| wide(t, 13.5 * s, Role::Words, false, self.font)).fold(0.0, f64::max);
            left = if over || names_wide == 0.0 { 0.0 } else { names_wide + 12.0 * s };
            (after, before) = if told { (most(&said), if min < 0.0 { most(&|r: &Row| if r.values.iter().flatten().any(|v| *v < 0.0) { said(r) } else { 0.0 }) } else { 0.0 }) } else { (0.0, 0.0) };
            // Words that leave no room for bars are left out.
            if self.w - left - after - before < self.w * 0.2 {
                left = 0.0;
            }
            // Letters that would touch each other are too many.
            if self.w - left - after - before >= self.w * 0.2 && each * if many > 1 { 1.0 } else { 1.64 } >= 15.0 * s {
                break;
            }
        }
        let from = left + before;
        let right = self.w - after - if told { 0.0 } else { 16.0 * s };
        let a = axis(min, max, ((right - from) / (110.0 * s)).clamp(1.0, 8.0), whole);
        // Without an axis the longest bar may take all the room.
        let (lo, hi) = if told { (min, if max > min { max } else { min + 1.0 }) } else { (a.lo, a.hi) };
        let per = (right - from).max(1.0) / (hi - lo);
        let x = |v: f64| from + (v - lo) * per;
        self.out.scale = Some(Scale { across: true, zero: x(0.0), per, step: pull(&a, per, whole), from: top, slot: step });
        if !told {
            let all = a.ticks();
            for (v, t) in all.iter().zip(ticks(&all, a.step, &self.c.format)) {
                self.mark("rule", "", vec![x(*v), top, x(*v), low], -1, -1);
                let l = self.label(&t, x(*v), low + 13.0 * s, 0.5, 12.5, false);
                self.put(l);
            }
        } else if min < 0.0 {
            self.mark("rule", "", vec![x(0.0), top, x(0.0), top + step * n as f64], -1, -1);
        }
        let mut end = f64::NEG_INFINITY;
        for (n, r) in rows.iter().enumerate() {
            let mut mid = top + (n as f64 + 0.5) * step;
            let high = names[n].len() as f64 * 15.0 * s;
            // Names that are too close leave some out.
            if left > 0.0 && high > 0.0 && mid - high / 2.0 >= end {
                let all: Vec<Label> = names[n].iter().enumerate().map(|(k, t)| self.label(t, left - 12.0 * s, mid + (k as f64 - (names[n].len() - 1) as f64 / 2.0) * 15.0 * s, 1.0, 13.5, false)).collect();
                if all.iter().all(|l| self.free(l)) {
                    self.out.labels.extend(all);
                    end = mid + high / 2.0;
                }
            }
            let tall = many as f64 * each + (many - 1) as f64 * (each * 0.1).min(2.0);
            if over {
                let from = mid - (tall + 19.0 * s) / 2.0;
                if let Some(t) = names[n].first() {
                    let l = self.label(t, 0.0, from + 7.0 * s, 0.0, 13.5, false);
                    self.put(l);
                }
                mid = from + 19.0 * s + tall / 2.0;
            }
            for (k, v) in r.values.iter().enumerate() {
                let Some(v) = *v else { continue };
                let y = mid - tall / 2.0 + k as f64 * (each + (each * 0.1).min(2.0));
                let (x0, x1) = (x(v.min(0.0)), x(v.max(0.0)));
                let ink = self.ink(Some(r), k);
                self.mark("bar", &ink, vec![x0, y, x1 - x0, each, if v < 0.0 { 4.0 } else { 2.0 }], n as i32, k as i32);
                if told {
                    let l = if v < 0.0 { self.label(&r.said[k], x0 - 9.0 * s, y + each / 2.0, 1.0, 13.5, true) } else { self.label(&r.said[k], x1 + 9.0 * s, y + each / 2.0, 0.0, 13.5, true) };
                    self.put(l);
                }
            }
        }
        if let Some((g, words)) = goal {
            let end = top + step * n as f64;
            let mut l = self.label(&words, x(g), top - 10.0 * s, 0.5, 13.5, true);
            l.x = l.x.min(self.w - l.w / 2.0).max(l.w / 2.0);
            self.put(l);
            self.goal_line((x(g), top - 1.0), (x(g), end));
        }
    }

    /// The parts of a whole: name, number as written, share. From the seventh on they are one.
    fn parts(&self) -> Vec<(String, String, String, f64, i32)> {
        let rows = &self.c.rows;
        let mut out: Vec<(String, String, String, f64, i32)> = vec![];
        let there: Vec<(usize, &Row, f64)> = rows.iter().enumerate().filter_map(|(n, r)| Some((n, r, r.values[0]?))).collect();
        for (k, (n, r, v)) in there.iter().enumerate() {
            let own = r.tints[0].clone().or(r.tint.clone()).filter(|t| t != "aim");
            let ink = own.unwrap_or(if !self.c.aimed() || r.aim() { format!("s{k}") } else { "rest".into() });
            if k < MOST || there.len() == MOST + 1 {
                out.push((if k < MOST { ink } else { "rest".into() }, r.name.clone(), r.said[0].clone(), *v, *n as i32));
            } else if k == MOST {
                let sum: f64 = there[k..].iter().map(|r| r.2).sum();
                out.push(("rest".into(), "Other".into(), full(sum, &self.c.format), sum, -1));
            }
        }
        out
    }
    /// Shares in whole parts of a hundred that make a hundred together.
    fn shares(all: &[f64]) -> Vec<i64> {
        let sum: f64 = all.iter().sum();
        if sum <= 0.0 {
            return vec![0; all.len()];
        }
        let exact: Vec<f64> = all.iter().map(|v| v / sum * 100.0).collect();
        let mut out: Vec<i64> = exact.iter().map(|v| (v + 1e-9).floor() as i64).collect();
        let mut order: Vec<usize> = (0..all.len()).collect();
        let less = |k: usize| ((exact[k] - (exact[k] + 1e-9).floor()) * 1e6).round();
        order.sort_by(|a, b| less(*b).total_cmp(&less(*a)).then(a.cmp(b)));
        let left = 100 - out.iter().sum::<i64>();
        order.into_iter().take(left.max(0) as usize).for_each(|k| out[k] += 1);
        out
    }
    /// A list of colours, names and numbers. Each may go on below, and what finds no room is left out.
    fn list(&mut self, all: &[(String, String, String)], area: Rect, columns: usize, pitch: f64) {
        let s = self.s;
        let gap = 28.0 * s;
        let wide_ = (area.w - gap * (columns - 1) as f64) / columns as f64;
        let mut y = area.y;
        for line in all.chunks(columns) {
            let cells: Vec<(Label, Vec<String>)> = line.iter().enumerate().map(|(k, (_, name, number))| {
                let l = self.label(number, area.x + k as f64 * (wide_ + gap) + wide_, 0.0, 1.0, 13.5, true);
                let room = wide_ - 20.0 * s - l.w - 10.0 * s;
                let lines = self.broken(name, room, 13.5, false, 4);
                (l, lines)
            }).collect();
            let high = cells.iter().map(|c| c.1.len()).max().unwrap_or(1).max(1);
            if y + (high - 1) as f64 * 16.0 * s + 8.0 * s > area.bottom() {
                break;
            }
            for (k, (l, lines)) in cells.into_iter().enumerate() {
                let x = area.x + k as f64 * (wide_ + gap);
                self.mark("chip", &line[k].0, vec![x, y - 6.0 * s, 12.0 * s], -1, -1);
                for (n, t) in lines.iter().enumerate() {
                    let l = self.label(t, x + 20.0 * s, y + n as f64 * 16.0 * s, 0.0, 13.5, false);
                    self.put(l);
                }
                if l.w < wide_ - 20.0 * s {
                    self.put(Label { y, ..l });
                }
            }
            y += pitch + (high - 1) as f64 * 16.0 * s;
        }
    }
    /// How high such a list is with all its names.
    fn listed(&self, all: &[(String, String, String)], w: f64, columns: usize, pitch: f64) -> f64 {
        let s = self.s;
        let each = (w - 28.0 * s * (columns - 1) as f64) / columns as f64;
        let lines = |a: &(String, String, String)| self.broken(&a.1, each - 30.0 * s - wide(&a.2, 13.5 * s, Role::Words, true, self.font), 13.5, false, 4).len().max(1);
        all.chunks(columns).map(|c| (c.iter().map(lines).max().unwrap_or(1) - 1) as f64 * 16.0 * s + pitch).sum::<f64>() - pitch + 8.0 * s
    }
    fn share(&mut self) {
        let (s, parts) = (self.s, self.parts());
        let values: Vec<f64> = parts.iter().map(|p| p.3).collect();
        let (sum, shares) = (values.iter().sum::<f64>(), Self::shares(&values));
        let there = values.iter().filter(|v| **v > 0.0).count();
        let all: Vec<(String, String, String)> = parts.iter().map(|p| (p.0.clone(), p.1.clone(), p.2.clone())).collect();
        let need = all.iter().map(|p| wide(&p.1, 13.5 * s, Role::Words, false, self.font) + wide(&p.2, 13.5 * s, Role::Words, true, self.font)).fold(0.0, f64::max) + 32.0 * s;
        let mut columns = 1;
        while columns < 3 && (self.w - 28.0 * s * columns as f64) / (columns + 1) as f64 >= need.max(150.0 * s) {
            columns += 1;
        }
        if columns == 3 && all.len() == 4 {
            columns = 2;
        }
        let long = self.w.min(columns as f64 * 300.0 * s);
        // Where it is low, names are worth more than a high bar.
        let top = self.top + 28.0 * s;
        let high = (self.h - top - 21.5 * s - self.listed(&all, long, columns, 27.0 * s)).clamp(18.0 * s, 46.0 * s).min((self.h - top).max(8.0));
        let gap = (3.0 * s).min(self.w / 60.0);
        if sum <= 0.0 {
            self.mark("bar", "rest", vec![0.0, top, self.w, high, 5.0], -1, 0);
        }
        let mut x = 0.0;
        for (k, (ink, _, _, v, row)) in parts.iter().enumerate().filter(|(_, p)| p.3 > 0.0) {
            let w = v / sum * (self.w - gap * (there - 1) as f64);
            self.mark("bar", ink, vec![x, top, w, high, 5.0], *row, 0);
            let mut l = self.label(&format!("{}%", shares[k]), x + 11.0 * s, top + high / 2.0, 0.0, 15.0, true);
            l.ink = format!("on {ink}");
            if l.w + 18.0 * s <= w && high > 18.0 * s {
                self.put(l);
            }
            x += w + gap;
        }
        let y = top + high + 21.5 * s;
        self.list(&all, Rect::new(0.0, y, long, self.h - y), columns, 27.0 * s);
    }
    fn ring(&mut self) {
        let (s, parts) = (self.s, self.parts());
        let values: Vec<f64> = parts.iter().map(|p| p.3).collect();
        let (sum, shares) = (values.iter().sum::<f64>(), Self::shares(&values));
        let (from, room) = (self.top + 20.0 * s, self.h - self.top - 28.0 * s);
        let all: Vec<(String, String, String)> = parts.iter().zip(&shares).map(|(p, s)| (p.0.clone(), p.1.clone(), if sum > 0.0 { format!("{s}%") } else { p.2.clone() })).collect();
        // In a narrow one the names stand below.
        let below = self.w < 270.0 * s;
        let r = if below { (self.w * 0.36).min((room - 10.0 * s - self.listed(&all, self.w, 1, 21.0 * s)) / 2.0).max((room * 0.36).min(26.0 * s)) } else { (self.w * 0.21).min(room / 2.0) }.max(8.0);
        let (x, y) = if below { (self.w / 2.0, from + r) } else { (r + 8.0 * s, from + room / 2.0) };
        let hole = r * 0.62;
        if sum <= 0.0 {
            self.mark("arc", "rest", vec![x, y, r, hole, 0.0, 1.0, 1.0], -1, 0);
        }
        let (mut at, alone) = (0.0, values.iter().filter(|v| **v > 0.0).count() == 1);
        for (ink, _, _, v, row) in parts.iter().filter(|p| p.3 > 0.0) {
            self.mark("arc", ink, vec![x, y, r, hole, at / sum, (at + v) / sum, if alone { 1.0 } else { 0.0 }], *row, 0);
            at += v;
        }
        let unit = self.c.series.first().map_or(String::new(), |c| c.name.clone());
        let mut l = self.label(&say(sum, &self.c.format), x, y, 0.5, 21.0, true);
        let under = self.label(&unit, x, y + 13.0 * s, 0.5, 12.5, false);
        let both = !unit.is_empty() && under.w <= hole * 1.7 && hole > 24.0 * s;
        if both {
            l.y = y - 7.0 * s;
        }
        if l.w <= hole * 1.75 && l.size <= hole {
            self.put(l);
            if both {
                self.put(under);
            }
        }
        let n = all.len().max(1) as f64;
        if below {
            let y = from + 2.0 * r + 22.0 * s;
            return self.list(&all, Rect::new(0.0, y, self.w, self.h - y), 1, 21.0 * s);
        }
        // Many names in a low one stand in two columns.
        let beside = self.w - x - r - 36.0 * s;
        if self.listed(&all, beside.min(260.0 * s), 1, 18.0 * s) > self.h - self.top - 12.0 * s && beside >= 230.0 * s {
            let high = self.listed(&all, beside.min(460.0 * s), 2, 21.0 * s);
            let y = (y - high / 2.0 + 4.0 * s).max(self.top + 12.0 * s);
            return self.list(&all, Rect::new(x + r + 36.0 * s, y, beside.min(460.0 * s), self.h - y), 2, 21.0 * s);
        }
        let left = x + r + 36.0 * s;
        let area = Rect::new(left, self.top, (self.w - left).min(260.0 * s), self.h - self.top);
        let more: usize = all.iter().map(|p| self.broken(&p.1, area.w - 30.0 * s - wide(&p.2, 13.5 * s, Role::Words, true, self.font), 13.5, false, 4).len().max(1) - 1).sum();
        let pitch = ((room - more as f64 * 16.0 * s) / n).clamp(18.0 * s, 30.0 * s);
        let high = (n - 1.0) * pitch + more as f64 * 16.0 * s;
        let start = (y - high / 2.0).max(self.top + 12.0 * s);
        self.list(&all, Rect { y: start, h: self.h - start, ..area }, 1, pitch);
    }

    /// Two numbers against each other. The first series goes to the right, all others up.
    fn dots(&mut self, low: bool) {
        let (s, rows, many) = (self.s, &self.c.rows, self.c.series.len());
        let more = many > 2;
        let top = if more { self.key(false) + 21.0 * s } else { self.top + 33.0 * s };
        let base = self.h - if low { 43.0 } else { 26.0 } * s;
        let whole = self.c.format.decimals == 0;
        let reach = |of: &dyn Fn(&Row) -> Vec<f64>| {
            let all: Vec<f64> = rows.iter().filter(|r| r.values[0].is_some()).flat_map(of).collect();
            let (min, max) = (all.iter().fold(f64::INFINITY, |a, v| a.min(*v)), all.iter().fold(f64::NEG_INFINITY, |a, v| a.max(*v)));
            if all.is_empty() { (0.0, 1.0) } else if far(min, max) { (min, max) } else { (min.min(0.0), max.max(0.0)) }
        };
        let goal = self.c.goal.clone();
        let (x0, x1) = reach(&|r| r.values[0].into_iter().collect());
        let (mut y0, mut y1) = reach(&|r| r.values[1..].iter().flatten().copied().collect());
        if let Some((g, _)) = &goal {
            (y0, y1) = (y0.min(*g), y1.max(*g));
        }
        let ay = axis(y0, y1, ((base - top) / (55.0 * s)).clamp(2.0, 8.0), whole);
        let left = self.gutter(&ay);
        let ax = axis(x0, x1, ((self.w - left) / (110.0 * s)).clamp(1.0, 8.0), whole);
        let last = ticks(&ax.ticks(), ax.step, &self.c.format).last().map_or(0.0, |t| wide(t, 12.5 * s, Role::Words, false, self.font));
        let right = self.w - (last / 2.0).max(16.0 * s);
        let (px, py) = ((right - left).max(1.0) / (ax.hi - ax.lo), (base - top).max(1.0) / (ay.hi - ay.lo));
        let (x, y) = (|v: f64| left + (v - ax.lo) * px, |v: f64| base - (v - ay.lo) * py);
        self.out.scale = Some(Scale { across: false, zero: y(0.0), per: -py, step: pull(&ay, py, whole), from: 0.0, slot: 0.0 });
        let mut found = vec![];
        for (n, r) in rows.iter().enumerate() {
            for k in 1..many {
                if let (Some(a), Some(b)) = (r.values[0], r.values[k]) {
                    let ink = if more { self.ink(Some(r), k) } else if let Some(t) = r.tint.clone().or(r.tints[1].clone()).filter(|t| t != "aim") { t } else if !self.c.aimed() || r.aim() { "one".into() } else { "rest".into() };
                    found.push((n, k, x(a), y(b), ink));
                }
            }
        }
        let size = if found.len() > 60 { 4.5 } else { 6.5 } * s;
        // What is right of the axis is named at its end, if nothing lies there.
        let mut across = self.label(&self.c.series[0].name, self.w - 16.0 * s, if low { self.h - 8.0 * s } else { base - 12.5 * s }, 1.0, 12.5, false);
        across.ink = "text".into();
        let named = !across.text.is_empty() && across.w < right - left;
        if named && !low {
            let r = Rect { w: across.w + 20.0 * s, ..across.rect() }.grow(2.0);
            if found.iter().any(|d| Rect::new(d.2, d.3, 0.0, 0.0).grow(size).touches(&r)) {
                self.out = Plan::default();
                return self.dots(true);
            }
        }
        self.rules(&ay, left, y);
        let all = ax.ticks();
        for (v, t) in all.iter().zip(ticks(&all, ax.step, &self.c.format)) {
            let l = self.label(&t, x(*v), base + 14.5 * s, 0.5, 12.5, false);
            self.put(l);
        }
        if named {
            let at = across.y;
            if self.put(across) {
                self.mark("arrow", "text", vec![self.w - 6.0 * s, at, 10.0 * s, 1.0], -1, -1);
            }
        }
        if !more {
            let mut l = self.label(&self.c.series[many - 1].name, left + 14.0 * s, self.top + 12.0 * s, 0.0, 12.5, false);
            l.ink = "text".into();
            if many > 1 && self.put(l) {
                self.mark("arrow", "text", vec![left + 5.0 * s, self.top + 12.0 * s, 10.0 * s, 0.0], -1, -1);
            }
        }
        for (n, k, x, y, ink) in &found {
            self.mark("dot", ink, vec![*x, *y, size], *n as i32, *k as i32);
        }
        let away = 5.5 * s + size;
        // Of very many only those that are lifted have their names.
        for (n, _, x, y, _) in found.iter().filter(|d| found.len() <= 150 || rows[d.0].aim()) {
            for (dx, dy, side) in [(away, 0.0, 0.0), (-away, 0.0, 1.0), (0.0, -away - 3.0 * s, 0.5), (0.0, away + 3.0 * s, 0.5)] {
                let mut l = self.label(&rows[*n].name, x + dx, y + dy, side, 13.5, false);
                l.ink = "text".into();
                let r = l.rect().grow(1.0);
                if r.bottom() < base && r.x > left && !found.iter().any(|d| Rect::new(d.2, d.3, 0.0, 0.0).grow(size).touches(&r)) && self.put(l) {
                    break;
                }
            }
        }
        if let Some((g, words)) = goal {
            let at = y(g);
            for (x, side) in [(left + 6.0 * s, 0.0), (self.w - 2.0, 1.0)] {
                let l = self.label(&words, x, at - 11.5 * s, side, 13.5, true);
                let r = l.rect();
                if !found.iter().any(|d| Rect::new(d.2, d.3, 0.0, 0.0).grow(size).touches(&r)) && self.put(l) {
                    break;
                }
            }
            self.goal_line((left, at), (self.w, at));
        }
    }

    /// Two numbers for each name, and a small bar for how much the first is ahead of the second.
    fn compare(&mut self) {
        let (s, c) = (self.s, self.c);
        let rows: Vec<(usize, &Row)> = c.rows.iter().enumerate().collect();
        let n = rows.len().max(1) as f64;
        let head = if c.series.iter().take(2).any(|k| !k.name.is_empty()) { 21.0 * s } else { 0.0 };
        let top = self.top + 8.0 * s + head;
        let step = ((self.h - 4.0 * s - top) / n).min(46.0 * s);
        if step < 15.0 * s {
            return;
        }
        let by = |r: &Row| Some(r.values[0]? - r.values[1]?);
        let f = &c.format;
        let most = rows.iter().filter_map(|(_, r)| by(r)).fold(0.0, |a: f64, v| a.max(v.abs()));
        // As many digits as the two numbers have.
        let words = |r: &Row, v: f64| if v == 0.0 { "=".to_string() } else { format!("{}{}", if v > 0.0 { "+" } else { "-" }, crate::chart::exactly(v.abs(), r.said.iter().take(2).map(|t| crate::chart::digits(t, f)).max().unwrap_or(0), f)) };
        // Where less is better, less is green.
        let less = if crate::wise::aim(&c.name) < 0 { -1.0 } else { 1.0 };
        let size = 14.0;
        let long = |of: &dyn Fn(&Row) -> String, bold: bool| rows.iter().map(|(_, r)| wide(&of(r), size * s, Role::Words, bold, self.font)).fold(0.0, f64::max);
        let titles = |k: usize| wide(&c.series[k].name, 12.5 * s, Role::Words, false, self.font);
        let (a, b) = (long(&|r| r.said[0].clone(), true).max(titles(0)), long(&|r| r.said[1].clone(), false).max(titles(1)));
        let d = long(&|r| by(r).map_or(String::new(), |v| words(r, v)), true);
        let gap = 16.0 * s;
        // Names and numbers get what they need, and the bars at least a fifth.
        let least = self.w * 0.2;
        let name = long(&|r| r.name.clone(), false).min((self.w - a - b - d - 4.0 * gap - least).max(self.w * 0.2));
        let free = (self.w - name - a - b - d - 4.0 * gap).max(0.0);
        // Where there is little room only the two numbers stand, and where there is none nothing does.
        let narrow = free < 26.0 * s;
        let (free, name) = if narrow { (0.0, self.w - a - b - 2.0 * gap) } else { (free, name) };
        if narrow && name < self.w * 0.15 {
            return;
        }
        // Names stand near their numbers, and what is left is for the bars.
        let more = (free * 0.12).min(40.0 * s);
        let bar = free - more;
        let first = name + gap + more + a;
        let second = first + gap + b;
        let from = second + gap;
        if head > 0.0 {
            for (k, x) in [(0, first), (1, second)] {
                let l = self.label(&c.series[k].name, x, self.top + 8.0 * s + head * 0.4, 1.0, 12.5, false);
                self.put(l);
            }
        }
        for (n, r) in rows {
            let y = top + (n as f64 + 0.5) * step;
            if let Some(t) = self.broken(&r.name, name + more, size, false, 1).first() {
                let l = Label { ink: "text".into(), ..self.label(t, 0.0, y, 0.0, size, false) };
                self.put(l);
            }
            for (k, x, bold) in [(0, first, true), (1, second, false)] {
                let l = self.label(&r.said[k], x, y, 1.0, size, bold);
                self.put(l);
            }
            let Some(v) = by(r).filter(|_| !narrow) else { continue };
            let ink = if v * less < 0.0 { "down" } else { "up" };
            let long = if most > 0.0 { (v.abs() / most * bar).max(2.0 * s) } else { 2.0 * s };
            let high = 9.0 * s;
            self.mark("bar", ink, vec![from, y - high / 2.0, long, high, if long > high { 6.0 } else { 0.0 }], n as i32, 0);
            let l = Label { ink: if v == 0.0 { "soft".to_string() } else { format!("{ink} words") }, ..self.label(&words(r, v), self.w, y, 1.0, size, true) };
            self.put(l);
        }
    }
    /// The last number, large, and how it got there.
    fn number(&mut self) {
        let (s, rows) = (self.s, &self.c.rows);
        let there: Vec<(usize, f64)> = rows.iter().enumerate().filter_map(|(n, r)| Some((n, r.values[0]?))).collect();
        let Some(&(n, now)) = there.last() else { return };
        let high = self.h - self.top;
        let mut size = (58.0 * s).min(high * 0.45);
        let said = &rows[n].said[0];
        let long = wide(said, size, Role::Heading, false, self.font);
        if long > self.w {
            size *= self.w / long;
        }
        if size < 11.0 * s {
            return;
        }
        let y = self.top + 8.0 * s + size * 0.75;
        let w = wide(said, size, Role::Heading, false, self.font);
        self.put(Label { text: said.clone(), x: 0.0, y, side: 0.0, size, role: Role::Heading, bold: false, ink: "text".into(), w });
        let mut below = y + size * 0.72 + 9.0 * s;
        let before = there.len().checked_sub(2).map(|k| there[k]);
        let f = &self.c.format;
        let mut words = String::new();
        let mut turn = None;
        if let Some((k, was)) = before {
            let by = now - was;
            // Parts of a hundred change by points.
            let much = if f.tail.trim() == "%" { format!("{} point{}", say(by.abs(), &crate::chart::Format { lead: String::new(), tail: String::new(), ..f.clone() }), if by.abs() == 1.0 { "" } else { "s" }) } else if was > 0.0 { format!("{}%", (by.abs() / was * 100.0 + 0.5 + 1e-9).floor()) } else { say(by.abs(), f) };
            words = if by == 0.0 { "the same as".into() } else { format!("{much} on") };
            words = format!("{words} {}", if rows[k].name.is_empty() { "the one before" } else { &rows[k].name });
            turn = (by != 0.0).then_some(if by > 0.0 { 0.0 } else { 2.0 });
        } else if !rows[n].name.is_empty() && rows[n].name != self.c.name {
            words = rows[n].name.clone();
        }
        if let Some((_, g)) = &self.c.goal {
            words = if words.is_empty() { g.clone() } else { format!("{words}, {}", g.to_lowercase()) };
        }
        let from = if turn.is_some() { 16.0 * s } else { 0.0 };
        let lines = self.broken(&words, self.w - from, 15.0, false, 2);
        for (k, t) in lines.iter().enumerate() {
            let l = self.label(t, from, below + k as f64 * 18.0 * s, 0.0, 15.0, false);
            if self.put(l) && k == 0 {
                if let Some(way) = turn {
                    self.mark("arrow", "soft", vec![6.0 * s, below, 11.0 * s, way], -1, -1);
                }
            }
        }
        below += lines.len().max(1) as f64 * 18.0 * s;
        let (top, base) = (below + 6.0 * s, self.h - 10.0 * s);
        if there.len() < 3 || base - top < 18.0 * s {
            return;
        }
        let (lo, hi) = (there.iter().map(|p| p.1).fold(f64::INFINITY, f64::min), there.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max));
        let base = base.min(top + 70.0 * s);
        let y = |v: f64| if hi > lo { base - (v - lo) / (hi - lo) * (base - top) } else { (top + base) / 2.0 };
        let far = self.w - 10.0 * s;
        let x = |k: usize| 2.0 + k as f64 * far / (there.len() - 1) as f64;
        let points: Vec<f64> = there.iter().enumerate().flat_map(|(k, p)| [x(k), y(p.1)]).collect();
        let end = there.len() - 1;
        self.mark("line", "rest", points, -1, 0);
        self.mark("dot", "one", vec![x(end), y(now), 5.5 * s], n as i32, 0);
    }
}

/// The name of a chart is a heading over it, as that of a table.
pub fn name_rows(item: &Item, name: &str) -> Vec<rich::Row> {
    if name.is_empty() {
        return vec![];
    }
    let mut p = Item::new(crate::table::CELL, Kind::Text);
    (p.text, p.size, p.font, p.snug) = (if item.snug { crate::snug::name_of(name).0 } else { name }.into(), item.size, item.font, item.snug);
    rich::rows_as(&p, item.w, if item.snug { Role::Name } else { Role::Heading })
}
pub fn scale_of(item: &Item) -> f64 {
    font_size(Kind::Text, item.size) / look().sizes["text"]["m"]
}
pub fn plan(item: &Item) -> Plan {
    laid(&crate::chart::read(item), item)
}
fn laid(c: &Chart, item: &Item) -> Plan {
    let top = rich::height(&name_rows(item, &c.name));
    let fresh = || Pen { c, w: item.w, h: item.h, top, s: scale_of(item), font: item.font, out: Plan::default() };
    let mut pen = fresh();
    if !c.series.is_empty() && !crate::echarts::KINDS.contains(&c.kind) {
        match c.kind {
            Style::Bars => pen.lying(),
            Style::Share => pen.share(),
            Style::Ring => pen.ring(),
            Style::Dots => pen.dots(false),
            Style::Number => pen.number(),
            Style::Compare => pen.compare(),
            _ => pen.upright(false),
        }
        // A name never goes missing: where they do not fit below the columns, the columns lie down.
        if item.snug && c.kind == Style::Columns && !c.rows.iter().all(|r| r.name.split(' ').filter(|w| !w.is_empty()).all(|w| pen.out.labels.iter().any(|l| l.text.split(' ').any(|t| t == w)))) {
            pen = fresh();
            pen.lying();
        }
    }
    pen.out
}

/// The room of one row, for an arrow that ends there. Only lying bars have their rows below each other, as a table has.
pub fn row_band(item: &Item, name: &str) -> Option<Rect> {
    let c = crate::chart::read(item);
    let n = c.rows.iter().position(|r| crate::table::key(&r.name) == name).filter(|_| c.kind == Style::Bars)?;
    let s = laid(&c, item).scale?;
    Some(Rect::new(item.x, item.y + s.from + n as f64 * s.slot, item.w, s.slot))
}
/// The size a chart has when nobody chose one. It grows with its rows, so that names and numbers find room.
pub fn usual(item: &Item) -> (f64, f64) {
    use crate::look::up;
    let c = crate::chart::read(item);
    let s = scale_of(item);
    let at = |w: f64| rich::height(&name_rows(&Item { w, ..item.clone() }, &c.name)) / s;
    let (n, many) = (c.rows.len() as f64, c.series.len() as f64);
    let long = |size: f64, bold: bool, of: &dyn Fn(&Row) -> String| c.rows.iter().map(|r| wide(&of(r), size, Role::Words, bold, item.font)).fold(0.0, f64::max);
    let key = if many > 1.0 { 22.0 } else { 0.0 };
    if let Some((w, h)) = drawn(&c, n, many) {
        let w = up(w * s, 24.0);
        return (w, up((at(w) + h) * s, 12.0));
    }
    if c.series.is_empty() {
        return (408.0, 252.0);
    }
    let (w, h) = match c.kind {
        Style::Bars => {
            let far = c.rows.iter().any(|r| wide(&r.name, 13.5, Role::Words, false, item.font) > 330.0 || r.name.split(' ').any(|w| wide(w, 13.5, Role::Words, false, item.font) > 170.0));
            let each = if many > 1.0 { 19.0 * many + 12.0 } else { 36.0 } + if far { 14.0 } else { 0.0 };
            let step = if n <= 12.0 { each } else { (each * 12.0 / n).max(24.0f64.min(each)) };
            let w = if long(13.5, false, &|r| r.name.clone()) > 150.0 { 504.0 } else { 408.0 };
            (w, at(w) + 14.0 + key + if c.goal.is_some() { 19.0 } else { 0.0 } + (n.max(1.0) * step).min(900.0))
        }
        Style::Share => {
            let need = c.rows.iter().map(|r| wide(&r.name, 13.5, Role::Words, false, item.font) + wide(&r.said[0], 13.5, Role::Words, true, item.font)).fold(0.0, f64::max) + 32.0;
            let lines = if need > 190.0 { n.min(7.0) } else { (n.min(7.0) / 2.0).ceil() };
            (408.0, at(408.0) + 88.0 + 27.0 * lines.max(1.0))
        }
        Style::Ring => (408.0, at(408.0) + 206.0),
        Style::Compare => (384.0, at(384.0) + 38.0 + 24.0 * n.min(40.0)),
        Style::Number => (288.0, at(288.0) + if n > 2.0 { 164.0 } else { 100.0 }),
        Style::Dots => { let w = if n > 20.0 { 552.0 } else { 408.0 }; (w, at(w) + 237.0) }
        Style::Line => { let w = (n * 24.0).clamp(408.0, 720.0); (w, at(w) + 203.0 + key) }
        _ => {
            // As wide as names and numbers need, up to a point.
            let slot = (long(12.5, false, &|r| r.name.clone()) + 12.0).min(104.0).max(if many > 1.0 && c.kind != Style::Stacked { 22.0 * many / 0.72 } else { long(13.5, true, &|r| r.said[0].clone()) + 6.0 });
            let w = (n * slot + if many > 1.0 { 40.0 } else { 0.0 }).clamp(408.0, 960.0);
            (w, at(w) + 203.0 + key)
        }
    };
    let w = up(w * s, 24.0);
    (w, named(&c, &Item { w, ..item.clone() }, up(h * s, 12.0)))
}
/// The room of a chart that ECharts draws, below its name.
fn drawn(c: &Chart, n: f64, many: f64) -> Option<(f64, f64)> {
    Some(match c.kind {
        Style::Funnel => (456.0, (n * 48.0).clamp(150.0, 480.0)),
        Style::Sankey => (600.0, (n * 34.0).clamp(250.0, 640.0)),
        Style::Heatmap => ((many * 52.0 + 90.0).clamp(408.0, 960.0), (n * 40.0 + 34.0).clamp(150.0, 800.0)),
        Style::Radar => (408.0, if many > 1.0 { 320.0 } else { 292.0 }),
        Style::Treemap => (552.0, (n * 24.0).clamp(276.0, 420.0)),
        Style::Sunburst => (408.0, 396.0),
        Style::Candles | Style::Boxplot => ((n * 44.0).clamp(408.0, 960.0), 252.0),
        Style::Gauge => (312.0, 220.0),
        Style::Custom => (552.0, 324.0),
        _ => return None,
    })
}
/// So high that no part of a whole stands there without its name.
fn named(c: &Chart, item: &Item, mut h: f64) -> f64 {
    if matches!(c.kind, Style::Share | Style::Ring) && !c.series.is_empty() {
        let there = c.rows.iter().filter(|r| r.values[0].is_some()).count().min(MOST + 1);
        while h < 900.0 && laid(c, &Item { h, ..item.clone() }).marks.iter().filter(|m| m.what == "chip").count() < there {
            h += 12.0;
        }
    }
    h
}
/// So wide that every name stands there whole, with both numbers, the difference and a bar.
pub fn whole(item: &Item) -> f64 {
    let (c, mut wider) = (crate::chart::read(item), item.clone());
    // A bar less than half of what it could be is enough.
    let has = |w: f64| { let mut one = item.clone(); one.w = w; let l = laid(&c, &one); c.rows.iter().all(|r| l.labels.iter().any(|t| t.text == r.name)) && l.marks.iter().any(|m| m.what == "bar") };
    for w in (0..14).map(|k| 250.0 + 30.0 * k as f64) {
        wider.w = w;
        if has(w) { return w }
    }
    384.0
}
/// The smallest size that still shows something.
pub fn least(item: &Item) -> (f64, f64) {
    let c = crate::chart::read(item);
    let h = crate::look::up(rich::height(&name_rows(item, &c.name)) + 84.0 * scale_of(item), 12.0);
    (96.0, named(&c, item, h))
}
/// A chart that has the usual size keeps the usual one when its rows change. One that somebody made larger or smaller stays so.
pub fn refit(before: &Item, item: &mut Item) {
    let was = crate::chart::is(before).then(|| usual(before));
    if was.is_none_or(|(w, h)| (before.w - w).abs() < 1.0 && (before.h - h).abs() < 1.0) {
        (item.w, item.h) = usual(item);
    }
    item.h = item.h.max(least(item).1);
}
