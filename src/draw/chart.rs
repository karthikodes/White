//! Charts, as `src/plot.rs` laid them out: `web/src/draw-chart.ts` draws the same on the page.

use super::*;
use crate::plot::{Label, Mark, plan};

/// A bar that is round at one of its sides (1 top, 2 right, 3 bottom, 4 left), at none or at all of them.
fn bar(at: &[f64], round: f64) -> String {
    let (x, y, w, h, side) = (at[0], at[1], at[2], at[3], at[4] as i32);
    let most = match side { 1 | 3 => (w / 2.0).min(h), 2 | 4 => (h / 2.0).min(w), 0 => 0.0, _ => w.min(h) / 2.0 };
    let r = (if side == 5 { round + 3.0 } else { round }).min(most).max(0.0);
    let on = |sides: &[i32]| if sides.contains(&side) || side > 4 { r } else { 0.0 };
    let (a, b, c, d) = (on(&[1, 4]), on(&[1, 2]), on(&[2, 3]), on(&[3, 4]));
    let turn = |r: f64, dx: f64, dy: f64| if r > 0.0 { format!("a{0} {0} 0 0 1 {1} {2}", n(r), n(dx * r), n(dy * r)) } else { String::new() };
    format!("M{} {}H{}{}V{}{}H{}{}V{}{}z", n(x + a), n(y), n(x + w - b), turn(b, 1.0, 1.0), n(y + h - c), turn(c, -1.0, 1.0), n(x + d), turn(d, -1.0, -1.0), n(y + a), turn(a, 1.0, -1.0))
}
/// A part of a ring, with a thin gap to its neighbours.
fn arc(at: &[f64]) -> String {
    let (x, y, outer, inner, from, to, alone) = (at[0], at[1], at[2], at[3], at[4], at[5], at[6]);
    let turn = std::f64::consts::TAU;
    let p = |r: f64, v: f64| format!("{} {}", n(x + r * v.sin()), n(y - r * v.cos()));
    if alone > 0.0 {
        let round = |r: f64, way: i32| format!("M{0}A{1} {1} 0 0 {way} {2}A{1} {1} 0 0 {way} {0}z", p(r, 0.0), n(r), p(r, turn / 2.0));
        return round(outer, 1) + &round(inner, 0);
    }
    let gap = |r: f64| (1.6 / r).min((to - from) * turn / 2.2);
    let (a, b) = (from * turn, to * turn);
    let big = i32::from(b - a > turn / 2.0);
    format!("M{}A{r} {r} 0 {big} 1 {}L{}A{q} {q} 0 {big} 0 {}z", p(outer, a + gap(outer)), p(outer, b - gap(outer)), p(inner, b - gap(inner)), p(inner, a + gap(inner)), r = n(outer), q = n(inner))
}
fn path(at: &[f64], closed: bool) -> String {
    through(&at.chunks(2).map(|p| (p[0], p[1])).collect::<Vec<_>>(), closed)
}

fn mark(out: &mut String, m: &Mark, ink: &str, paint: &Paint) {
    let at = &m.at;
    let line = |out: &mut String, d: String, color: &str, width: f64, more: &str| {
        let _ = write!(out, "<path d=\"{d}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\"{more}/>", n(width));
    };
    const ROUND: &str = " stroke-linecap=\"round\" stroke-linejoin=\"round\"";
    let mut fill = |d: String, more: &str| {
        let _ = write!(out, "<path d=\"{d}\" fill=\"{ink}\"{more}/>");
    };
    match m.what {
        "bar" if at[2] > 0.0 && at[3] > 0.0 => fill(bar(at, paint.chart.round), ""),
        "chip" => fill(bar(&[at[0], at[1], at[2], at[2], 6.0], at[2] * 0.29), ""),
        "wash" => fill(path(at, true), " fill-opacity=\"0.12\""),
        "arc" => fill(arc(at), " fill-rule=\"evenodd\""),
        "dash" => line(out, path(at, false), ink, 3.0, ROUND),
        "line" => line(out, path(at, false), ink, 2.6, ROUND),
        "rule" => line(out, path(at, false), &paint.between, 1.0, ""),
        "goal" => line(out, path(at, false), &paint.second, 1.5, " stroke-dasharray=\"6 4\""),
        "dot" => {
            let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{ink}\" stroke=\"{}\" stroke-width=\"2\"/>", n(at[0]), n(at[1]), n(at[2]), paint.board);
        }
        "arrow" => icon_path(out, ["M12 21V3M5 10l7-7 7 7", "M3 12h18M14 5l7 7-7 7", "M12 3v18M5 14l7 7 7-7"][at[3] as usize], at[0], at[1], at[2], ink),
        _ => {}
    }
}
fn label(out: &mut String, l: &Label, font: Font, paint: &Paint) {
    let (f, scale, lower) = paint.face_at(font, l.role, l.bold);
    let size = l.size * scale;
    let wide = l.text.chars().map(|c| f.letter(c)).sum::<f64>() * size;
    let color = paint.chart_ink(&l.ink);
    let _ = write!(out, "<text x=\"{}\" y=\"{}\" font-size=\"{}\" {} fill=\"{color}\" xml:space=\"preserve\">{}</text>", n(l.x - wide * l.side), n(stands(f, size, l.y - l.size / 2.0 + lower * l.size, l.size)), n(size), family(f), escape(&l.text));
}

/// Why there is no chart, in its place.
fn fault(out: &mut String, item: &Item, why: &str, paint: &Paint) {
    let top = crate::rich::height(&crate::plot::name_rows(item, &crate::table::read(&item.text).0));
    let (f, scale) = paint.face(item.font, crate::look::Role::Words, false);
    let size = 13.5 * scale;
    let mut lines = vec![String::from("This chart cannot be drawn:")];
    for w in why.split_whitespace() {
        let last = lines.last_mut().unwrap();
        if last.chars().chain(" ".chars()).chain(w.chars()).map(|c| f.letter(c)).sum::<f64>() * size > item.w && !last.is_empty() { lines.push(w.into()) } else { last.push_str(&format!(" {w}")) }
    }
    for (k, l) in lines.iter().enumerate().take(((item.h - top) / 19.0).max(1.0) as usize) {
        let _ = write!(out, "<text x=\"0\" y=\"{}\" font-size=\"{}\" {} fill=\"{}\">{}</text>", n(top + 20.0 + k as f64 * 19.0), n(size), family(f), paint.second, escape(l));
    }
}

pub(super) fn chart(out: &mut String, item: &Item, r: &Rect, paint: &Paint) {
    let p = plan(item);
    // One series takes the colour of the item, otherwise its name does.
    let one = p.marks.iter().any(|m| m.ink == "one");
    let first = if item.color == "ink" || one { paint.text.clone() } else { paint.words(&item.color) };
    for row in &crate::plot::name_rows(item, &crate::table::read(&item.text).0) {
        write_row(out, item, row, (r.x, r.y + row.y, r.w), false, Inks { first: &first, second: &paint.second, plate: true, strong: &first }, paint);
    }
    super::snug::beside(out, item, &crate::plot::name_rows(item, &crate::table::read(&item.text).0), r, paint);
    let _ = write!(out, "<g transform=\"translate({} {})\">", n(r.x), n(r.y));
    if crate::echarts::is(item) {
        match &*crate::echarts::svg(item, paint) {
            Ok(svg) => out.push_str(svg),
            Err(why) => fault(out, item, why, paint),
        }
        out.push_str("</g>");
        return;
    }
    for m in &p.marks {
        let ink = if m.ink == "one" && item.color != "ink" { paint.stroke(&item.color) } else { paint.chart_ink(&m.ink) };
        mark(out, m, &ink, paint);
    }
    p.labels.iter().for_each(|l| label(out, l, item.font, paint));
    out.push_str("</g>");
}
