//! Things that are laid out the compact way. `web/src/draw-snug.ts` paints the same.

use super::{Inks, Row, badge, body, escape, family, icon_path, n, outline, seen_through, signs, stands, write_row};
use crate::look::{Role, look, text_width};
use crate::model::{Font, Item, Kind, Rect, Shape, Size, Style};
use crate::paint::{Body, Paint, ink_on};
use crate::rich;
use crate::snug::{self, DISC, FIGURE, FRAME, SMALL};
use std::fmt::Write;

/// Bold words of one line that begin at `x`, or end there. Measured with the letters of this look, and squeezed into `room`.
#[allow(clippy::too_many_arguments)]
fn line(out: &mut String, words: &str, x: f64, (y, high): (f64, f64), (size, room): (f64, f64), end: bool, role: Role, color: &str, paint: &Paint) -> f64 {
    let (f, scale, low) = paint.face_at(Font::Plain, role, false);
    let wide = words.chars().map(|c| f.letter(c)).sum::<f64>() * size * scale;
    let k = (room / wide.max(1.0)).min(1.0);
    let at = if end { x - wide * k } else { x };
    let _ = write!(out, "<text x=\"{}\" y=\"{}\" font-size=\"{}\" {} fill=\"{color}\" xml:space=\"preserve\">{}</text>", n(at), n(stands(f, size * scale * k, y + low * size, high)), n(size * scale * k), family(f), escape(words));
    wide * k
}
/// A word on a ground of its own.
pub fn pill(out: &mut String, words: &str, r: &Rect, (back, ink): (&str, &str), paint: &Paint) {
    let edge = if paint.drawn { format!(" stroke=\"{}\" stroke-width=\"1.4\"", paint.text) } else { String::new() };
    let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{back}\"{edge}/>", n(r.x), n(r.y), n(r.w), n(r.h), n(r.h / 2.0));
    let w = text_width(words, SMALL, Role::Name).min(r.w - 10.0);
    let (f, scale, _) = paint.face_at(Font::Plain, Role::Name, false);
    let own = words.chars().map(|c| f.letter(c)).sum::<f64>() * SMALL * scale;
    let k = (w.max(1.0) * 1.04 / own.max(1.0)).min(1.0);
    line(out, words, r.cx() - own * k / 2.0, (r.y, r.h), (SMALL, r.w - 8.0), false, Role::Name, ink, paint);
}
/// The strong colour of a thing, and what can be read on it. On a body that is full of it, the other way round.
pub fn strong(item: &Item, paint: &Paint) -> (String, String) {
    let (c, ink) = paint.strong(color_of(item));
    if item.style == Style::Fill && item.color != "ink" && !paint.deep.base.is_empty() { (ink, c) } else { (c, ink) }
}
/// Steps without a colour get one each, so that one finds them again.
const TURN: [&str; 5] = ["teal", "blue", "yellow", "violet", "green"];
pub fn color_of(item: &Item) -> &str {
    if item.color != "ink" {
        return &item.color;
    }
    match item.no.split('/').next().and_then(|k| k.parse::<usize>().ok()) {
        Some(k) if item.style == Style::Bare => TURN[(k.max(1) - 1) % TURN.len()],
        _ => "ink",
    }
}

/// A box or a note: the disc, the words, and what stands at the right.
pub fn row(out: &mut String, item: &Item, r: &Rect, b: &Body, paint: &Paint) {
    if let Some((k, n, pane)) = snug::card_line(item) {
        return card_line(out, item, r, (k == 1, k == n, pane), paint);
    }
    let (left, right, above, below) = crate::look::sides(item);
    let bare = item.style == Style::Bare;
    let (first, second) = if bare { (&paint.text, &paint.second) } else { (&b.text, &b.second) };
    if snug::has_disc(item) {
        let (x, y) = snug::disc_at(item);
        // In a list a line leads from one to the next.
        if let Some((k, all)) = item.no.split_once('/').and_then(|(k, all)| Some((k.parse::<u32>().ok()?, all.parse::<u32>().ok()?))) {
            let gap = DISC / 2.0 + 3.0;
            for (from, to) in [(r.y, y - gap), (y + gap, r.bottom())].into_iter().enumerate().filter(|(n, _)| if *n == 0 { k > 1 } else { k < all }).map(|(_, l)| l) {
                let _ = write!(out, "<path d=\"M{} {}V{}\" stroke=\"{}\" stroke-width=\"2\"/>", n(x), n(from), n(to), paint.rule);
            }
        }
        let sign = signs(item).first().copied();
        let (back, ink) = if paint.hurting(item) { (paint.hurts.edge.clone(), ink_on(&paint.hurts.edge).to_string()) } else { strong(item, paint) };
        let edge = if paint.drawn { format!(" stroke=\"{}\" stroke-width=\"1.4\"", paint.text) } else { String::new() };
        let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{back}\"{edge}/>", n(x), n(y), n(DISC / 2.0));
        match sign {
            Some(s) if item.no.is_empty() => icon_path(out, s, x, y, DISC * 0.58, &ink),
            _ => {
                let words = item.no.split('/').next().unwrap_or("");
                let (f, scale, _) = paint.face_at(Font::Plain, Role::Name, false);
                let w = words.chars().map(|c| f.letter(c)).sum::<f64>() * 14.0 * scale;
                line(out, words, x - w / 2.0, (y - 12.0, 24.0), (14.0, 30.0), false, Role::Name, &ink, paint);
            }
        }
    }
    if let Some((words, is_pill, w)) = snug::aside(item) {
        let end = r.right() - if bare { 2.0 } else { 16.0 };
        if is_pill {
            let (back, ink) = strong(item, paint);
            pill(out, &words, &Rect::new(end - w, r.cy() - 10.5, w, 21.0), (&back, &ink), paint);
        } else {
            let size = snug::value_size(item);
            line(out, &words, end, (r.cy() - size * 0.62, size * 1.24), (size, w * 1.02), true, Role::Name, first, paint);
            if let Some(n) = snug::aside_name(item) {
                line(out, n, end - w, (r.cy() - size * 0.62 + (size - 13.5) * 0.35, size * 1.24), (13.5, w), false, Role::Words, second, paint);
            }
        }
    }
    if item.text.trim().is_empty() {
        return;
    }
    let room = r.w - left - right;
    let rows = rich::rows(item, room);
    let start = r.y + above + ((r.h - above - below - rich::height(&rows)) / 2.0).max(0.0);
    // A note is quiet, and what is bold in it is not.
    let quiet = item.kind == Kind::Note && item.color == "ink" && item.meaning.is_none();
    let inks = Inks { first: if quiet { second } else { first }, second, plate: bare || item.style != Style::Fill, strong: first };
    for line in &rows {
        write_row(out, item, line, (r.x + left, start + line.y, room), item.align.unwrap_or(crate::model::Align::Left), inks, paint);
    }
}

/// One line of a card with several notes. The first and the last one have the round corners of the card.
fn card_line(out: &mut String, item: &Item, r: &Rect, (first, last, pane): (bool, bool, bool), paint: &Paint) {
    if pane {
        let (fill, _, edge) = paint.pane("ink");
        let (x, y, w, h, c) = (r.x, r.y, r.w, r.h, paint.section.radius.min(r.h / 2.0));
        let half = paint.section.width / 2.0;
        let (a, b) = (if first { c } else { 0.0 }, if last { c } else { 0.0 });
        let d = format!("M{} {}a{a} {a} 0 0 1 {a} -{a}H{}a{a} {a} 0 0 1 {a} {a}V{}a{b} {b} 0 0 1 -{b} {b}H{}a{b} {b} 0 0 1 -{b} -{b}z", n(x), n(y + a), n(x + w - a), n(y + h - b), n(x + b), a = n(a), b = n(b));
        let _ = write!(out, "<path d=\"{d}\" {}/>", if fill.is_empty() { "fill=\"none\"".into() } else { seen_through(&fill, "fill") });
        let (l, t, right, bottom) = (x + half, y + if first { half } else { 0.0 }, x + w - half, y + h - if last { half } else { 0.0 });
        let e = match (first, last) {
            (true, true) => format!("M{} {}a{c} {c} 0 0 1 {c} -{c}H{}a{c} {c} 0 0 1 {c} {c}V{}a{c} {c} 0 0 1 -{c} {c}H{}a{c} {c} 0 0 1 -{c} -{c}z", n(l), n(t + c), n(right - c), n(bottom - c), n(l + c), c = n(c)),
            (true, false) => format!("M{} {}V{}a{c} {c} 0 0 1 {c} -{c}H{}a{c} {c} 0 0 1 {c} {c}V{}", n(l), n(bottom), n(t + c), n(right - c), n(bottom), c = n(c)),
            (false, true) => format!("M{} {}V{}a{c} {c} 0 0 0 {c} {c}H{}a{c} {c} 0 0 0 {c} -{c}V{}", n(l), n(t), n(bottom - c), n(right - c), n(t), c = n(c)),
            _ => format!("M{} {}V{}M{} {}V{}", n(l), n(t), n(bottom), n(right), n(t), n(bottom)),
        };
        let _ = write!(out, "<path d=\"{e}\" fill=\"none\" {} stroke-width=\"{}\"/>", seen_through(&edge, "stroke"), n(paint.section.width));
    }
    let (left, right, above, _) = crate::look::sides(item);
    let room = r.w - left - right;
    let rows = rich::rows(item, room);
    let high = rows.first().map_or(18.0, |l| l.size * look().line_height);
    let (x, y) = (r.x + left - 13.5, r.y + above + high / 2.0);
    match signs(item).first() {
        Some(s) => icon_path(out, s, x, y, 14.5, if paint.hurting(item) { &paint.coral } else { &paint.second }),
        None => { let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"2.6\" fill=\"{}\"/>", n(x), n(y), paint.second); }
    }
    let first = if item.color == "ink" { paint.second.clone() } else { paint.words(&item.color) };
    for l in &rows {
        write_row(out, item, l, (r.x + left, r.y + above + l.y, room), crate::model::Align::Left, Inks { first: &first, second: &paint.second, plate: true, strong: &paint.text }, paint);
    }
}

/// A pane with its name in it.
pub fn section(out: &mut String, item: &Item, r: &Rect, paint: &Paint) {
    let (mut top, mut low, mut edge) = paint.pane(&item.color);
    if !item.fill.is_empty() {
        (top, low) = (super::own_color(&item.fill, false, paint), super::own_color(&item.fill, false, paint));
    }
    let own = crate::free::Pen::of(&item.line);
    let width = own.as_ref().map_or(paint.section.width, |p| p.width);
    if let Some(p) = &own {
        edge = super::own_color(&p.color, true, paint);
    } else if item.line == "none" {
        edge = "none".into();
    }
    let dash = if item.style == Style::Dashed || item.state == Some(crate::model::Status::Later) || own.is_some_and(|p| !p.dash.is_empty()) { " stroke-dasharray=\"6 5\"" } else { "" };
    if item.style != Style::Bare {
        let d = if paint.drawn { super::through(&super::by_hand(&super::corners(item.kind, item.shape, r, paint), true, super::seed(&item.id), 1.2), true) } else { outline(item.kind, item.shape, r, width / 2.0, paint) };
        let fill = if top.is_empty() { "fill=\"none\"".to_string() } else if top == low { seen_through(&top, "fill") } else {
            let stop = |c: &str| format!("stop-color=\"{}\" stop-opacity=\"{}\"", &c[..7], n(u8::from_str_radix(c.get(7..9).unwrap_or("FF"), 16).unwrap_or(255) as f64 / 255.0));
            let _ = write!(out, "<linearGradient id=\"p-{0}\" x2=\"0\" y2=\"1\"><stop {1}/><stop offset=\"1\" {2}/></linearGradient>", item.id, stop(&top), stop(&low));
            format!("fill=\"url(#p-{})\"", item.id)
        };
        let _ = write!(out, "<path d=\"{d}\" {fill} {} stroke-width=\"{}\"{dash}/>", seen_through(&edge, "stroke"), n(width));
    }
    let (name, quiet) = snug::heading(item);
    if name.is_empty() {
        return;
    }
    let (t, size) = (snug::title(item), snug::heading_size(item));
    let color = if item.color == "ink" { paint.text.clone() } else { paint.words(&item.color) };
    let wide = line(out, name, t.x, (t.y, t.h), (size, r.right() - snug::PAD - t.x - snug::heading_tag(item)), false, Role::Name, &color, paint);
    let tag = snug::tags(item).0;
    if !tag.is_empty() {
        line(out, &tag, r.right() - snug::PAD - 4.0, (t.y, t.h), (size * snug::TAG, r.w * 0.6), true, Role::Name, &color, paint);
    }
    if snug::heading_below(item) {
        line(out, &quiet, t.x, (t.bottom() - 1.0, 13.5 * look().line_height), (13.5, r.right() - snug::PAD - t.x), false, Role::Words, &paint.second, paint);
        return;
    }
    let room = r.right() - snug::PAD - 4.0 - (t.x + wide + 8.0) - snug::heading_tag(item);
    if !quiet.is_empty() && room > 30.0 {
        line(out, &quiet, t.x + wide + 8.0, (t.y + size * 0.07, t.h), (13.5, room), false, Role::Words, &paint.second, paint);
    }
}

/// A small picture of something that goes in or comes out, with its name below.
pub fn frame(out: &mut String, item: &Item, r: &Rect, paint: &Paint) {
    let p = Rect::new(r.x, r.y, r.w, FRAME.min(r.h));
    let b = paint.body(item);
    let one = Item { kind: Kind::Box, shape: Shape::Rounded, ..item.clone() };
    body(out, (one.kind, one.shape), &p, &Body { top: if b.dash { String::new() } else { b.top.clone() }, low: if b.dash { String::new() } else { b.low.clone() }, edge: if b.dash { paint.second.clone() } else { b.edge.clone() }, light: String::new(), shadow: vec![], ..b.clone() }, &item.id, paint);
    let color = if item.color == "ink" { if b.dash { &paint.second } else { &paint.text } } else { &paint.words(&item.color) };
    match signs(item).first() {
        Some(s) => icon_path(out, s, p.cx(), p.cy(), 27.0, color),
        None if b.dash => {
            let (f, scale, _) = paint.face_at(Font::Plain, Role::Name, false);
            line(out, "?", p.cx() - f.letter('?') * 26.0 * scale / 2.0, (p.y, p.h), (26.0, 60.0), false, Role::Name, color, paint);
        }
        None => { let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"8.5\" fill=\"{color}\"/>", n(p.cx()), n(p.cy())); }
    }
    let rows: Vec<Row> = rich::rows(item, r.w - 4.0);
    for l in &rows {
        write_row(out, item, l, (r.x + 2.0, p.bottom() + 5.0 + l.y, r.w - 4.0), crate::model::Align::Center, Inks { first: &paint.second, second: &paint.second, plate: true, strong: &paint.text }, paint);
    }
}

/// Words on the ground: a title with its numbers beside it, a heading, or a quiet line.
pub fn text(out: &mut String, item: &Item, r: &Rect, paint: &Paint) {
    if crate::compact::hidden(item) {
        return;
    }
    let large = matches!(item.size, Size::L | Size::Xl);
    let own = if item.color == "ink" { paint.text.clone() } else { paint.words(&item.color) };
    let first = if large || item.color != "ink" { &own } else { &paint.second };
    let room = r.w - if snug::is_title(item) { snug::figures_wide(item) } else { 0.0 };
    let rows = rich::rows(item, room);
    let side = item.align.unwrap_or(crate::model::Align::Left);
    let high = rich::height(&rows);
    let start = if snug::is_title(item) { r.y + (r.h - high) } else { r.y };
    for l in &rows {
        write_row(out, item, l, (r.x, start + l.y, room), side, Inks { first, second: &paint.second, plate: true, strong: &own }, paint);
    }
    for (v, name, end) in snug::figures(item) {
        let l = look().line_height;
        line(out, &name, r.x + end, (r.bottom() - 13.5 * l, 13.5 * l), (13.5, 400.0), true, Role::Words, &paint.second, paint);
        line(out, &v, r.x + end, (r.bottom() - (13.5 + FIGURE) * l - 1.0, FIGURE * l), (FIGURE, 400.0), true, Role::Name, &own, paint);
    }
}

/// What the numbers in a section come to, at the end of its name.
pub fn total(out: &mut String, item: &Item, words: &str, q: &Rect, over: bool, paint: &Paint) {
    let color = if over { paint.hurts.edge.clone() } else if item.color == "ink" { paint.text.clone() } else { paint.words(&item.color) };
    line(out, words, q.right(), (q.y, q.h), (snug::heading_size(item), q.w * 1.04), true, Role::Name, &color, paint);
}
/// The ground of the words on an arrow, and their colour.
pub fn pill_colors(color: &str, paint: &Paint) -> (String, String) {
    if color != "ink" { paint.strong(color) } else if paint.deep.pill.is_empty() { let b = paint.body(&Item { style: Style::Fill, ..Item::new("p", Kind::Box) }); (b.top[..7].to_string(), b.text) } else { (paint.deep.pill.clone(), paint.deep.pill_ink.clone()) }
}
/// The words of an arrow, beside it.
pub fn label(out: &mut String, item: &Item, (x, y): (f64, f64), paint: &Paint) {
    let (w, h) = snug::pill(&item.text);
    let r = Rect::new(x - w / 2.0, y - h / 2.0, w, h);
    let (back, ink) = pill_colors(&item.color, paint);
    pill(out, &item.text.replace('\n', " "), &r, (&back, &ink), paint);
    for sign in signs(item) {
        badge(out, sign, r.x - 9.0, y, 22.0, &paint.badge(item), paint);
    }
}
/// The pane behind a table or a chart that stands by itself.
pub fn card(out: &mut String, item: &Item, paint: &Paint) {
    let c = crate::compact::CARD;
    let r = Rect::new(item.x - c.0, item.y - c.1, item.w + 2.0 * c.0, item.h + 2.0 * c.1);
    section(out, &Item { kind: Kind::Section, text: String::new(), style: Style::Fill, color: if crate::chart::is(item) { "ink".into() } else { item.color.clone() }, ..item.clone() }, &r, paint);
}
/// The hues of the columns of a table, and of parts nobody has given a colour.
pub const HUES: [&str; 6] = ["teal", "blue", "violet", "green", "orange", "yellow"];

/// A table that is read by itself: numbers at the right, the best of them lifted, bars for differences, cells in the hue of their column.
pub fn table(out: &mut String, item: &Item, r: &Rect, g: &crate::table::Grid, w: &crate::wise::Wise, paint: &Paint) {
    let (px, py) = crate::table::padding(item, w.tiles);
    let block = |out: &mut String, q: &Rect, round: f64, color: &str| { let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" {}/>", n(q.x), n(q.y), n(q.w), n(q.h), n(round), seen_through(color, "fill")); };
    let cell = |k: usize, c: usize| Rect::new(r.x + g.xs[c], r.y + g.ys[k], g.xs[c + 1] - g.xs[c], g.ys[k + 1] - g.ys[k]);
    let line = |k: usize| Rect::new(r.x, r.y + g.ys[k], r.w, g.ys[k + 1] - g.ys[k]);
    let mark = if paint.deep.pill.is_empty() { paint.tone("yellow")[..7].to_string() } else if paint.dark { paint.deep.pill.clone() } else { paint.tone("blue")[..7].to_string() };
    let (good, bad) = (paint.words("green"), paint.words("red"));
    // Under everything: what is one's own, and colours that somebody has given.
    for k in (0..g.cells.len()).filter(|k| w.own_rows[*k]) {
        block(out, &line(k).grow(-1.0), 7.0, &format!("{mark}{}", if paint.dark { "1C" } else { "17" }));
    }
    if let Some(c) = w.own_column {
        let top = cell(0, c);
        block(out, &Rect::new(top.x, top.y, top.w, r.y + g.ys[g.cells.len()] - top.y), 7.0, &format!("{mark}{}", if paint.dark { "17" } else { "12" }));
    }
    for (k, row) in g.tints.iter().enumerate() {
        for (c, t) in row.iter().enumerate() {
            if let Some(t) = t.as_ref().filter(|t| !matches!(t.as_str(), "aim" | "hurts")) {
                block(out, &cell(k, c), 0.0, &paint.wash(t));
            }
        }
    }
    for (k, y) in g.ys.iter().enumerate().skip(1).take(if w.tiles { 0 } else { g.cells.len().saturating_sub(1) }) {
        let _ = write!(out, "<path d=\"M{} {}h{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>", n(r.x), n(r.y + y), n(r.w), if k == 1 { &paint.under_head } else { &paint.between }, if k == 1 { 1.4 } else { 1.0 });
    }
    let all = crate::table::read(&item.text).1;
    for (k, row) in g.cells.iter().enumerate() {
        for (c, words) in row.iter().enumerate() {
            let q = cell(k, c);
            let hue = HUES[(c.max(1) - 1) % HUES.len()];
            let own = crate::table::tint(&all[k][c]).1.filter(|t| k > 0 && c > 0 && !matches!(t.as_str(), "aim" | "hurts"));
            let mut color = own.map_or(paint.text.clone(), |t| paint.words(&t));
            let mut strong = paint.text.clone();
            let mut side = g.sides[k][c];
            if w.tiles && k > 0 && c > 0 {
                let t = Rect::new(q.x + 2.5, q.y + 2.5, q.w - 5.0, q.h - 5.0);
                if w.quiet[k][c] {
                    let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"4 4\"/>", n(t.x), n(t.y), n(t.w), n(t.h), paint.rule);
                    side = crate::table::Side::Center;
                } else {
                    let one = Item { color: hue.into(), ..Item::new("t", Kind::Box) };
                    let b = Body { light: String::new(), shadow: vec![], width: 1.0, ..paint.body(&one) };
                    let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" {} {} stroke-width=\"1\"/>", n(t.x), n(t.y), n(t.w), n(t.h), seen_through(&b.low, "fill"), seen_through(&b.edge, "stroke"));
                    (color, strong) = (b.second.clone(), b.text.clone());
                }
            }
            if w.quiet[k][c] {
                color = paint.second.clone();
            } else if w.best[k][c] {
                color = good.clone();
            } else if k == 0 && w.tiles && c > 0 {
                color = paint.words(hue);
            } else if k == 0 {
                color = if w.own_column == Some(c) { paint.text.clone() } else { paint.head.clone() };
            } else if let Some((most, below, above)) = w.bars[c] {
                let v = crate::chart::number(crate::table::tint(&all[k][c]).0.trim_start_matches(['+', '-', '\u{2212}']), false).map_or(0.0, |r| r.v) * if crate::table::tint(&all[k][c]).0.starts_with(['-', '\u{2212}']) { -1.0 } else { 1.0 };
                let ink = if v < 0.0 { &bad } else { &good };
                // The numbers stand before their bars, and zero in the middle if there are both.
                let room = crate::table::DIFFERENCE - 4.0;
                let from = q.right() - px - room;
                let (zero, per) = if below && above { (from + room / 2.0, room / 2.0) } else if below { (q.right() - px, room) } else { (from, room) };
                let long = (v.abs() / most.max(1e-9) * per).max(1.5);
                block(out, &Rect::new(if v < 0.0 { zero - long } else { zero }, q.cy() - 4.0, long, 8.0), if long > 6.0 { 4.0 } else { 0.0 }, ink);
                if below && above {
                    block(out, &Rect::new(zero - 0.5, q.y + 4.0, 1.0, q.h - 8.0), 0.0, &paint.rule);
                }
                color = if v == 0.0 { paint.second.clone() } else { ink.clone() };
            }
            let high = rich::height(words);
            for l in words {
                let room = q.w - 2.0 * px - if w.bars[c].is_some() { crate::table::DIFFERENCE } else { 0.0 };
                let over = if side == crate::table::Side::Right && !l.listed { (room - l.w).max(0.0) } else { 0.0 };
                let bold = w.best[k][c] || k > 0 && w.own_column == Some(c) && !w.quiet[k][c] || k == 0 && w.tiles || w.bars[c].is_some() && k > 0;
                let l = if bold { &Row { role: Role::Name, ..l.clone() } } else { l };
                let l = if k == 0 && !bold { &Row { role: Role::Words, ..l.clone() } } else { l };
                let y = if w.tiles { q.y + ((q.h - high) / 2.0).max(py) } else { q.y + py };
                write_row(out, item, l, (r.x + g.xs[c] + px + over, y + l.y, room - over), if side == crate::table::Side::Center { crate::model::Align::Center } else { crate::model::Align::Left }, Inks { first: &color, second: &paint.second, plate: true, strong: &strong }, paint);
            }
        }
    }
}
/// What stands small beside the name of a table or a chart: `On time (in percent)`.
pub fn beside(out: &mut String, item: &Item, name: &[Row], r: &Rect, paint: &Paint) {
    let words = crate::table::read(&item.text).0;
    let (quiet, Some(last)) = (snug::name_of(&words).1, name.last()) else { return };
    let x = last.w + 8.0;
    if item.snug && !quiet.is_empty() && r.w - x > 30.0 {
        line(out, quiet, r.x + x, (r.y + last.y + 1.2, last.size * look().line_height), (13.5, r.w - x), false, Role::Words, &paint.second, paint);
    }
}
