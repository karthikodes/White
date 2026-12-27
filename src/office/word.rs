//! The outline as a Word document: headings one can jump to, real lists and tables, tasks with a box to tick, and pictures of
//! the board and of its flows.

use super::outline::{self, Block, Line, Part, Point};
use super::{Links, Page, REL, XML, Zip, esc, frame};
use crate::model::{Board, Item, Kind, Meaning, Size};
use crate::rich::{Lead, Mark};
use std::fmt::Write;

/// Office measures pictures in these: 9,525 are one of our points. A page has room for 16.6 by 22 centimetres.
const POINT: f64 = 9525.0;
const WIDE: f64 = 16.6 * 360_000.0;
const HIGH: f64 = 22.0 * 360_000.0;
/// A drawing leaves room for the title above it.
const DRAWN: f64 = 18.5 * 360_000.0;

struct Doc<'a> {
    out: String,
    links: Links,
    pictures: Vec<(Vec<u8>, &'static str)>,
    /// With whether their names stand in them.
    charts: Vec<(Item, bool)>,
    /// The numbered lists, by the number each begins with.
    lists: Vec<u32>,
    page: &'a Page,
    /// The level that was drawn last. Often several flows are on one.
    level: Option<(Option<String>, std::rc::Rc<Board>)>,
}

pub fn write(pages: &[Page], title: &str) -> Result<Vec<u8>, String> {
    let first = pages.first().ok_or("There is nothing on it yet.")?;
    let parts = outline::read(pages, title);
    let mut d = Doc { out: String::new(), links: Links::default(), pictures: vec![], charts: vec![], lists: vec![], page: first, level: None };
    d.links.to("styles", "styles.xml", false);
    d.links.to("numbering", "numbering.xml", false);
    d.words("Title", &plain_run(title));
    match (pages, parts.as_slice()) {
        ([one], [part]) => d.whole(one, part),
        (_, [whole]) => {
            for (page, part) in pages.iter().zip(&whole.parts) {
                (d.page, d.level) = (page, None);
                d.words("Heading1", &plain_run(&part.name));
                d.whole(page, part);
            }
        }
        _ => {}
    }
    let open = outline::open(&parts);
    if !open.is_empty() {
        d.words("Heading1", &plain_run("Still open"));
        for (m, list) in open {
            d.words("Heading2", &plain_run(outline::many(m)));
            for (place, p) in list {
                let all: Vec<String> = p.name.iter().chain(&p.lines).map(outline::plain).collect();
                let place = if place.is_empty() { String::new() } else { run(&format!("  {place}"), "<w:color w:val=\"626894\"/>") };
                let words = plain_run(&all.join(", ")) + &place;
                if m == Meaning::Task { d.tick(false, 0, &words) } else { d.list(1, 0, &words) }
            }
        }
    }
    d.done(title)
}

impl Doc<'_> {
    fn words(&mut self, style: &str, runs: &str) {
        let style = if style.is_empty() { String::new() } else { format!("<w:pStyle w:val=\"{style}\"/>") };
        let _ = write!(self.out, "<w:p><w:pPr>{style}{}</w:pPr>{runs}</w:p>", bidi(runs));
    }
    /// `number`: 1 is the list with dots, everything above it one of the numbered ones.
    fn list(&mut self, number: usize, level: usize, runs: &str) {
        let _ = write!(self.out, "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/><w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{number}\"/></w:numPr>{}</w:pPr>{runs}</w:p>", bidi(runs));
    }
    /// A box that can be ticked in Word.
    fn tick(&mut self, done: bool, level: usize, runs: &str) {
        let sign = if done { '\u{2612}' } else { '\u{2610}' };
        let _ = write!(self.out, "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/>{}<w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr><w:sdt><w:sdtPr><w14:checkbox><w14:checked w14:val=\"{}\"/><w14:checkedState w14:val=\"2612\" w14:font=\"MS Gothic\"/><w14:uncheckedState w14:val=\"2610\" w14:font=\"MS Gothic\"/></w14:checkbox></w:sdtPr><w:sdtContent><w:r><w:rPr><w:rFonts w:ascii=\"MS Gothic\" w:eastAsia=\"MS Gothic\" w:hAnsi=\"MS Gothic\" w:hint=\"eastAsia\"/></w:rPr><w:t>{sign}</w:t></w:r></w:sdtContent></w:sdt><w:r><w:tab/></w:r>{runs}</w:p>", bidi(runs), 360 * (level + 1), u8::from(done));
    }

    /// A page: what it looks like, and then what it says.
    fn whole(&mut self, page: &Page, part: &Part) {
        let board = self.seen(page.from.as_deref());
        // A flow that is nearly all of it is drawn where it stands. The same picture twice helps nobody.
        let all = board.bounds().map_or(1.0, |r| r.w * r.h);
        let again = part.blocks.iter().any(|b| matches!(b, Block::Flow { area, .. } if area.w * area.h > 0.6 * all));
        if board.solids().count() > 2 && !again {
            self.drawing(&board, false, "The whole board");
        }
        self.part(part, if part.name == self.page.title && self.lone() { 1 } else { 2 });
    }
    /// One level as it is seen with everything closed.
    fn seen(&mut self, at: Option<&str>) -> std::rc::Rc<Board> {
        if let Some((_, b)) = self.level.as_ref().filter(|l| l.0.as_deref() == at) {
            return b.clone();
        }
        let board = std::rc::Rc::new(crate::unfold::unfold(&self.page.board, &self.page.board.tree(), at, 1, &Default::default()).board);
        self.level = Some((at.map(str::to_string), board.clone()));
        board
    }
    fn lone(&self) -> bool {
        !self.out.contains("\"Heading1\"")
    }
    fn part(&mut self, p: &Part, depth: usize) {
        if !p.under.is_empty() {
            self.lines(&p.under, "Under", 0);
        }
        for b in &p.blocks {
            match b {
                Block::Words(lines, size) => self.lines(lines, if *size == Size::S { "Quiet" } else { "" }, 0),
                Block::Points(all) => all.iter().for_each(|i| self.point(i)),
                Block::Flow { chains, ids, .. } => {
                    let board = only(&*self.seen(p.level.as_deref()), ids);
                    self.drawing(&board, true, &chains.join("; "));
                    // In words as well, so that one can search for them and copy them.
                    chains.iter().for_each(|c| self.words("Caption", &plain_run(c)));
                }
                Block::Picture(i) => self.photo(i),
                Block::Chart { item, name, .. } if super::chart::real(item) => self.chart(item, *name != p.name),
                Block::Chart { item, name, rows } => {
                    // Word has nothing like it, so there is a picture of it, and its numbers.
                    let mut i = item.clone();
                    if *name == p.name {
                        i.text = format!("\n{}", i.text.split_once('\n').map_or("", |t| t.1));
                    }
                    self.photo(&i);
                    self.table(rows, &[]);
                }
                Block::Table { name, rows, sides } => {
                    if !name.is_empty() && *name != p.name {
                        let bold = run(name, "<w:b/>");
                        self.words("", &bold);
                    }
                    self.table(rows, sides);
                }
            }
        }
        for q in &p.parts {
            if q.name.is_empty() {
                // Loose things after a section do not belong to it.
                self.words("Apart", "");
            } else {
                self.words(&format!("Heading{}", depth.min(4)), &plain_run(&q.name));
            }
            self.part(q, q.below(depth));
        }
    }

    fn runs(&mut self, l: &Line, more: &str) -> String {
        l.runs.iter().map(|(t, m)| self.marked(t, m, more)).collect()
    }
    fn marked(&mut self, text: &str, m: &Mark, more: &str) -> String {
        let mut how = String::from(more);
        if m.code {
            how.insert_str(0, "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Consolas\"/>");
        }
        // Office wants these in this order.
        for (on, tag) in [(m.bold && !more.contains("<w:b/>"), "<w:b/>"), (m.strike, "<w:strike/>")] {
            if on {
                how.push_str(tag);
            }
        }
        let link = m.link.as_ref().filter(|l| crate::rich::safe(l));
        if link.is_some() {
            how.push_str("<w:color w:val=\"3B49A8\"/>");
        }
        if m.high {
            how.push_str("<w:highlight w:val=\"yellow\"/>");
        }
        if link.is_some() {
            how.push_str("<w:u w:val=\"single\"/>");
        }
        let r = run(text, &how);
        match link {
            Some(l) => format!("<w:hyperlink r:id=\"{}\">{r}</w:hyperlink>", self.links.to("hyperlink", l, true)),
            None => r,
        }
    }
    /// `deeper`: how far these lines are in a list already.
    fn lines(&mut self, all: &[Line], style: &str, deeper: usize) {
        let mut number = 0;
        for l in all {
            // Numbers go on as long as nothing else comes between them.
            if let Some(Lead::Number(n)) = &l.lead {
                if number == 0 {
                    self.lists.push(n.trim_end_matches('.').parse().unwrap_or(1));
                    number = self.lists.len() + 1;
                }
                let runs = self.runs(l, "");
                self.list(number, (l.level + deeper).min(3), &runs);
            } else {
                if l.lead.is_none() {
                    number = 0;
                }
                self.line(l, style, deeper);
            }
        }
    }
    fn line(&mut self, l: &Line, style: &str, deeper: usize) {
        let runs = self.runs(l, "");
        match &l.lead {
            Some(Lead::Check(d)) => self.tick(*d, l.level + deeper, &runs),
            Some(_) => self.list(1, (l.level + deeper).min(3), &runs),
            None if deeper > 0 => self.words("ListParagraph", &runs),
            None => self.words(style, &runs),
        }
    }
    fn point(&mut self, p: &Point) {
        if p.only_a_list() {
            return self.lines(&p.lines, "", 0);
        }
        let mut runs = String::new();
        let sign = outline::sign(p.meaning);
        if !sign.is_empty() {
            let color = if p.meaning == Some(Meaning::Pain) { "B43728" } else { "474E83" };
            runs.push_str(&run(&format!("{sign}: "), &format!("<w:b/><w:color w:val=\"{color}\"/>")));
        }
        let far = outline::far(p.state);
        let far = if far.is_empty() { String::new() } else { run(&format!(" ({far})"), "<w:i/><w:color w:val=\"626894\"/>") };
        let mut rest = p.lines.as_slice();
        if let Some(n) = &p.name {
            // Bold is for a name with something under it.
            runs.push_str(&self.runs(n, if rest.is_empty() { "" } else { "<w:b/>" }));
            runs.push_str(&far);
            // One short line stands beside the name.
            if let [one] = rest {
                if one.lead.is_none() {
                    runs.push_str(&run(": ", ""));
                    runs.push_str(&self.runs(one, ""));
                    rest = &[];
                }
            }
        } else if let Some((first, more)) = rest.split_first() {
            if first.lead.is_none() {
                runs.push_str(&self.runs(first, ""));
                rest = more;
            }
            runs.push_str(&far);
        }
        if p.meaning == Some(Meaning::Task) || p.done.is_some() { self.tick(p.done == Some(true), 0, &runs) } else { self.list(1, 0, &runs) }
        self.lines(rest, "", 1);
    }
    fn table(&mut self, rows: &[Vec<String>], sides: &[crate::table::Side]) {
        // The numbers of a chart may have no heads.
        let head = rows.first().is_some_and(|r| r.iter().any(|c| !c.is_empty()));
        let rows = if head || rows.len() < 2 { rows } else { &rows[1..] };
        let wide = rows.first().map_or(1, Vec::len).max(1);
        // A small one is not torn apart by the end of a page.
        let together = rows.len() < 16;
        // As wide as the longest words in them, within reason.
        let need: Vec<f64> = (0..wide).map(|k| rows.iter().map(|r| outline::plain(&outline::line(&r[k])).chars().count()).max().unwrap_or(1).clamp(5, 42) as f64).collect();
        let (sum, all) = (need.iter().sum::<f64>(), 9400.0f64.min(need.iter().sum::<f64>() * 150.0 + 240.0 * wide as f64));
        let width: Vec<i64> = need.iter().map(|n| (n / sum * all) as i64).collect();
        let grid: String = width.iter().map(|w| format!("<w:gridCol w:w=\"{w}\"/>")).collect();
        let _ = write!(self.out, "<w:tbl><w:tblPr><w:tblStyle w:val=\"Board\"/><w:tblW w:w=\"{}\" w:type=\"dxa\"/><w:tblLook w:val=\"0420\" w:firstRow=\"{}\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" w:noHBand=\"0\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>", width.iter().sum::<i64>(), u8::from(head));
        for (n, row) in rows.iter().enumerate() {
            self.out.push_str(if n == 0 && head { "<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>" } else { "<w:tr><w:trPr><w:cantSplit/></w:trPr>" });
            for (k, cell) in row.iter().enumerate() {
                let at = match sides.get(k) {
                    Some(crate::table::Side::Right) => "<w:jc w:val=\"right\"/>",
                    Some(crate::table::Side::Center) => "<w:jc w:val=\"center\"/>",
                    _ => "",
                };
                let runs = self.runs(&outline::line(cell), if n == 0 && head || k == 0 { "<w:b/>" } else { "" });
                let _ = write!(self.out, "<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/></w:tcPr><w:p><w:pPr><w:pStyle w:val=\"Cell\"/>{}{}{at}</w:pPr>{runs}</w:p></w:tc>", width[k], if together && n + 1 < rows.len() { "<w:keepNext/>" } else { "" }, bidi(&runs));
            }
            self.out.push_str("</w:tr>");
        }
        // Two tables without anything between them would grow together.
        self.out.push_str("</w:tbl><w:p><w:pPr><w:pStyle w:val=\"Gap\"/></w:pPr></w:p>");
    }

    fn drawing(&mut self, board: &Board, goes_on: bool, alt: &str) {
        // Not more white around it than it needs.
        let area = super::slides::bounds(board, &crate::route::routes(board)).grow(6.0);
        let made = crate::draw::svg_on(board, Some(area), crate::paint::document(board), false, &self.page.files, crate::draw::Ground::Nothing);
        let (w, h) = (made.area.w, made.area.h);
        // Sharp in print, and still small enough for a mail.
        if let Ok(png) = crate::draw::png(&made, 2.5, 3600.0) {
            // Not much more than half a page, as long as one can still read it.
            let k = (HIGH * 0.55 / (h * POINT)).clamp(0.5, 0.8);
            let k = k.min(DRAWN / (h * POINT));
            self.show(png, "png", (w * POINT * k, h * POINT * k), alt, goes_on);
        }
    }
    /// A chart of Word itself, with its numbers behind it. Its name is left out where it is the heading above.
    fn chart(&mut self, i: &Item, title: bool) {
        self.charts.push((i.clone(), title));
        let link = self.links.to("chart", &format!("charts/chart{}.xml", self.charts.len()), false);
        let k = (WIDE / (i.w * POINT)).min(HIGH / (i.h * POINT)).min(1.1);
        let (w, h, id, name) = ((i.w * POINT * k) as i64, (i.h * POINT * k) as i64, self.out.len(), esc(&crate::change::short(&outline::called(i), 200)));
        let _ = write!(self.out, "<w:p><w:pPr><w:pStyle w:val=\"Picture\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{w}\" cy=\"{h}\"/><wp:docPr id=\"{id}\" name=\"Chart {id}\" descr=\"{name}\"/><wp:cNvGraphicFramePr/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"{0}\"><c:chart xmlns:c=\"{0}\" r:id=\"{link}\"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>", super::chart::CHART);
    }
    fn photo(&mut self, i: &Item) {
        if let Some((bytes, end)) = super::picture(&self.page.files, i) {
            self.show(bytes, end, (i.w * POINT, i.h * POINT), &outline::called(i), false);
        }
    }
    fn show(&mut self, bytes: Vec<u8>, end: &'static str, (w, h): (f64, f64), alt: &str, goes_on: bool) {
        let k = (WIDE / w).min(HIGH / h).min(1.0);
        let n = self.pictures.iter().position(|p| p.0 == bytes).unwrap_or_else(|| {
            self.pictures.push((bytes, end));
            self.pictures.len() - 1
        }) + 1;
        let link = self.links.to("image", &format!("media/image{n}.{end}"), false);
        let (w, h, id, alt) = ((w * k) as i64, (h * k) as i64, self.out.len(), esc(&crate::change::short(alt, 400)));
        let _ = write!(self.out, "<w:p><w:pPr><w:pStyle w:val=\"Picture\"/>{}</w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{w}\" cy=\"{h}\"/><wp:docPr id=\"{id}\" name=\"Picture {id}\" descr=\"{alt}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"image{n}.{end}\" descr=\"{alt}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{link}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>", if goes_on { "<w:keepNext/>" } else { "" });
    }

    fn done(self, title: &str) -> Result<Vec<u8>, String> {
        let mut zip = Zip::default();
        let part = |name: &str, kind| (format!("word/{name}.xml"), kind);
        let mut types = vec![part("document", "wordprocessingml.document.main"), part("styles", "wordprocessingml.styles"), part("numbering", "wordprocessingml.numbering")];
        types.extend((1..=self.charts.len()).map(|k| part(&format!("charts/chart{k}"), "drawingml.chart")));
        frame(&mut zip, title, "word/document.xml", &types);
        self.charts.iter().enumerate().for_each(|(k, (i, title))| super::charts(&mut zip, "word", k + 1, i, 1000, *title));
        zip.text("word/document.xml", &format!("{XML}<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"{REL}\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" mc:Ignorable=\"w14\"><w:body>{}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1250\" w:right=\"1250\" w:bottom=\"1250\" w:left=\"1250\" w:header=\"700\" w:footer=\"700\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>", self.out));
        zip.text("word/_rels/document.xml.rels", &self.links.xml());
        zip.text("word/styles.xml", &styles());
        zip.text("word/numbering.xml", &numbers(&self.lists));
        for (k, (bytes, end)) in self.pictures.iter().enumerate() {
            zip.add(&format!("word/media/image{}.{end}", k + 1), bytes);
        }
        Ok(zip.done())
    }
}

/// Only these things and the arrows between them, without what is around them.
pub fn only(board: &Board, ids: &[String]) -> Board {
    let own = |id: &Option<String>| id.as_ref().is_some_and(|i| ids.contains(i));
    let items = board.items.iter().filter(|(id, i)| ids.contains(id) || i.kind == Kind::Arrow && own(&i.from) && own(&i.to)).map(|(k, v)| (k.clone(), v.clone())).collect();
    Board { items, inner: board.inner.clone(), shares: board.shares.clone(), sums: board.sums.clone(), ..Default::default() }
}
fn run(text: &str, how: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let turn = if outline::from_right(text) { "<w:rtl/>" } else { "" };
    let how = if how.is_empty() && turn.is_empty() { String::new() } else { format!("<w:rPr>{how}{turn}</w:rPr>") };
    format!("<w:r>{how}<w:t xml:space=\"preserve\">{}</w:t></w:r>", esc(text))
}
/// A paragraph goes the way its first words go.
fn bidi(runs: &str) -> &'static str {
    if runs.split("<w:t ").next().is_some_and(|r| r.contains("<w:rtl/>")) { "<w:bidi/>" } else { "" }
}
fn plain_run(text: &str) -> String {
    run(text, "")
}

fn styles() -> String {
    let (text, soft, edge) = ("343A62", "626894", "C2C8E8");
    let style = |id: &str, name: &str, para: &str, run: &str| {
        let (next, quick) = if id.starts_with("Heading") || id == "Title" { ("<w:next w:val=\"Normal\"/>", "<w:qFormat/>") } else { ("", "") };
        format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/>{next}{quick}<w:pPr>{para}</w:pPr><w:rPr>{run}</w:rPr></w:style>")
    };
    let head = |n: usize, size: usize, before: usize| style(&format!("Heading{n}"), &format!("heading {n}"), &format!("<w:keepNext/><w:keepLines/><w:spacing w:before=\"{before}\" w:after=\"100\"/><w:outlineLvl w:val=\"{}\"/>", n - 1), &format!("<w:b/><w:color w:val=\"{text}\"/><w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>"));
    let border = |name: &str, on: bool| if on { format!("<w:{name} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"{edge}\"/>") } else { format!("<w:{name} w:val=\"nil\"/>") };
    [
        format!("{XML}<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\"/><w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"264\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>"),
        "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\"/></w:rPr></w:style><w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>".into(),
        style("Title", "Title", "<w:spacing w:before=\"0\" w:after=\"200\"/>", &format!("<w:b/><w:color w:val=\"{text}\"/><w:sz w:val=\"48\"/><w:szCs w:val=\"48\"/>")),
        head(1, 32, 360), head(2, 26, 280), head(3, 23, 220), head(4, 22, 200),
        style("Quiet", "Quiet", "", &format!("<w:color w:val=\"{soft}\"/>")),
        style("Caption", "caption", "<w:spacing w:after=\"40\"/>", &format!("<w:color w:val=\"{soft}\"/><w:sz w:val=\"19\"/><w:szCs w:val=\"19\"/>")),
        style("Under", "Under a name", "<w:keepNext/>", &format!("<w:color w:val=\"{soft}\"/>")),
        style("ListParagraph", "List Paragraph", "<w:spacing w:after=\"60\"/><w:ind w:left=\"360\"/>", ""),
        style("Picture", "Picture", "<w:spacing w:before=\"60\" w:after=\"120\"/>", ""),
        style("Apart", "Apart", &format!("<w:pBdr><w:top w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"{edge}\"/></w:pBdr><w:spacing w:before=\"280\" w:after=\"60\" w:line=\"120\" w:lineRule=\"exact\"/>"), "<w:sz w:val=\"8\"/>"),
        style("Cell", "Cell", "<w:spacing w:before=\"50\" w:after=\"50\" w:line=\"240\" w:lineRule=\"auto\"/>", ""),
        style("Gap", "Gap", "<w:spacing w:before=\"0\" w:after=\"60\" w:line=\"120\" w:lineRule=\"exact\"/>", "<w:sz w:val=\"8\"/>"),
        format!("<w:style w:type=\"table\" w:styleId=\"Board\"><w:name w:val=\"Board\"/><w:basedOn w:val=\"TableNormal\"/><w:tblPr><w:tblBorders>{}{}{}</w:tblBorders></w:tblPr><w:tblStylePr w:type=\"firstRow\"><w:rPr><w:b/><w:color w:val=\"{soft}\"/></w:rPr><w:tcPr><w:tcBorders><w:bottom w:val=\"single\" w:sz=\"10\" w:space=\"0\" w:color=\"7880C0\"/></w:tcBorders></w:tcPr></w:tblStylePr></w:style></w:styles>", border("top", true), border("bottom", true), border("insideH", true)),
    ].concat()
}
/// One list with dots, and as many numbered ones as are needed.
fn numbers(lists: &[u32]) -> String {
    let levels = |dots: bool| (0..4).map(|l| {
        let (kind, sign) = if dots { ("bullet", ["\u{2022}", "\u{25E6}", "\u{25AA}", "\u{2022}"][l].to_string()) } else { ("decimal", format!("%{}.", l + 1)) };
        format!("<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{kind}\"/><w:lvlText w:val=\"{sign}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>", 360 * (l + 1))
    }).collect::<String>();
    // Every list counts for itself, however deep it is.
    let from = |start: u32| (0..4).map(|l| format!("<w:lvlOverride w:ilvl=\"{l}\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride>")).collect::<String>();
    let own: String = lists.iter().enumerate().map(|(k, start)| format!("<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"1\"/>{}</w:num>", k + 2, from(*start))).collect();
    format!("{XML}<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{}</w:abstractNum><w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{}</w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>{own}</w:numbering>", levels(true), levels(false))
}
