//! Things of the compact way on a slide: words from the left, numbers at the right, steps in their discs, names in their frames. Each is a
//! shape or a line of words of PowerPoint itself, at the place it has on the board (`draw/snug.rs`).

use super::outline;
use super::slides::{Drawing, color_of, drawn, round};
use super::esc;
use crate::look::{Role, look, text_width};
use crate::model::{Item, Kind, Rect, Style};
use crate::snug::{self, DISC, FRAME};
use std::fmt::Write;

/// Whether a thing is drawn here.
pub fn is(i: &Item) -> bool {
    i.snug && (snug::is_row(i) || i.kind == Kind::Section || snug::is_title(i) || i.kind == Kind::Box && i.shape == crate::model::Shape::Frame)
}

/// One run of words: the words, how large, which colour, and whether it is bold.
type Run<'a> = (&'a str, f64, &'a str, bool);

impl Drawing<'_> {
    fn shape(&mut self, r: &Rect, name: &str, geometry: &str, fill: &str, edge: (&str, f64, bool)) {
        self.next += 1;
        let paint = if fill.is_empty() { "<a:noFill/>".to_string() } else { format!("<a:solidFill>{}</a:solidFill>", color_of(fill)) };
        let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{name}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{geometry}{paint}{}</p:spPr></p:sp>", self.next, self.at(r, ""), self.line(edge.0, edge.1, edge.2, ""));
    }
    /// Words in one line, from the left, from the right or in the middle.
    pub fn say(&mut self, r: &Rect, name: &str, side: &str, runs: &[Run]) {
        self.next += 1;
        let words: String = runs.iter().filter(|r| !r.0.is_empty()).map(|(t, size, color, bold)| format!("<a:r><a:rPr lang=\"en\" sz=\"{}\"{}><a:solidFill>{}</a:solidFill></a:rPr><a:t>{}</a:t></a:r>", self.letters(*size), if *bold { " b=\"1\"" } else { "" }, color_of(color), esc(t))).collect();
        let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{name}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/><a:p><a:pPr algn=\"{side}\"/>{words}</a:p></p:txBody></p:sp>", self.next, self.at(r, ""));
    }
    fn icon(&mut self, d: &str, x: f64, y: f64, size: f64, color: &str) {
        let r = Rect::new(x - size / 2.0, y - size / 2.0, size, size);
        self.next += 1;
        let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"Icon\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/>{}</p:spPr></p:sp>", self.next, self.at(&r, ""), drawn(&[(d.to_string(), false)], &Rect::new(0.0, 0.0, 24.0, 24.0), self.size(&r), &[]), self.line(color, 1.5, false, "<a:round/>"));
    }
    /// The ground of a table or of a card of notes.
    pub fn card(&mut self, r: &Rect) {
        let (fill, _, edge) = self.paint.pane("ink");
        self.shape(r, "Card", &round(14.0 / r.w.min(r.h)), &fill, (&edge, 1.0, false));
    }

    pub fn compact(&mut self, i: &Item, name: &str) -> bool {
        let r = i.rect();
        if !is(i) {
            return false;
        }
        match i.kind {
            Kind::Section => self.part(i, name),
            Kind::Text => self.heading(i, name),
            _ if i.shape == crate::model::Shape::Frame => {}
            _ => return self.row(i, &r),
        }
        true
    }
    /// The name, what is quiet beside it, and the number at the right. The frame itself is drawn like any other.
    fn part(&mut self, i: &Item, name: &str) {
        let (words, quiet) = snug::heading(i);
        if words.is_empty() {
            return;
        }
        let (t, size) = (snug::title(i), snug::heading_size(i));
        let color = if i.color == "ink" { self.paint.text.clone() } else { self.paint.words(&i.color) };
        let second = self.paint.second.clone();
        let line = Rect::new(t.x, t.y, i.w - 2.0 * snug::PAD - snug::heading_tag(i), t.h);
        if snug::heading_below(i) {
            self.say(&line, name, "l", &[(words, size, &color, true)]);
            self.say(&Rect::new(t.x, t.bottom() - 1.0, i.w - 2.0 * snug::PAD, 18.0), name, "l", &[(&quiet, 13.0, &second, false)]);
        } else {
            self.say(&line, name, "l", &[(words, size, &color, true), (if quiet.is_empty() { "" } else { "  " }, 13.0, &second, false), (&quiet, 13.0, &second, false)]);
        }
        let tag = snug::tags(i).0;
        if !tag.is_empty() {
            let w = snug::heading_tag(i);
            self.say(&Rect::new(r_end(i) - w, t.y, w, t.h), "Beside the name", "r", &[(&tag, size * snug::TAG, &color, true)]);
        }
    }
    /// The title: its first line stands at the top of the slide already.
    fn heading(&mut self, i: &Item, name: &str) {
        let (text, second) = (self.paint.text.clone(), self.paint.second.clone());
        let (first, rest) = i.text.split_once('\n').unwrap_or((&i.text, ""));
        let r = i.rect();
        if outline::plain(&outline::line(first)) != self.slide.title {
            self.say(&Rect::new(r.x, r.y, r.w, if rest.is_empty() { r.h } else { r.h - 20.0 }), name, "l", &[(first, crate::look::font_size(i.kind, i.size), &text, true)]);
        }
        if !rest.is_empty() {
            self.say(&Rect::new(r.x, r.bottom() - 20.0, r.w * 0.7, 20.0), name, "l", &[(rest, 14.0, &second, false)]);
        }
        for (v, what, end) in snug::figures(i) {
            let line = |up: f64, h: f64| Rect::new(r.x + end - 200.0, r.bottom() - up, 200.0, h);
            self.say(&line(19.0, 19.0), "Name of a number", "r", &[(&what, 13.0, &second, false)]);
            self.say(&line(54.0, 34.0), "Number", "r", &[(&v, snug::FIGURE, &text, true)]);
        }
    }
    /// What stands beside the words of a box or a note: the step or the sign, and the number at the right. Says whether the usual sign at the
    /// corner is not needed.
    fn row(&mut self, i: &Item, r: &Rect) -> bool {
        let signs = crate::draw::signs(i);
        if snug::card_line(i).is_some() {
            let (left, _, above, _) = crate::look::sides(i);
            let (x, y) = (r.x + left - 13.5, r.y + above + 13.5 * look().line_height / 2.0);
            let color = if self.paint.hurting(i) { self.paint.hurts.edge.clone() } else { self.paint.second.clone() };
            match signs.first() {
                Some(d) => self.icon(d, x, y, 14.5, &color),
                None => self.shape(&Rect::new(x - 2.6, y - 2.6, 5.2, 5.2), "Dot", "<a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom>", &color, ("", 0.0, false)),
            }
            return true;
        }
        let (strong, on_it) = if self.paint.hurting(i) { (self.paint.hurts.edge.clone(), "#FFFFFF".to_string()) } else { crate::draw::snug::strong(i, self.paint) };
        if snug::has_disc(i) {
            let (x, y) = snug::disc_at(i);
            let disc = Rect::new(x - DISC / 2.0, y - DISC / 2.0, DISC, DISC);
            self.shape(&disc, "Disc", "<a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom>", &strong, ("", 0.0, false));
            match signs.first() {
                Some(d) if i.no.is_empty() => self.icon(d, x, y, DISC * 0.58, &on_it),
                _ => { let no = i.no.split('/').next().unwrap_or("").to_string(); self.say(&disc, "Step", "ctr", &[(&no, 13.0, &on_it, true)]) }
            }
        }
        if let Some((words, is_pill, w)) = snug::aside(i) {
            let end = r.right() - if i.style == Style::Bare { 2.0 } else { 16.0 };
            if is_pill {
                let p = Rect::new(end - w, r.cy() - 10.5, w, 21.0);
                self.shape(&p, "Ground", &round(0.5), &strong, ("", 0.0, false));
                self.say(&p, "Beside it", "ctr", &[(&words, snug::SMALL, &on_it, true)]);
            } else {
                let size = snug::value_size(i);
                let color = if i.style == Style::Bare { self.paint.text.clone() } else { self.paint.body(i).text };
                let (n, second) = (snug::aside_name(i).map_or(String::new(), |n| format!("{n} ")), self.paint.second.clone());
                self.say(&Rect::new(end - w, r.cy() - size * 0.62, w, size * 1.24), "Beside it", "r", &[(&n, 13.0, &second, false), (&words, size, &color, true)]);
            }
        }
        true
    }
    /// The words on an arrow, on their own ground.
    pub fn pill(&mut self, at: (f64, f64), words: &str, color: &str) {
        let (w, h) = snug::pill(words);
        let r = Rect::new(at.0 - w / 2.0, at.1 - h / 2.0, w, h);
        let (back, ink) = crate::draw::snug::pill_colors(color, self.paint);
        self.shape(&r, "Ground", &round(0.5), &back, ("", 0.0, false));
        self.say(&r, "Words on an arrow", "ctr", &[(words, snug::SMALL, &ink, true)]);
    }
    /// The picture of what goes in or comes out, above its name.
    pub fn picture(&mut self, i: &Item) {
        let r = Rect::new(i.x, i.y, i.w, FRAME.min(i.h));
        let b = self.paint.body(i);
        self.shape(&r, "Picture", &round(12.0 / r.h), &b.top, (&b.edge, b.width, b.dash));
        let color = if i.color == "ink" { self.paint.text.clone() } else { self.paint.words(&i.color) };
        match crate::draw::signs(i).first() {
            Some(d) => self.icon(d, r.cx(), r.cy(), 27.0, &color),
            None => self.say(&r, "Picture", "ctr", &[(if b.dash { "?" } else { "\u{2022}" }, 26.0, &color, true)]),
        }
        let second = self.paint.second.clone();
        for (n, l) in i.text.split('\n').enumerate() {
            let w = text_width(l, 13.0, Role::Words).max(i.w);
            self.say(&Rect::new(r.cx() - w / 2.0, r.bottom() + 4.0 + 17.0 * n as f64, w, 17.0), "Name", "ctr", &[(l, 13.0, &second, false)]);
        }
    }
}
fn r_end(i: &Item) -> f64 {
    i.x + i.w - snug::PAD - 4.0
}
