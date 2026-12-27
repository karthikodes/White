//! The compact way (COMPACT.md): where the words stand in a thing that is drawn like this. `web/src/snug.ts` does the same, and a test
//! keeps the two equal. How things are placed is in `compact.rs`.

use crate::look::{Role, look, size_as, text_width};
use crate::model::{Item, Kind, Rect, Shape, Size};
use std::borrow::Cow;

/// The round disc at the left with a number or a sign in it.
pub const DISC: f64 = 25.0;
/// Between the edge of a box and what is in it, at the sides and above.
const SIDE: f64 = 16.0;
const ABOVE: f64 = 9.5;
/// Between the words and what stands at the right.
const APART: f64 = 14.0;
/// Around what is in a section.
pub const PAD: f64 = 13.0;
/// The room for its name.
const BAND: f64 = 43.0;
/// A small picture of something that goes in or comes out.
pub const FRAME: f64 = 56.0;
/// Letters of a word at the right, and on an arrow.
pub const SMALL: f64 = 12.5;

/// Words from the left and all that belongs to it. The round shapes and the ones for things that are stored keep their words in the middle.
pub fn is_row(i: &Item) -> bool {
    i.snug && !i.exact && (i.kind == Kind::Note || i.kind == Kind::Box && matches!(i.shape, Shape::Rounded | Shape::Rectangle))
}
/// One number stands at the right, those of a title are large beside it.
pub fn facts_aside(i: &Item) -> bool {
    i.snug && (is_row(i) && i.facts.len() == 1 && i.tag.is_empty() && card_line(i).is_none() || is_title(i))
}
pub fn is_title(i: &Item) -> bool {
    i.snug && i.kind == Kind::Text && i.size == Size::Xl
}
pub fn has_disc(i: &Item) -> bool {
    is_row(i) && card_line(i).is_none() && (!i.no.is_empty() || !crate::draw::signs(i).is_empty())
}
/// Short words about a thing: the first one stands large beside its name, unless it is long, and the others are quiet.
pub fn tags(i: &Item) -> (String, String) {
    if i.tag.is_empty() { return Default::default() }
    let all: Vec<String> = i.tag.split(", ").map(amount).collect();
    let dots = |t: &[String]| t.join(" \u{b7} ");
    // A round thing has no place at its right.
    if i.kind == Kind::Box && !is_row(i) || card_line(i).is_some() { return (String::new(), dots(&all)) }
    let first = all[0].clone();
    // That something is not known is no news. In a heading it stands where others beside it have their number.
    if i.kind != Kind::Section && is_unknown(&first) { return (String::new(), dots(&all)) }
    // And in a heading only if the name has room beside it.
    let crowded = i.kind == Kind::Section && i.w > 60.0 && text_width(said(i).0, heading_size(i), Role::Name) + text_width(&first, heading_size(i) * TAG, Role::Name) + 14.0 > i.w - 2.0 * PAD - 8.0;
    if crowded || first.chars().count() > 24 { (String::new(), dots(&all)) } else { (first, dots(&all[1..])) }
}
fn is_unknown(words: &str) -> bool {
    let low = words.to_lowercase();
    low.split_once("not ").is_some_and(|(a, b)| (a.is_empty() || a.ends_with(' ')) && ["told", "given", "known", "said", "named"].contains(&b)) || low.ends_with("unknown")
}
/// An amount as it is drawn: `63000 euro` with its sign. `10115 Berlin` is none.
pub fn amount(words: &str) -> String {
    let rest = words.trim_start_matches(|c: char| !c.is_ascii_digit()).trim_start_matches(|c: char| c.is_ascii_digit()).trim_start();
    if rest.starts_with(char::is_uppercase) && rest.chars().nth(1).is_some_and(char::is_lowercase) { words.into() } else { crate::chart::thousands(words, ",") }
}
/// What stands at the right: words, whether they are a pill, and how wide that is.
pub fn aside(i: &Item) -> Option<(String, bool, f64)> {
    if !is_row(i) || card_line(i).is_some() {
        return None;
    }
    let tag = tags(i).0;
    let words = if !tag.is_empty() { tag } else if !i.tag.is_empty() { return None } else { amount(&i.facts.first().filter(|_| i.facts.len() == 1)?.1) };
    // A number stands there as it is, a word gets a ground of its own.
    let pill = !words.starts_with(|c: char| c.is_ascii_digit() || "+-<>~$\u{20ac}\u{a3}".contains(c));
    let w = if pill { text_width(&words, SMALL, Role::Name) + 20.0 } else { text_width(&words, value_size(i), Role::Name) + aside_name(i).map_or(0.0, |n| text_width(n, 13.5, Role::Words) + 6.0) };
    Some((words, pill, (w * 10.0).ceil() / 10.0))
}
/// What that number is, small before it: `memory 4.2 GB`.
pub fn aside_name(i: &Item) -> Option<&str> {
    facts_aside(i).then(|| i.facts.first().map(|f| f.0.as_str())).flatten().filter(|_| is_row(i))
}
pub fn value_size(i: &Item) -> f64 {
    size_as(i, Role::Name).min(24.0) * if i.kind == Kind::Note { 1.0 } else { 1.05 }
}
/// Room for words: left, right, above, below. `None` for what the usual way knows.
pub fn sides(i: &Item) -> Option<(f64, f64, f64, f64)> {
    if i.snug && i.kind == Kind::Box && i.shape == Shape::Frame {
        return Some((2.0, 2.0, FRAME + 5.0, 1.0));
    }
    if !is_row(i) {
        return None;
    }
    if let Some((k, n, pane)) = card_line(i) {
        let edge = if pane { 15.0 } else { 3.0 };
        return Some((edge + 21.0, edge, if pane && k == 1 { 12.0 } else { 3.5 }, if pane && k == n { 12.0 } else { 3.5 }));
    }
    let bare = i.style == crate::model::Style::Bare;
    let left = match (has_disc(i), bare) { (true, false) => 11.0 + DISC + 12.0, (true, true) => DISC + 12.0, (false, true) => 2.0, _ => SIDE };
    let right = if bare { 2.0 } else { SIDE } + aside(i).map_or(0.0, |a| a.2 + APART);
    let above = if bare { 5.0 } else if i.kind == Kind::Note { 11.0 } else { ABOVE };
    Some((left, right, above, above))
}
/// Which line of a card a note is, of how many, and whether it brings the card along, because no section is around it.
pub fn card_line(i: &Item) -> Option<(usize, usize, bool)> {
    if i.kind != Kind::Note || i.style != crate::model::Style::Bare || !i.snug {
        return None;
    }
    let mut p = i.no.split('/');
    let n = |p: Option<&str>| p.and_then(|p| p.parse().ok()).unwrap_or(1);
    Some((n(p.next()), n(p.next()), p.next().is_some()))
}
/// The middle of the disc.
pub fn disc_at(i: &Item) -> (f64, f64) {
    (i.x + DISC / 2.0 + if i.style == crate::model::Style::Bare { 0.0 } else { 11.0 }, i.y + i.h / 2.0)
}

// A section has its name in its frame

/// A name without what stands behind it in brackets, and that.
pub fn name_of(first: &str) -> (&str, &str) {
    // `Scores in dB, higher is better` as well.
    let low = first.trim_end().to_lowercase();
    if let Some((name, quiet)) = first.trim().split_once(", ").filter(|_| low.ends_with(" is better") && low.len() == first.trim_end().len()) {
        return (name, quiet);
    }
    match first.trim().strip_suffix(')').and_then(|t| t.rsplit_once(" (")) {
        Some((name, quiet)) if !name.trim().is_empty() => (name.trim(), quiet),
        _ => (first.trim(), ""),
    }
}
/// The name, and what stands small beside it: `Against last year (in euros)`.
pub fn heading(i: &Item) -> (&str, Cow<'_, str>) {
    let (name, quiet) = said(i);
    let rest = tags(i).1;
    (name, if rest.is_empty() { quiet.into() } else if quiet.is_empty() { rest.into() } else { format!("{quiet} \u{b7} {rest}").into() })
}
fn said(i: &Item) -> (&str, &str) {
    let first = i.text.split('\n').next().unwrap_or("");
    let end = i.text[first.len()..].trim();
    if !end.is_empty() {
        return (first.trim(), end.split('\n').next().unwrap_or(""));
    }
    match name_of(first) {
        (name, "") => name.split_once(": ").map_or((name, ""), |(n, q)| (n.trim(), q.trim())),
        both => both,
    }
}
/// How large that is, beside the name.
pub const TAG: f64 = 0.86;
/// The word or the number at the end of its name, and how wide it is.
pub fn heading_tag(i: &Item) -> f64 {
    let tag = tags(i).0;
    if tag.is_empty() { 0.0 } else { text_width(&tag, heading_size(i) * TAG, Role::Name) + 14.0 }
}
/// Whether that has no room beside the name and stands below it.
pub fn heading_below(i: &Item) -> bool {
    let (name, quiet) = heading(i);
    // Its own number stands at the right as well.
    let own: f64 = i.facts.iter().map(|(n, v)| text_width(if i.facts.len() == 1 { amount(v) } else { format!("{n} {} \u{b7} ", amount(v)) }.as_str(), heading_size(i), Role::Name) + 14.0).sum();
    !quiet.is_empty() && text_width(name, heading_size(i), Role::Name) + text_width(&quiet, 13.5, Role::Words) + 8.0 > i.w - 2.0 * PAD - 8.0 - heading_tag(i) - own
}
pub fn heading_size(i: &Item) -> f64 {
    look().sizes["title"][i.size.word()] * 0.8
}
/// From the top of the frame to what is in it.
pub fn band(section: &Item) -> f64 {
    if section.text.trim().is_empty() { PAD } else { (if heading_below(section) { BAND + 16.0 } else { BAND }) + (heading_size(section) - heading_size(&Item::new("s", Kind::Section))) * look().line_height }
}
/// The name as it stands in the frame.
pub fn title(i: &Item) -> Rect {
    if i.text.trim().is_empty() {
        return Rect::new(i.x, i.y, 0.0, 0.0);
    }
    let high = heading_size(i) * look().line_height;
    Rect::new(i.x + PAD + 4.0, i.y + (band(i) - if heading_below(i) { 16.0 } else { 0.0 } + 3.0 - high) / 2.0, text_width(heading(i).0, heading_size(i), Role::Name).min(i.w - 2.0 * PAD - 8.0), high)
}

/// The name and the quiet words beside it: what no arrow and no other words should lie on.
pub fn name_room(i: &Item) -> Rect {
    let (mut n, quiet) = (crate::look::title(i), heading(i).1);
    if i.snug && n.w > 0.0 && !quiet.is_empty() && !heading_below(i) { n.w += text_width(&quiet, 13.5, Role::Words) + 8.0 }
    n
}

// The numbers beside a title

/// Each as large as this, with its name below it: number, name, and where it ends at the right.
pub const FIGURE: f64 = 24.5;
pub fn figures(i: &Item) -> Vec<(String, String, f64)> {
    if !is_title(i) {
        return vec![];
    }
    let mut end = i.w;
    let mut out: Vec<(String, String, f64)> = i.facts.iter().rev().map(|(name, v)| {
        let at = end;
        end -= text_width(&amount(v), FIGURE, Role::Name).max(text_width(name, 13.5, Role::Words)) + 24.0;
        (amount(v), name.clone(), at)
    }).collect();
    out.reverse();
    out
}
/// How much of a title the numbers take.
pub fn figures_wide(i: &Item) -> f64 {
    i.facts.iter().map(|(name, v)| text_width(&amount(v), FIGURE, Role::Name).max(text_width(name, 13.5, Role::Words)) + 24.0).sum::<f64>()
}

/// The small pill with the words of an arrow.
pub fn pill(words: &str) -> (f64, f64) {
    ((text_width(words, SMALL, Role::Name) + 22.0).ceil(), 21.0)
}

// Short ways: from one thing to the one right below it or beside it

pub type Way = (Vec<(f64, f64)>, (f64, f64));
/// How far from the end of an edge an arrow stays.
const END: f64 = 15.0;
/// So far apart things may stand and still be neighbours that a bent arrow joins.
const NEAR: f64 = 96.0;

/// What an arrow comes from, or goes to.
fn p_id(a: &Item, from: bool) -> &str {
    if from { &a.from } else { &a.to }.as_deref().unwrap_or("")
}
/// Whether the first one is the narrower.
fn narrow_of(a: (f64, f64), b: (f64, f64)) -> bool {
    a.1 - a.0 <= b.1 - b.0
}
/// The arrows of a compact board that need no search: straight on through the middle of the narrower one, or with one bend to each
/// side in the gap between two rows. Everything else is left to `route.rs`.
pub fn short_ways(board: &crate::model::Board) -> std::collections::BTreeMap<String, Way> {
    let mut out = std::collections::BTreeMap::new();
    let mut arrows: Vec<&Item> = board.arrows().filter(|a| a.snug && a.from_row.is_empty() && a.to_row.is_empty()).collect();
    if arrows.is_empty() {
        return out;
    }
    arrows.sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.id.cmp(&b.id)));
    let walls: Vec<&Item> = board.solids().filter(|i| !matches!(i.kind, Kind::Pen | Kind::Legend) && !board.pieces.contains_key(&i.id)).collect();
    let pairs: std::collections::HashSet<(Option<&str>, Option<&str>)> = arrows.iter().map(|a| (a.from.as_deref(), a.to.as_deref())).collect();
    // A box one looks into is a section here.
    let holder = |i: &Item| i.kind == Kind::Section || board.walls.contains(&i.id);
    let mut bends: Vec<(bool, f64, f64, f64, String, String)> = vec![];
    let mut seen: std::collections::HashSet<(&str, &str)> = Default::default();
    let mut ways: Vec<(&Item, bool, Vec<(f64, f64)>, Rect, Rect, f64)> = vec![];
    for a in &arrows {
        let (Some(f), Some(t)) = (a.from.as_deref().and_then(|f| board.get(f)), a.to.as_deref().and_then(|t| board.get(t))) else { continue };
        let (p, q) = (f.rect(), t.rect());
        // Over there and back again: beside each other.
        let back = pairs.contains(&(a.to.as_deref(), a.from.as_deref()));
        let aside = if back { if f.id < t.id { 10.0 } else { -10.0 } } else { 0.0 };
        if !seen.insert((&f.id, &t.id)) {
            continue;
        }
        let both = p.union(&q).grow(4.0);
        let near: Vec<Rect> = walls.iter().filter(|w| w.id != f.id && w.id != t.id && w.rect().touches(&both)).filter(|w| {
            let o = w.rect();
            // Around one of the two, or in one of them.
            let holds = |e: &Rect| holder(w) && o.contains(e);
            let within = |e: &Item| holder(e) && e.rect().contains(&o);
            !holds(&p) && !holds(&q) && !within(f) && !within(t)
        }).map(|w| w.rect()).collect();
        let free = |r: &Rect| !near.iter().any(|o| o.touches(r));
        let line = |a: (f64, f64), b: (f64, f64)| Rect::new(a.0.min(b.0) - 3.0, a.1.min(b.1) - 3.0, (a.0 - b.0).abs() + 6.0, (a.1 - b.1).abs() + 6.0);
        let clear = |w: &[(f64, f64)]| w.windows(2).all(|s| free(&line(s[0], s[1])));
        let mid = |i: &Item, r: &Rect| if i.kind == Kind::Box && i.shape == Shape::Frame { r.y + FRAME / 2.0 } else { r.cy() };
        let size = |r: &Rect, down: bool| if down { (r.x, r.right()) } else { (r.y, r.bottom()) };
        let mut found = None;
        for down in [true, false] {
            // In the numbers of the one direction: how far it goes on, and where across.
            let (first, last) = if down { ((p.y, p.bottom()), (q.y, q.bottom())) } else { ((p.x, p.right()), (q.x, q.right())) };
            let (from, to) = if last.0 >= first.1 + 6.0 { (first.1, last.0) } else if first.0 >= last.1 + 6.0 { (first.0, last.1) } else { continue };
            let (cp, cq) = if down { (p.cx(), q.cx()) } else { (mid(f, &p), mid(t, &q)) };
            let (sp, sq) = (size(&p, down), size(&q, down));
            let at = |along: f64, across: f64| if down { (across, along) } else { (along, across) };
            let inset = |s: (f64, f64)| END.min((s.1 - s.0) / 2.0);
            // One that goes straight leaves the outer end of a side to those that turn, if there is room.
            let span = |by: f64| ((sp.0 + inset(sp).min(by)).max(sq.0 + inset(sq).min(by)), (sp.1 - inset(sp).min(by)).min(sq.1 - inset(sq).min(by)));
            let (low, high) = { let s = ((sp.0 + 34.0).max(sq.0 + END), (sp.1 - 34.0).min(sq.1 - END)); let t = ((sp.0 + END).max(sq.0 + 34.0), (sp.1 - END).min(sq.1 - 34.0)); if s.0 <= s.1 && !narrow_of(sp, sq) { s } else if t.0 <= t.1 && narrow_of(sp, sq) { t } else { span(END) } };
            let narrow = sp.1 - sp.0 <= sq.1 - sq.0;
            if low <= high {
                // Into a section through its middle, where what is in it goes on. Otherwise through that of the narrower one.
                let within = |c: f64| c >= low && c <= high;
                let own = if t.kind == Kind::Section && within(cq) { cq } else if f.kind == Kind::Section && within(cp) { cp } else if narrow { cp } else { cq };
                let mut x = (own + aside).clamp(low, high);
                if down {
                    // To the left, if its words have room at its right only there.
                    let words = if a.text.trim().is_empty() || back { 0.0 } else { pill(&a.text).0 };
                    let end = p.right().max(q.right());
                    if words > 0.0 && x + 9.0 + words > end {
                        x = (end - words - 11.0).clamp(low, high);
                    }
                    // And not through the name of a part it goes into or comes out of.
                    for s in walls.iter().filter(|w| w.kind == Kind::Section && (w.rect().contains(&q) != w.rect().contains(&p)) && w.id != f.id && w.id != t.id) {
                        let n = name_room(s);
                        if n.w <= 0.0 { continue }
                        let free = [n.right() + 9.0, n.x - 9.0].into_iter().filter(|c| *c >= low && *c <= high).min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()));
                        if x > n.x - 6.0 && x < n.right() + 6.0 { x = free.unwrap_or(x) }
                    }
                }
                let way = vec![at(from, x), at(to, x)];
                if clear(&way) {
                    found = Some((down, way));
                    break;
                }
            } else if (to - from).abs() <= NEAR && down {
                let (x1, x2) = if narrow { (cp, cp.clamp(sq.0 + inset(sq), (sq.1 - inset(sq)).max(sq.0 + inset(sq)))) } else { (cq.clamp(sp.0 + inset(sp), (sp.1 - inset(sp)).max(sp.0 + inset(sp))), cq) };
                // Two that turn in the same gap and have nothing in common do not lie on one line.
                let (a0, b0) = (x1.min(x2), x1.max(x2));
                let middle = (from + to) / 2.0;
                let turn = [0.0, -7.0, 7.0].into_iter().find(|o| !bends.iter().any(|b| b.0 == down && (b.1 - middle - o).abs() < 5.0 && b.2 < b0 + 6.0 && b.3 > a0 - 6.0 && b.4 != f.id && b.5 != t.id)).unwrap_or(0.0) + middle;
                let way = vec![at(from, x1), at(turn, x1), at(turn, x2), at(to, x2)];
                if clear(&way) {
                    bends.push((down, turn, a0, b0, f.id.clone(), t.id.clone()));
                    found = Some((down, way));
                    break;
                }
            }
        }
        if let Some((down, way)) = found {
            ways.push((a, down, way, p, q, aside));
        }
    }
    // The words, when it is known where all lines run.
    let lines: Vec<(usize, Rect)> = ways.iter().enumerate().flat_map(|(n, w)| w.2.windows(2).map(move |s| (n, Rect::new(s[0].0.min(s[1].0) - 2.0, s[0].1.min(s[1].1) - 2.0, (s[0].0 - s[1].0).abs() + 4.0, (s[0].1 - s[1].1).abs() + 4.0)))).collect();
    let mut taken: Vec<Rect> = vec![];
    for (n, (a, down, way, p, q, aside)) in ways.iter().enumerate() {
        let silent = a.text.trim().is_empty();
        let (w, h) = if silent { (0.0, 0.0) } else { pill(&a.text) };
        let e = way[way.len() - 1];
        let middle = ((way[0].0 + e.0) / 2.0, (way[0].1 + e.1) / 2.0);
        let spot = |x: f64, y: f64| Rect::new(x - w / 2.0, y - h / 2.0, w, h);
        let mut label = if way.len() == 4 && (way[1].0 - way[2].0).abs() >= w + 20.0 {
            // On the piece that runs across, away from words that are there.
            let at = |t: f64| (way[1].0 + (way[2].0 - way[1].0) * t, way[1].1);
            let room = (w / 2.0 + 8.0) / (way[1].0 - way[2].0).abs();
            [0.5f64, 0.32, 0.68, 0.2, 0.8].into_iter().filter(|t| t.min(1.0 - t) >= room).map(at).find(|p| !taken.iter().any(|t| t.touches(&spot(p.0, p.1)))).unwrap_or(at(0.5))
        } else if *down && silent {
            (e.0, middle.1)
        } else if *down {
            // Beside it, and on it where another one is too near.
            let both = p.union(q);
            let fits = |r: &Rect| r.x >= both.x - 1.0 && r.right() <= both.right() + 1.0 && !lines.iter().any(|(m, l)| *m != n && l.touches(r)) && !taken.iter().any(|t| t.touches(r)) && !walls.iter().any(|w| w.id != p_id(a, true) && w.id != p_id(a, false) && w.kind != Kind::Section && w.rect().touches(r));
            // On a long way also a little higher or lower.
            let long = e.1 - way[0].1;
            let heights: &[f64] = if long.abs() > 44.0 { &[0.5, 0.3, 0.7] } else { &[0.5] };
            // There and back have their words at the outer side of each.
            let sides = if *aside < 0.0 { [e.0 - 9.0 - w / 2.0, e.0 + 9.0 + w / 2.0] } else { [e.0 + 9.0 + w / 2.0, e.0 - 9.0 - w / 2.0] };
            heights.iter().flat_map(|t| sides.map(|x| (x, way[0].1 + long * t))).find(|p| fits(&spot(p.0, p.1))).unwrap_or((e.0, middle.1 - 5.0 * long.signum()))
        } else {
            (middle.0 - 4.0 * (e.0 - way[0].0).signum(), middle.1 + if *aside == 0.0 { 0.0 } else { aside.signum() * (h / 2.0 - 4.0) })
        };
        label = ((label.0 * 100.0).round() / 100.0, (label.1 * 100.0).round() / 100.0);
        if !a.text.trim().is_empty() {
            taken.push(spot(label.0, label.1));
        }
        out.insert(a.id.clone(), (way.clone(), label));
    }
    out
}
