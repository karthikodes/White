//! A board as slides: the whole of it first, then one for each section, and one for each box with something inside, which a
//! click on the box leads to. Everything on them is a real shape. Arrows hang on their boxes and follow when one is moved.

use super::outline::{self, Line};
use super::{Links, Page, XML, Zip, esc, frame, hex, picture};
use crate::table::Side;
use crate::inside::Tree;
use crate::model::{Align, Board, Heads, Item, Kind, Rect, Shape, Size, Style};
use crate::paint::Paint;
use crate::rich::Lead;
use crate::route::Route;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;

/// A slide, 13.33 by 7.5 inches, and the room on it for the board.
const WIDE: f64 = 12_192_000.0;
const HIGH: f64 = 6_858_000.0;
const SIDE: f64 = 560_000.0;
const TOP: f64 = 1_120_000.0;
const LOW: f64 = 380_000.0;
/// One of our points is never larger than this, so that a single box does not fill the slide.
const MOST: f64 = 14_500.0;

pub struct Slide {
    pub title: String,
    /// Where it lies, such as `Shop / Checkout`.
    way: String,
    pub depth: usize,
    /// The box it shows the inside of.
    of: Option<String>,
    page: usize,
    /// The slide it belongs to, by its place.
    up: Option<usize>,
    board: Board,
    routes: BTreeMap<String, Route>,
}

pub fn plan(pages: &[Page], title: &str) -> Vec<Slide> {
    let mut out = vec![];
    for (k, p) in pages.iter().enumerate() {
        let tree = p.board.tree();
        let name = if pages.len() == 1 { title } else { &p.title };
        level(&mut out, p, &tree, k, p.from.as_deref(), name, "", None, &mut HashSet::new());
    }
    out
}
#[allow(clippy::too_many_arguments)]
fn level(out: &mut Vec<Slide>, p: &Page, tree: &Tree, page: usize, at: Option<&str>, title: &str, way: &str, up: Option<usize>, seen: &mut HashSet<String>) {
    let board = crate::unfold::unfold(&p.board, tree, at, 1, &Default::default()).board;
    let board = filled(&board).unwrap_or(board);
    let routes = crate::route::routes(&board);
    let shown = |i: &&Item| !matches!(i.kind, Kind::Legend);
    if !board.solids().any(|i| shown(&i)) {
        return;
    }
    let parent = up;
    let depth = up.map_or(0, |u| out[u].depth + 1);
    let slide = |title: String, way: String, up: Option<usize>, of: Option<String>, board: Board, routes: &BTreeMap<String, Route>| {
        let routes = routes.iter().filter(|(id, _)| board.items.contains_key(*id)).map(|(k, v)| (k.clone(), v.clone())).collect();
        Slide { title, depth: depth + usize::from(up.is_some() && up != parent), way, up, of, page, board, routes }
    };
    out.push(slide(title.into(), way.into(), up, at.map(str::to_string), board.clone(), &routes));
    let here = Some(out.len() - 1);
    let way = if way.is_empty() { title.to_string() } else { format!("{way} / {title}") };
    // As long as one can read the whole of it, its parts need no slides of their own.
    if letters(&bounds(&board, &routes)) < 12.0 {
        let all = parts(&board);
        if all.len() > 1 {
            let mut count = 1;
            for p in all {
                let part = some(&board, &p);
                if part.solids().next().is_some() {
                    // Several charts have their names in them, so their slide goes by the name of what they are on.
                    let name = if p.charts && p.ids.len() > 1 && !p.headed {
                        count += 1;
                        format!("{title}, {count}")
                    } else {
                        p.title(&board)
                    };
                    out.push(slide(name, way.clone(), here, None, filled(&part).unwrap_or(part), &routes));
                }
            }
        }
    }
    for i in outline::along(&board, &outline::reading(board.solids().collect())).into_iter().filter(|i| board.inner.contains_key(&i.id) && !board.shares.contains_key(&i.id)) {
        if out[here.unwrap_or(0)].depth < super::DEEP && seen.insert(i.id.clone()) {
            level(out, p, tree, page, Some(&i.id), &outline::called(i), &way, here, seen);
        }
    }
}

/// What stands on one slide together.
#[derive(Clone)]
struct Part {
    names: Vec<String>,
    /// Counts on where a heading has more than fits on one slide.
    number: usize,
    /// The sections in it, or the things that are in none.
    ids: Vec<String>,
    area: Option<Rect>,
    /// Holds nothing but sections.
    framed: bool,
    /// Stands under a heading, which is its name whatever else is on it.
    headed: bool,
    /// Holds nothing but charts, which are laid out anew for their slide.
    charts: bool,
}
impl Part {
    fn title(&self, board: &Board) -> String {
        // Without a name anywhere it is called by what is on it.
        if self.names.is_empty() {
            let first = self.ids.first().and_then(|i| board.get(i)).map_or(String::new(), |i| crate::change::short(&outline::called(i), 50));
            return if self.ids.len() < 2 { first } else { format!("{first} and {} more", self.ids.len() - 1) };
        }
        let mut all = self.names.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        if self.names.len() > 4 {
            all.push_str(&format!(" and {} more", self.names.len() - 4));
        }
        if self.number > 1 { format!("{all}, {}", self.number) } else { all }
    }
    fn with(&self, area: &Rect) -> Rect {
        self.area.map_or(*area, |a| a.union(area))
    }
}
/// The parts of a level as one reads it: a heading or a section begins a new one, small sections beside each other share one,
/// and what hangs together by arrows stays together. Nothing is added that would make the words too small.
fn parts(board: &Board) -> Vec<Part> {
    let homes = outline::homes(board);
    let rows = outline::rows(board.solids().filter(|i| i.kind != Kind::Legend && !homes.contains_key(i.id.as_str())).collect());
    let top: Vec<&Item> = rows.iter().flatten().copied().collect();
    let flows = outline::joined(board, &top);
    let named = |i: &Item| i.kind == Kind::Section && !i.text.trim().is_empty();
    let around = |all: &[&Item]| Rect::around(&all.iter().map(|t| crate::look::outer(t)).collect::<Vec<_>>()).unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0));
    // First what stays together in any case: flows, and what stands beside each other in a row.
    let mut told: HashSet<&str> = HashSet::new();
    let mut units: Vec<Vec<&Item>> = vec![];
    let chart = |i: &Item| crate::chart::is(i) && !flows.iter().any(|f| f.contains(&i.id.as_str()));
    for row in &rows {
        let mut loose = false;
        let abreast = if row.iter().filter(|i| chart(i)).count() > 3 { 2 } else { 3 };
        for i in row {
            if !told.insert(&i.id) {
                continue;
            }
            if named(i) || outline::heads(i) {
                units.push(vec![*i]);
                loose = false;
                continue;
            }
            // A flow between sections is on the slide of the whole. Here each of them stands for itself.
            let flow: Vec<&Item> = flows.iter().find(|f| f.contains(&i.id.as_str())).map_or(vec![*i], |f| top.iter().copied().filter(|t| f.contains(&t.id.as_str()) && !named(t) && !outline::heads(t)).collect());
            told.extend(flow.iter().map(|t| t.id.as_str()));
            let fits = |u: &[&Item]| if chart(i) && u.iter().all(|t| chart(t)) { u.len() < abreast } else { letters(&around(&[u, &flow].concat())) >= 11.0 };
            match units.last_mut().filter(|u| loose && fits(u)) {
                Some(u) => u.extend(flow),
                None => units.push(flow),
            }
            loose = true;
        }
    }
    let mut out: Vec<Part> = vec![];
    for u in units {
        let (i, name) = (u[0], outline::called(u[0]));
        if outline::heads(i) {
            out.push(Part { names: vec![name], number: 1, ids: vec![], area: None, framed: false, headed: true, charts: false });
            continue;
        }
        let area = around(&u);
        // Each row of charts fills a slide.
        let charts = u.iter().all(|t| chart(t));
        let fits = |p: &Part| p.ids.is_empty() || !(charts && p.charts) && letters(&p.with(&area)) >= 14.0;
        let small = |id: &str| board.contents(id).iter().filter(|c| board.get(c).is_some_and(Item::is_solid)).count() < 3;
        let ids: Vec<String> = u.iter().map(|t| t.id.clone()).collect();
        let names: Vec<String> = if named(i) { vec![name.clone()] } else { u.iter().filter(|t| t.kind == Kind::Table).map(|t| outline::called_table(t)).filter(|n| !n.is_empty()).collect() };
        let own = Part { names: names.clone(), number: 1, ids: ids.clone(), area: Some(area), framed: named(i), headed: false, charts };
        match out.last_mut() {
            Some(p) if named(i) && p.framed => {
                if p.ids.len() < 4 && small(&i.id) && p.ids.iter().all(|s| small(s)) && fits(p) {
                    p.area = Some(p.with(&area));
                    p.ids.extend(ids);
                    p.names.push(name);
                } else {
                    out.push(own);
                }
            }
            Some(p) if !p.framed && fits(p) => {
                p.charts = charts && (p.charts || p.ids.is_empty());
                p.area = Some(p.with(&area));
                p.ids.extend(ids);
                if !p.headed {
                    p.names.extend(names);
                }
            }
            Some(p) if p.headed && !named(i) && !p.framed => {
                let next = Part { names: p.names.clone(), number: p.number + 1, headed: true, ..own };
                out.push(next);
            }
            _ => out.push(own),
        }
    }
    out
}
/// The board with only this part on it. A section alone on its slide needs no frame: its name is the title.
fn some(board: &Board, part: &Part) -> Board {
    let mut own: HashSet<String> = part.ids.iter().flat_map(|s| board.contents(s)).collect();
    if !part.framed || part.ids.len() > 1 {
        own.extend(part.ids.iter().cloned());
    }
    let arrows: Vec<String> = board.arrows().filter(|a| (a.from.is_some() || a.to.is_some()) && [&a.from, &a.to].into_iter().flatten().all(|e| own.contains(e))).map(|a| a.id.clone()).collect();
    own.extend(arrows);
    Board { items: board.items.iter().filter(|(id, _)| own.contains(*id)).map(|(k, v)| (k.clone(), v.clone())).collect(), inner: board.inner.clone(), shares: board.shares.clone(), sums: board.sums.clone(), ..Default::default() }
}
/// Where there is nothing but charts, they fill the slide, row by row as they stand on the board. They can have any size, and on
/// a slide there is no board around them.
fn filled(board: &Board) -> Option<Board> {
    let all: Vec<&Item> = board.solids().filter(|i| i.kind != Kind::Legend).collect();
    if all.is_empty() || !all.iter().all(|i| crate::chart::is(i)) || board.arrows().next().is_some() {
        return None;
    }
    let rows = outline::rows(all);
    let most = rows.iter().map(Vec::len).max().unwrap_or(1);
    if rows.len() > 4 || most > 4 {
        return None;
    }
    // The more there are, the smaller their letters.
    let less = [1.0f64, 1.1, 1.35, 1.7][most - 1].max([1.0, 1.35, 1.8, 2.2][rows.len() - 1]);
    let (wide, high) = ((WIDE - 2.0 * SIDE) / MOST * less, (HIGH - TOP - LOW) / MOST * less);
    let (beside, below) = (34.0, 22.0);
    // One bar in its parts and one large number are not made to be high.
    let low = |i: &Item| matches!(crate::chart::read(i).kind, Style::Share | Style::Number);
    let share = |r: &[&Item]| if r.iter().all(|i| low(i)) { 0.55 } else { 1.0 };
    let sum: f64 = rows.iter().map(|r| share(r)).sum::<f64>().max(1.0);
    let mut out = board.clone();
    let mut y = 0.0;
    for r in &rows {
        let w = (wide - beside * (r.len() - 1) as f64) / r.len() as f64;
        let h = (high - below * (rows.len() - 1) as f64) * share(r) / sum;
        for (k, i) in r.iter().enumerate() {
            let usual = crate::plot::usual(i);
            let h = if low(i) { h.min(usual.1 * (w / usual.0).clamp(1.0, 1.8)) } else { h };
            let own = out.items.get_mut(&i.id)?;
            (own.x, own.y, own.w, own.h) = (k as f64 * (w + beside), y, w, h);
        }
        y += h + below;
    }
    Some(out)
}
/// What of a board has to fit on its slide.
pub fn bounds(board: &Board, routes: &BTreeMap<String, Route>) -> Rect {
    let mut all = Rect::around(&board.solids().filter(|i| i.kind != Kind::Legend).map(crate::look::outer).collect::<Vec<_>>()).unwrap_or(Rect::new(0.0, 0.0, 400.0, 240.0));
    for r in routes.values() {
        r.points.iter().for_each(|p| all = all.union(&Rect::new(p.0, p.1, 0.0, 0.0)));
    }
    // Charts alone are as wide as the slide allows, and begin where its title does.
    all.grow(if routes.is_empty() && board.solids().all(crate::chart::is) { 0.0 } else { 10.0 })
}
/// How large one of our points is on the slide.
fn fitted(all: &Rect) -> f64 {
    ((WIDE - 2.0 * SIDE) / all.w).min((HIGH - TOP - LOW) / all.h).min(MOST)
}
/// How large usual words are there, in the points of a printer.
fn letters(all: &Rect) -> f64 {
    fitted(all) * crate::look::font_size(Kind::Box, Size::M) / 12_700.0
}

pub fn write(pages: &[Page], title: &str) -> Result<Vec<u8>, String> {
    let all = plan(pages, title);
    if all.is_empty() {
        return Err("There is nothing on it yet.".into());
    }
    let mut zip = Zip::default();
    let part = |name: &str, kind| (format!("ppt/{name}.xml"), kind);
    let mut types = vec![part("presentation", "presentationml.presentation.main"), part("slideMasters/slideMaster1", "presentationml.slideMaster"), part("slideLayouts/slideLayout1", "presentationml.slideLayout"), part("theme/theme1", "theme")];
    types.extend((1..=all.len()).map(|k| part(&format!("slides/slide{k}"), "presentationml.slide")));
    // Every thing is on one slide only, or on several with the same number of charts, so they are counted as they are drawn.
    let count: usize = all.iter().map(|s| s.board.solids().filter(|i| super::chart::real(i)).count()).sum();
    types.extend((1..=count).map(|k| part(&format!("charts/chart{k}"), "drawingml.chart")));
    frame(&mut zip, title, "ppt/presentation.xml", &types);
    let level = |k: usize| format!("<a:lvl{k}pPr algn=\"l\"><a:defRPr sz=\"1800\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/></a:defRPr></a:lvl{k}pPr>");
    let levels: String = (1..10).map(level).collect();
    let mut links = Links::default();
    let master = links.to("slideMaster", "slideMasters/slideMaster1.xml", false);
    let ids: String = (1..=all.len()).map(|k| format!("<p:sldId id=\"{}\" r:id=\"{}\"/>", 255 + k, links.to("slide", &format!("slides/slide{k}.xml"), false))).collect();
    links.to("theme", "theme/theme1.xml", false);
    zip.text("ppt/presentation.xml", &format!("{XML}<p:presentation {NAMES}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"{master}\"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx=\"12192000\" cy=\"6858000\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/><p:defaultTextStyle>{levels}</p:defaultTextStyle></p:presentation>"));
    zip.text("ppt/_rels/presentation.xml.rels", &links.xml());
    zip.text("ppt/theme/theme1.xml", &theme());
    let empty = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>";
    let heading = format!("<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Title\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{SIDE}\" y=\"300000\"/><a:ext cx=\"{}\" cy=\"620000\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr lIns=\"0\" rIns=\"0\" anchor=\"b\"><a:normAutofit/></a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr lang=\"en\"/><a:t>Title</a:t></a:r></a:p></p:txBody></p:sp>", WIDE - 2.0 * SIDE);
    zip.text("ppt/slideMasters/slideMaster1.xml", &format!("{XML}<p:sldMaster {NAMES}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{empty}{heading}</p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr algn=\"l\"><a:defRPr sz=\"2800\" b=\"1\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mj-lt\"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle>{levels}</p:bodyStyle><p:otherStyle>{levels}</p:otherStyle></p:txStyles></p:sldMaster>"));
    let (mut a, mut b) = (Links::default(), Links::default());
    a.to("slideLayout", "../slideLayouts/slideLayout1.xml", false);
    a.to("theme", "../theme/theme1.xml", false);
    zip.text("ppt/slideMasters/_rels/slideMaster1.xml.rels", &a.xml());
    zip.text("ppt/slideLayouts/slideLayout1.xml", &format!("{XML}<p:sldLayout {NAMES} type=\"titleOnly\" preserve=\"1\"><p:cSld name=\"Title only\"><p:spTree>{empty}{heading}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"));
    b.to("slideMaster", "../slideMasters/slideMaster1.xml", false);
    zip.text("ppt/slideLayouts/_rels/slideLayout1.xml.rels", &b.xml());
    let inside: HashMap<(usize, &str), usize> = all.iter().enumerate().filter_map(|(k, s)| Some(((s.page, s.of.as_deref()?), k + 1))).collect();
    let mut media: Vec<(Vec<u8>, &str)> = vec![];
    let mut charts: Vec<(Item, i64, bool)> = vec![];
    for (k, s) in all.iter().enumerate() {
        let mut links = Links::default();
        links.to("slideLayout", "../slideLayouts/slideLayout1.xml", false);
        let mut d = Drawing::new(s, &pages[s.page], &mut links, &mut media, &mut charts);
        d.goes = inside.iter().filter(|((p, _), n)| *p == s.page && **n != k + 1).map(|((_, id), n)| (id.to_string(), *n)).collect();
        let shapes = d.all();
        let back = s.up.map(|u| format!("<a:hlinkClick r:id=\"{}\" action=\"ppaction://hlinksldjump\" tooltip=\"Back\"/>", links.to("slide", &format!("slide{}.xml", u + 1), false))).unwrap_or_default();
        let way = if s.way.is_empty() { String::new() } else {
            format!("<p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"Where\">{back}</p:cNvPr><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{SIDE}\" y=\"170000\"/><a:ext cx=\"{}\" cy=\"260000\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\"/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en\" sz=\"1200\"><a:solidFill><a:srgbClr val=\"626894\"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>", WIDE - 2.0 * SIDE, esc(&s.way))
        };
        zip.text(&format!("ppt/slides/slide{}.xml", k + 1), &format!("{XML}<p:sld {NAMES}><p:cSld><p:spTree>{empty}<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Title\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en\"/><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>{way}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>", esc(&s.title)));
        zip.text(&format!("ppt/slides/_rels/slide{}.xml.rels", k + 1), &links.xml());
    }
    charts.iter().enumerate().for_each(|(k, (i, letters, title))| super::charts(&mut zip, "ppt", k + 1, i, *letters, *title));
    for (k, (bytes, end)) in media.iter().enumerate() {
        zip.add(&format!("ppt/media/image{}.{end}", k + 1), bytes);
    }
    Ok(zip.done())
}
const NAMES: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";

pub struct Drawing<'a> {
    pub slide: &'a Slide,
    page: &'a Page,
    links: &'a mut Links,
    media: &'a mut Vec<(Vec<u8>, &'static str)>,
    /// Charts of all slides, with the size of their letters, and whether their names stand in them.
    charts: &'a mut Vec<(Item, i64, bool)>,
    pub paint: &'static Paint,
    /// Where the board begins on the slide, and how large one of its points is there.
    x: f64,
    y: f64,
    k: f64,
    /// Where arrows meet a thing elsewhere than in the middle of a side, as shares of its width and height.
    sites: HashMap<String, Vec<(f64, f64)>>,
    /// The number of each shape, for the arrows that hang on it.
    ids: HashMap<String, usize>,
    pub next: usize,
    /// Boxes with a slide of their own.
    goes: HashMap<String, usize>,
    pub out: String,
}
impl<'a> Drawing<'a> {
    fn new(slide: &'a Slide, page: &'a Page, links: &'a mut Links, media: &'a mut Vec<(Vec<u8>, &'static str)>, charts: &'a mut Vec<(Item, i64, bool)>) -> Drawing<'a> {
        let mut all = bounds(&slide.board, &slide.routes);
        // The name of the board stands at the top of the slide already.
        if let Some(t) = slide.board.solids().find(|i| crate::snug::is_title(i) && outline::plain(&outline::line(i.text.split('\n').next().unwrap_or(""))) == slide.title && i.y < all.y + 12.0) {
            let up = t.h - if !t.facts.is_empty() { 56.0 } else if t.text.contains('\n') { 22.0 } else { -10.0 };
            (all.y, all.h) = (all.y + up, all.h - up);
        }
        let k = fitted(&all);
        let (w, h) = (WIDE - 2.0 * SIDE, HIGH - TOP - LOW);
        Drawing { slide, page, links, media, charts, paint: crate::paint::document(&slide.board), x: SIDE + (w - all.w * k) / 2.0 - all.x * k, y: TOP + (h - all.h * k) / 2.0 - all.y * k, k, sites: HashMap::new(), ids: HashMap::new(), next: 10, goes: HashMap::new(), out: String::new() }
    }
    fn all(mut self) -> String {
        let slide = self.slide;
        let mut solids: Vec<&Item> = slide.board.in_order().into_iter().filter(|i| i.is_solid() && i.kind != Kind::Legend).collect();
        // Large sections lie under everything.
        solids.sort_by(|a, b| (b.kind == Kind::Section).cmp(&(a.kind == Kind::Section)).then(if a.kind == Kind::Section { (b.w * b.h).total_cmp(&(a.w * a.h)) } else { std::cmp::Ordering::Equal }));
        for i in &solids {
            self.next += 1;
            self.ids.insert(i.id.clone(), self.next);
        }
        for a in slide.board.arrows() {
            let Some(r) = slide.routes.get(&a.id).filter(|r| r.points.len() > 1) else { continue };
            for (end, p) in [(&a.from, r.points[0]), (&a.to, r.points[r.points.len() - 1])] {
                let Some(i) = end.as_deref().and_then(|e| slide.board.get(e)).filter(|i| !matches!(i.kind, Kind::Table | Kind::Image)) else { continue };
                let at = share(&i.rect(), p);
                let all = self.sites.entry(i.id.clone()).or_default();
                if !MIDDLES.iter().chain(all.iter()).any(|s| near(&i.rect(), *s, at)) {
                    all.push(at);
                }
            }
        }
        self.sites.retain(|_, l| !l.is_empty());
        let mut done: HashSet<&str> = HashSet::new();
        for i in &solids {
            self.thing(i);
            if self.compact(i, &esc(&crate::change::short(&outline::called(i), 80))) {
                done.insert(&i.id);
            }
        }
        for a in slide.board.in_order().into_iter().filter(|i| i.kind == Kind::Arrow) {
            if let Some(r) = slide.routes.get(&a.id) {
                self.arrow(a, r);
            }
        }
        // Their words come on top of all lines.
        for a in slide.board.in_order().into_iter().filter(|a| a.kind == Kind::Arrow && a.snug && !a.text.trim().is_empty()) {
            if let Some(r) = slide.routes.get(&a.id) {
                self.pill(r.label, &a.text, &a.color);
            }
        }
        for i in &solids {
            if !done.contains(i.id.as_str()) { self.sign(i) }
            self.often(i);
            self.total(i);
            self.door(i);
        }
        self.out
    }
    fn place(&self, r: &Rect) -> (i64, i64, i64, i64) {
        ((self.x + r.x * self.k).round() as i64, (self.y + r.y * self.k).round() as i64, (r.w * self.k).round().max(1.0) as i64, (r.h * self.k).round().max(1.0) as i64)
    }
    pub fn size(&self, r: &Rect) -> (i64, i64) {
        let (_, _, w, h) = self.place(r);
        (w, h)
    }
    pub fn at(&self, r: &Rect, more: &str) -> String {
        let (x, y, w, h) = self.place(r);
        format!("<a:xfrm{more}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm>")
    }
    /// The size of letters in hundredths of a point.
    pub fn letters(&self, size: f64) -> i64 {
        ((size * self.k / 127.0) as i64).clamp(100, 40_000)
    }
    pub fn line(&self, color: &str, width: f64, dash: bool, more: &str) -> String {
        if color.is_empty() || color == "none" || color.len() == 9 && color.ends_with("00") {
            return "<a:ln><a:noFill/></a:ln>".into();
        }
        format!("<a:ln w=\"{}\"{}><a:solidFill>{}</a:solidFill>{}{more}</a:ln>", ((width * self.k) as i64).clamp(3175, 38_100), if more == "<a:round/>" { " cap=\"rnd\"" } else { "" }, color_of(color), if dash { "<a:prstDash val=\"dash\"/>" } else { "" })
    }

    fn thing(&mut self, i: &Item) {
        let (id, r) = (self.ids[&i.id], i.rect());
        let name = esc(&crate::change::short(&outline::called(i), 80));
        if crate::compact::is_card(&self.slide.board, i) {
            let (x, y) = crate::compact::CARD;
            self.card(&Rect::new(r.x - x, r.y - y, r.w + 2.0 * x, r.h + 2.0 * y));
        }
        // The lines of a card have one ground, which comes with the first of them.
        if let Some((1, n, true)) = crate::snug::card_line(i) {
            let mut card = r;
            for k in 2..=n {
                let Some(next) = self.slide.board.solids().find(|o| crate::snug::card_line(o) == Some((k, n, true)) && (o.x - r.x).abs() < 2.0 && (o.y - card.bottom()).abs() < 3.0) else { break };
                card = card.union(&next.rect());
            }
            self.card(&card);
        }
        if crate::compact::hidden(i) || super::snug::is(i) && i.kind == Kind::Text {
            return;
        }
        if super::snug::is(i) && i.kind == Kind::Box && i.shape == Shape::Frame {
            return self.picture(i);
        }
        match i.kind {
            Kind::Table if super::chart::real(i) => return self.chart(i, id, &name),
            Kind::Table if crate::echarts::is(i) => {
                let mut i = i.clone();
                if self.told(&i) {
                    i.text = format!("\n{}", i.text.split_once('\n').map_or("", |t| t.1));
                }
                return self.photo(&i, id, &name);
            }
            Kind::Table if crate::chart::is(i) => return self.laid(i, id, &name),
            Kind::Table => return self.table(i, id, &name),
            Kind::Image => return self.photo(i, id, &name),
            Kind::Pen => {
                let own = !i.path.is_empty();
                let filled = own && !matches!(i.fill.as_str(), "" | "none");
                let path = if own { crate::free::path_words(&crate::free::on_board(i), true) } else { crate::draw::pen_path(i) };
                let path = drawn(&[(path, filled)], &r, self.size(&r), &[]);
                let ln = match crate::free::Pen::of(&i.line) {
                    _ if !own => self.line(&if i.color == "ink" { self.paint.text.clone() } else { self.paint.stroke(&i.color) }, crate::draw::pen_width(i.size), false, "<a:round/>"),
                    Some(p) => self.line(&self.paint.own(&p.color, true), p.width, !p.dash.is_empty(), match i.heads {
                        Heads::None => "",
                        Heads::End => "<a:tailEnd type=\"triangle\"/>",
                        Heads::Both => "<a:headEnd type=\"triangle\"/><a:tailEnd type=\"triangle\"/>",
                    }),
                    None => self.line("", 0.0, false, ""),
                };
                let inside = if filled { format!("<a:solidFill>{}</a:solidFill>", color_of(&self.paint.own(&i.fill, false))) } else { "<a:noFill/>".into() };
                let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Drawing\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{path}{inside}{ln}</p:spPr></p:sp>", self.at(&r, ""));
                return;
            }
            _ => {}
        }
        let (mut fill, mut edge, mut width, mut dash) = (String::new(), String::new(), 1.0, false);
        let (mut text, mut second) = (self.paint.text.clone(), self.paint.second.clone());
        match i.kind {
            Kind::Section => {
                edge = if i.style == Style::Bare { String::new() } else if i.color == "ink" { "#C2C8E8".into() } else { self.paint.tone(&i.color) };
                dash = i.style == Style::Dashed;
                if let Some(p) = crate::free::Pen::of(&i.line) {
                    (edge, width, dash) = (self.paint.own(&p.color, true), p.width, !p.dash.is_empty());
                } else if !i.line.is_empty() {
                    edge = String::new();
                }
                if !matches!(i.fill.as_str(), "" | "none") {
                    fill = self.paint.own(&i.fill, false);
                } else if i.snug && i.style != Style::Bare {
                    let (top, low, own) = self.paint.pane(&i.color);
                    // Between its upper and its lower colour.
                    let mid = |k: usize| (u32::from_str_radix(top.get(k..k + 2).unwrap_or("FF"), 16).unwrap_or(255) + u32::from_str_radix(low.get(k..k + 2).unwrap_or("FF"), 16).unwrap_or(255)) / 2;
                    fill = if top.len() == 9 { format!("{}{:02X}", &top[..7], mid(7)) } else { top.clone() };
                    if i.line.is_empty() { edge = own }
                }
            }
            Kind::Box | Kind::Note => {
                let b = self.paint.body(i);
                (text, second) = (b.text, b.second);
                if i.snug && i.kind == Kind::Note && i.color == "ink" && i.meaning.is_none() {
                    text = second.clone();
                }
                if i.style != Style::Bare {
                    (fill, edge, width, dash) = (b.top, b.edge, b.width, b.dash);
                }
            }
            _ => {
                if i.is_literal() {
                    text = self.paint.own(&i.color, true);
                } else if i.color != "ink" {
                    text = self.paint.words(&i.color);
                }
            }
        }
        let short = r.w.min(r.h);
        let shape = match (i.kind, i.shape) {
            (Kind::Text, _) => "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>".to_string(),
            (Kind::Section, _) => round(16.0 / short),
            (_, Shape::Rectangle) => round(3.0 / short),
            (_, Shape::Pill) => round(0.5),
            (_, Shape::Ellipse) => "<a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom>".into(),
            (_, Shape::Diamond) => "<a:prstGeom prst=\"diamond\"><a:avLst/></a:prstGeom>".into(),
            (_, Shape::Cylinder) => format!("<a:prstGeom prst=\"can\"><a:avLst><a:gd name=\"adj\" fmla=\"val {}\"/></a:avLst></a:prstGeom>", (crate::look::lid(&r) * 2.0 / short * 100_000.0).min(50_000.0) as i64),
            _ => round(i.round.unwrap_or(12.0).min(short / 2.0) / short),
        };
        // Only a shape of our own can have places of its own for arrows. A note is one anyway, for its corner.
        let shape = match self.sites.get(&i.id) {
            Some(more) => own(i, &r, self.size(&r), more, self.paint),
            None if i.kind == Kind::Note && !i.snug => own(i, &r, self.size(&r), &[], self.paint),
            None => shape,
        };
        let click = self.goes.get(self.slide.board.shares.get(&i.id).map_or(&i.id, |w| &w.0)).map(|n| format!("<a:hlinkClick r:id=\"{}\" action=\"ppaction://hlinksldjump\"/>", self.links.to("slide", &format!("slide{n}.xml"), false))).unwrap_or_default();
        let paint = if fill.is_empty() { "<a:noFill/>".to_string() } else { format!("<a:solidFill>{}</a:solidFill>", color_of(&fill)) };
        let body = if i.kind == Kind::Section { String::new() } else { self.words(i, &text, &second) };
        let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\">{click}</p:cNvPr><p:cNvSpPr{}/><p:nvPr/></p:nvSpPr><p:spPr>{}{shape}{paint}{}</p:spPr>{body}</p:sp>", if i.kind == Kind::Text { " txBox=\"1\"" } else { "" }, self.at(&r, ""), self.line(&edge, width, dash, ""));
        if i.kind == Kind::Section && !i.snug && !i.text.trim().is_empty() {
            // Its name stands above it, as on the board.
            self.next += 1;
            let color = if i.color == "ink" { self.paint.text.clone() } else { self.paint.words(&i.color) };
            let t = crate::look::title(i);
            let size = self.letters(crate::look::font_size(i.kind, i.size)).max(900);
            let r = Rect::new(i.x + 4.0, t.y, i.w - 4.0, i.y - t.y);
            let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{name}, name\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en\" sz=\"{size}\" b=\"1\"><a:solidFill>{}</a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>", self.next, self.at(&r, ""), color_of(&color), esc(&i.text.replace('\n', " ")));
        }
    }

    fn words(&mut self, i: &Item, text: &str, second: &str) -> String {
        // Letters of other programs are a little wider or narrower. A smaller edge gives them room.
        let (mut side, above, below) = crate::look::insets(i);
        let (mut above, mut below) = (above - 3.5, below - 3.5);
        let centre = i.align.map_or(i.kind == Kind::Box, |a| a == Align::Center);
        if i.kind != Kind::Box || !matches!(i.shape, Shape::Ellipse | Shape::Diamond) {
            // Words in the middle need hardly any, and Quick Look on a Mac would push them aside by it.
            side *= if centre { 0.3 } else { 0.75 };
        }
        if centre && matches!(i.shape, Shape::Rounded | Shape::Rectangle | Shape::Pill) {
            (above, below) = (2.0, 2.0);
        }
        // The round shapes of Office know themselves where words have room. Ours say it here.
        if i.kind == Kind::Box && !self.sites.contains_key(&i.id) {
            match i.shape {
                Shape::Ellipse | Shape::Diamond => (side, above, below) = (2.0, 1.0, 1.0),
                Shape::Cylinder => (above, below) = (5.0, 4.0),
                _ => {}
            }
        }
        let inset = |v: f64| (v.max(0.0) * self.k) as i64;
        let (mut right, mut centre) = (side, centre);
        if crate::snug::is_row(i) {
            let (l, r, a, b) = crate::look::sides(i);
            // Two points for letters that are wider than ours.
            (side, right, above, below, centre) = (l, r - 2.0, a - 3.0, b - 3.0, i.align == Some(Align::Center));
        }
        let anchor = if matches!(i.kind, Kind::Text) || crate::snug::card_line(i).is_some() { "t" } else { "ctr" };
        let mut out = format!("<p:txBody><a:bodyPr wrap=\"square\" lIns=\"{}\" rIns=\"{}\" tIns=\"{}\" bIns=\"{}\" anchor=\"{anchor}\"><a:normAutofit/></a:bodyPr><a:lstStyle/>", inset(side), inset(right), inset(above), inset(below));
        let own = crate::free::letters(i);
        let usual = crate::look::font_size(i.kind, i.size);
        let first = own.map_or(usual, |l| l.0);
        let under = crate::look::look().under[i.size.word()] * first / usual;
        let bold = own.map_or(i.kind == Kind::Box || i.kind == Kind::Text && matches!(i.size, Size::L | Size::Xl), |l| l.1 > 600);
        if i.is_literal() {
            out = out.replacen("wrap=\"square\"", "wrap=\"none\"", 1).replacen("<a:normAutofit/>", "", 1);
        }
        let all = outline::lines(&Item { text: crate::facts::shown(i).into_owned(), ..i.clone() });
        let named = i.kind == Kind::Box && all.first().is_some_and(|l| l.lead.is_none());
        for (n, l) in all.iter().enumerate() {
            let (size, color, b) = if named && n > 0 { (under, second, false) } else { (first, text, bold && (n == 0 || i.kind == Kind::Text)) };
            out.push_str(&self.paragraph(l, size, color, b, centre && l.lead.is_none(), i.done == Some(true)));
        }
        if all.is_empty() {
            out.push_str("<a:p><a:endParaRPr lang=\"en\"/></a:p>");
        }
        out + "</p:txBody>"
    }
    fn paragraph(&mut self, l: &Line, size: f64, color: &str, bold: bool, centre: bool, done: bool) -> String {
        let step = (size * 1.4 * self.k) as i64;
        let left = step * (l.level as i64 + 1);
        let back = outline::from_right(&outline::plain(l));
        let algn = format!("{}{}", if centre { "ctr" } else if back { "r" } else { "l" }, if back { "\" rtl=\"1" } else { "" });
        let (how, before) = match &l.lead {
            None => (format!("<a:pPr algn=\"{algn}\"><a:buNone/></a:pPr>"), ""),
            Some(Lead::Dot) => (format!("<a:pPr marL=\"{left}\" indent=\"-{step}\" algn=\"{algn}\"><a:buFont typeface=\"Arial\"/><a:buChar char=\"&#8226;\"/></a:pPr>"), ""),
            Some(Lead::Number(n)) => (format!("<a:pPr marL=\"{left}\" indent=\"-{step}\" algn=\"{algn}\"><a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"arabicPeriod\" startAt=\"{}\"/></a:pPr>", n.trim_end_matches('.').parse::<u32>().unwrap_or(1).max(1)), ""),
            Some(Lead::Check(d)) => (format!("<a:pPr marL=\"{left}\" indent=\"-{step}\" algn=\"{algn}\"><a:buNone/></a:pPr>"), if *d { "\u{2612} " } else { "\u{2610} " }),
        };
        let mut out = format!("<a:p>{how}");
        let sz = self.letters(size);
        if !before.is_empty() {
            let _ = write!(out, "<a:r><a:rPr lang=\"en\" sz=\"{sz}\"><a:solidFill>{}</a:solidFill></a:rPr><a:t>{before}</a:t></a:r>", color_of(color));
        }
        for (t, m) in &l.runs {
            let link = m.link.as_ref().filter(|l| crate::rich::safe(l)).map(|l| format!("<a:hlinkClick r:id=\"{}\"/>", self.links.to("hyperlink", l, true))).unwrap_or_default();
            let high = if m.high { "<a:highlight><a:srgbClr val=\"FFF2A8\"/></a:highlight>" } else { "" };
            let face = if m.code { "<a:latin typeface=\"Consolas\"/><a:cs typeface=\"Consolas\"/>" } else { "<a:latin typeface=\"+mn-lt\"/>" };
            let _ = write!(out, "<a:r><a:rPr lang=\"en\" sz=\"{sz}\"{}{}><a:solidFill>{}</a:solidFill>{high}{face}{link}</a:rPr><a:t>{}</a:t></a:r>", if bold || m.bold { " b=\"1\"" } else { "" }, if m.strike || done { " strike=\"sngStrike\"" } else { "" }, color_of(color), esc(t));
        }
        out + "</a:p>"
    }

    fn table(&mut self, i: &Item, id: usize, name: &str) {
        let g = crate::table::grid(i);
        let (title, rows) = crate::table::read(&i.text);
        let head = g.ys[0];
        if !title.is_empty() {
            self.next += 1;
            let size = self.letters(crate::look::font_size(Kind::Section, i.size)).max(900);
            let r = Rect::new(i.x, i.y, i.w, head * 0.8);
            let words = esc(&outline::plain(&outline::line(&title)));
            let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{name}, name\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\"/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en\" sz=\"{size}\" b=\"1\"><a:solidFill>{}</a:solidFill></a:rPr><a:t>{words}</a:t></a:r></a:p></p:txBody></p:sp>", self.next, self.at(&r, ""), color_of(&self.paint.text));
        }
        let r = Rect::new(i.x, i.y + head, i.w, i.h - head);
        let (x, y, w, h) = self.place(&r);
        let cols: String = g.xs.windows(2).map(|p| format!("<a:gridCol w=\"{}\"/>", ((p[1] - p[0]) * self.k) as i64)).collect();
        let edge = |side: &str, color: &str, w: f64| if color.is_empty() { format!("<a:{side} w=\"0\"><a:noFill/></a:{side}>") } else { format!("<a:{side} w=\"{}\"><a:solidFill>{}</a:solidFill></a:{side}>", (w * 9525.0) as i64, color_of(color)) };
        let size = crate::look::font_size(i.kind, i.size);
        let mut body = String::new();
        for (n, row) in rows.iter().enumerate() {
            let _ = write!(body, "<a:tr h=\"{}\">", ((g.ys[n + 1] - g.ys[n]) * self.k) as i64);
            for (k, cell) in row.iter().enumerate() {
                let (words, tint) = crate::table::tint(cell);
                let color = if tint.as_deref() == Some("hurts") { "#B43728".to_string() } else if n == 0 { self.paint.second.clone() } else { self.paint.text.clone() };
                let mut p = self.paragraph(&outline::line(words), size, &color, k == 0 && n > 0, g.sides[n][k] == Side::Center, false);
                if g.sides[n][k] == Side::Right {
                    p = p.replacen("algn=\"l\"", "algn=\"r\"", 1);
                }
                let back = g.tints[n].get(k).cloned().flatten().filter(|t| t != "aim" && t != "hurts").map_or("<a:noFill/>".to_string(), |t| format!("<a:solidFill>{}</a:solidFill>", color_of(&self.paint.wash(&t))));
                let pad = (7.0 * self.k) as i64;
                let low = if n == 0 { edge("lnB", "#7880C0", 1.5) } else { edge("lnB", "#D5D9F0", 1.0) };
                let _ = write!(body, "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{p}</a:txBody><a:tcPr marL=\"{pad}\" marR=\"{pad}\" marT=\"{0}\" marB=\"{0}\" anchor=\"ctr\">{1}{2}{3}{low}{back}</a:tcPr></a:tc>", pad / 3, edge("lnL", "", 0.0), edge("lnR", "", 0.0), edge("lnT", "", 0.0));
            }
            body.push_str("</a:tr>");
        }
        let _ = write!(self.out, "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr firstRow=\"1\"/><a:tblGrid>{cols}</a:tblGrid>{body}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>");
    }
    /// Whether the slide has the name of this chart already.
    fn told(&self, i: &Item) -> bool {
        self.slide.title == outline::called_table(i)
    }
    /// A chart of PowerPoint itself, with its numbers behind it.
    fn chart(&mut self, i: &Item, id: usize, name: &str) {
        self.charts.push((i.clone(), self.letters(13.5), !self.told(i)));
        let link = self.links.to("chart", &format!("../charts/chart{}.xml", self.charts.len()), false);
        let (x, y, w, h) = self.place(&i.rect());
        let _ = write!(self.out, "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm><a:graphic><a:graphicData uri=\"{0}\"><c:chart xmlns:c=\"{0}\" r:id=\"{link}\"/></a:graphicData></a:graphic></p:graphicFrame>", super::chart::CHART);
    }
    /// One large number and its small line have no chart in PowerPoint, so they are words and shapes as on the board.
    fn laid(&mut self, i: &Item, id: usize, name: &str) {
        let mut i = i.clone();
        if self.told(&i) {
            i.text = format!("\n{}", i.text.split_once('\n').map_or("", |t| t.1));
        }
        // Office keeps this much room around the name of a chart, and this one may stand beside some.
        (i.x, i.y) = (i.x + 50_000.0 / self.k, i.y + 50_000.0 / self.k);
        let i = &i;
        let p = crate::plot::plan(i);
        let c = crate::chart::read(i);
        let label = |d: &mut Self, words: &str, size: f64, color: &str, bold: bool, r: Rect| {
            d.next += 1;
            let _ = write!(d.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{name}, words\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en\" sz=\"{}\"{}><a:solidFill>{}</a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>", d.next, d.at(&r, ""), d.letters(size), if bold { " b=\"1\"" } else { "" }, color_of(color), esc(words));
        };
        let (text, high) = (self.paint.text.clone(), crate::rich::height(&crate::plot::name_rows(i, &c.name)));
        if high > 0.0 {
            label(self, &outline::plain(&outline::line(&c.name)), crate::look::font_size(Kind::Section, i.size), &text, true, Rect::new(i.x, i.y, i.w, high));
        }
        for l in &p.labels {
            let r = l.rect();
            label(self, &l.text, l.size, &self.paint.chart_ink(&l.ink), l.bold || l.role == crate::look::Role::Heading, Rect::new(i.x + r.x, i.y + r.y, r.w, r.h));
        }
        for (n, m) in p.marks.iter().enumerate() {
            let ink = self.paint.chart_ink(&m.ink);
            let (r, shape) = match m.what {
                "dot" => (Rect::new(i.x + m.at[0] - m.at[2], i.y + m.at[1] - m.at[2], 2.0 * m.at[2], 2.0 * m.at[2]), format!("<a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom><a:solidFill>{}</a:solidFill>{}", color_of(&ink), self.line("#FFFFFF", 2.0, false, ""))),
                "arrow" => {
                    let r = Rect::new(i.x + m.at[0] - m.at[2] / 2.0, i.y + m.at[1] - m.at[2] / 2.0, m.at[2], m.at[2]);
                    (r, format!("<a:prstGeom prst=\"{}Arrow\"><a:avLst/></a:prstGeom><a:solidFill>{}</a:solidFill>{}", ["up", "right", "down"][m.at[3] as usize], color_of(&ink), self.line("", 0.0, false, "")))
                }
                "line" => {
                    let xs = || m.at.iter().step_by(2).copied();
                    let ys = || m.at.iter().skip(1).step_by(2).copied();
                    let (x, y) = (xs().fold(f64::INFINITY, f64::min), ys().fold(f64::INFINITY, f64::min));
                    let r = Rect::new(i.x + x, i.y + y, xs().fold(0.0, f64::max) - x, (ys().fold(0.0, f64::max) - y).max(1.0));
                    let d: String = m.at.chunks(2).enumerate().map(|(k, p)| format!("{}{} {}", if k == 0 { "M" } else { "L" }, i.x + p[0], i.y + p[1])).collect();
                    (r, format!("{}<a:noFill/>{}", drawn(&[(d, false)], &r, self.size(&r), &[]), self.line(&ink, 2.6, false, "<a:round/>")))
                }
                "bar" if i.style == Style::Compare => (Rect::new(i.x + m.at[0], i.y + m.at[1], m.at[2], m.at[3]), format!("{}<a:solidFill>{}</a:solidFill>{}", round(0.5), color_of(&ink), self.line("", 0.0, false, ""))),
                _ => continue,
            };
            self.next += 1;
            let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{name}, {}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{shape}</p:spPr></p:sp>", if n == 0 { id } else { self.next }, m.what, self.at(&r, ""));
        }
    }
    fn photo(&mut self, i: &Item, id: usize, name: &str) {
        let Some((bytes, end)) = picture(&self.page.files, i) else { return };
        let n = self.media.iter().position(|m| m.0 == bytes).unwrap_or_else(|| {
            self.media.push((bytes, end));
            self.media.len() - 1
        }) + 1;
        let link = self.links.to("image", &format!("../media/image{n}.{end}"), false);
        let _ = write!(self.out, "<p:pic><p:nvPicPr><p:cNvPr id=\"{id}\" name=\"{name}\" descr=\"{name}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"{link}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>", self.at(&i.rect(), ""));
    }

    /// Which of the places where a line can hang on a shape is the one it hangs on. Office counts them from the top, against
    /// the clock.
    fn site(&self, id: &str, p: (f64, f64)) -> Option<(usize, usize)> {
        let i = self.slide.board.get(id)?;
        let r = i.rect();
        let at = share(&r, p);
        if self.sites.contains_key(id) || i.kind == Kind::Note {
            let more = self.sites.get(id).map_or(&[][..], Vec::as_slice);
            return MIDDLES.iter().chain(more).position(|s| near(&r, *s, at)).map(|n| (self.ids[id], n));
        }
        let far = [(p.1 - r.y).abs(), (p.0 - r.x).abs(), (p.1 - r.bottom()).abs(), (p.0 - r.right()).abs()];
        let side = (0..4).min_by(|a, b| far[*a].total_cmp(&far[*b]))?;
        // It would be drawn from the middle of the side, which is not where it is.
        if i.kind == Kind::Table || !near(&r, MIDDLES[side], at) {
            return None;
        }
        Some((self.ids[id], match (i.kind, i.shape) {
            (Kind::Box, Shape::Ellipse) => side * 2,
            (Kind::Box, Shape::Cylinder) => side + 1,
            _ => side,
        }))
    }
    fn arrow(&mut self, a: &Item, r: &Route) {
        self.next += 1;
        let id = self.next;
        let color = self.paint.stroke(&a.color);
        let mut p: Vec<(f64, f64)> = vec![];
        // Points on one line say nothing new.
        for q in &r.points {
            let n = p.len();
            if n > 1 && ((p[n - 1].0 - p[n - 2].0).abs() < 0.01 && (q.0 - p[n - 1].0).abs() < 0.01 || (p[n - 1].1 - p[n - 2].1).abs() < 0.01 && (q.1 - p[n - 1].1).abs() < 0.01) {
                p[n - 1] = *q;
            } else if n == 0 || (p[n - 1].0 - q.0).abs() + (p[n - 1].1 - q.1).abs() > 0.01 {
                p.push(*q);
            }
        }
        if p.len() < 2 {
            return;
        }
        let head = |on: bool, end: &str| if on { format!("<a:{end} type=\"triangle\" w=\"lg\" len=\"lg\"/>") } else { String::new() };
        let ends = head(a.heads == Heads::Both, "headEnd") + &head(a.heads != Heads::None, "tailEnd");
        let ln = self.line(&color, 1.8, a.style == Style::Dashed, &format!("<a:round/>{ends}"));
        let (first, last) = (p[0], p[p.len() - 1]);
        let hang = |tag: &str, e: &Option<String>, at: (f64, f64)| e.as_deref().and_then(|e| self.site(e, at)).map(|(id, idx)| format!("<a:{tag} id=\"{id}\" idx=\"{idx}\"/>")).unwrap_or_default();
        let hangs = hang("stCxn", &a.from, first) + &hang("endCxn", &a.to, last);
        let area = Rect::new(first.0.min(last.0), first.1.min(last.1), (last.0 - first.0).abs(), (last.1 - first.1).abs());
        let made = match bent(&p) {
            Some((shape, turn)) => {
                // A turned shape is placed as if it stood upright around the same middle.
                let r = if turn.contains("rot") { Rect::new(area.cx() - area.h / 2.0, area.cy() - area.w / 2.0, area.h, area.w) } else { area };
                format!("<p:cxnSp><p:nvCxnSpPr><p:cNvPr id=\"{id}\" name=\"Arrow\"/><p:cNvCxnSpPr>{hangs}</p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr>{}{shape}{ln}</p:spPr></p:cxnSp>", self.at(&r, &turn))
            }
            None => {
                let all = Rect::around(&p.iter().map(|q| Rect::new(q.0, q.1, 0.0, 0.0)).collect::<Vec<_>>()).unwrap_or(area);
                let d: String = p.iter().enumerate().map(|(k, q)| format!("{}{} {}", if k == 0 { "M" } else { "L" }, q.0 - all.x, q.1 - all.y)).collect();
                format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Arrow\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/>{ln}</p:spPr></p:sp>", self.at(&all, ""), drawn(&[(d, false)], &all, self.size(&all), &[]))
            }
        };
        self.out.push_str(&made);
        if a.snug && !a.text.trim().is_empty() {
            return;
        }
        if let Some(l) = crate::look::label(a) {
            self.next += 1;
            let words: String = l.lines.iter().map(|t| format!("<a:p><a:pPr algn=\"ctr\"/><a:r><a:rPr lang=\"en\" sz=\"{}\"><a:solidFill>{}</a:solidFill></a:rPr><a:t>{}</a:t></a:r></a:p>", self.letters(l.size), color_of(&self.paint.label), esc(t))).collect();
            // Their letters are narrower than ours. A wider ground would hide more of the arrow than it has to.
            let r = Rect::new(r.label.0 - l.w * 0.46 - 2.0, r.label.1 - l.h / 2.0, l.w * 0.92 + 4.0, l.h);
            let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"Words on an arrow\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill></p:spPr><p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/>{words}</p:txBody></p:sp>", self.next, self.at(&r, ""));
        }
    }

    /// A box with something inside says how much that is, as on the board. A click leads to its slide.
    fn door(&mut self, i: &Item) {
        let with = self.slide.board.shares.get(&i.id);
        // The inside of another box is on the slide of that one.
        let (Some(n), Some(goes)) = (self.slide.board.inner.get(&i.id).map(|c| c.0), self.goes.get(with.map_or(&i.id, |w| &w.0)).copied()) else { return };
        let r = i.rect();
        let (says, at) = crate::draw::door_at(i, &r, n, with, self.slide.board.sums.get(&i.id), &self.paint);
        let says = esc(&says);
        let link = self.links.to("slide", &format!("slide{goes}.xml"), false);
        self.next += 1;
        let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"{n} parts inside\"><a:hlinkClick r:id=\"{link}\" action=\"ppaction://hlinksldjump\"/></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>{}</p:spPr><p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/><a:p><a:pPr algn=\"ctr\"/><a:r><a:rPr lang=\"en\" sz=\"{}\"><a:solidFill>{}</a:solidFill><a:latin typeface=\"+mn-lt\"/></a:rPr><a:t>{says} \u{203A}</a:t></a:r></a:p></p:txBody></p:sp>",
            self.next, self.at(&at, ""), round(0.5), self.line(&self.paint.line, 1.1, false, ""), self.letters(12.5), color_of(&self.paint.text));
    }
    /// What the numbers in a section come to.
    fn total(&mut self, i: &Item) {
        let Some(s) = self.slide.board.sums.get(&i.id).filter(|_| i.kind == Kind::Section) else { return };
        let (r, words) = crate::draw::total_at(i, self.slide.board.walls.contains(&i.id), s, &self.paint);
        if i.snug && !self.slide.board.walls.contains(&i.id) {
            let color = if i.color == "ink" { self.paint.text.clone() } else { self.paint.words(&i.color) };
            return self.say(&r, "Sum", "r", &[(&words, crate::snug::heading_size(i), &color, true)]);
        }
        self.next += 1;
        let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"Sum\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>{}</p:spPr><p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/><a:p><a:pPr algn=\"ctr\"/><a:r><a:rPr lang=\"en\" sz=\"{}\"><a:solidFill>{}</a:solidFill><a:latin typeface=\"+mn-lt\"/></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>",
            self.next, self.at(&r, ""), round(0.5), self.line(&self.paint.line, 1.1, false, ""), self.letters(12.5), color_of(&self.paint.text), esc(&words));
    }
    /// How often it is there, on the corner at the right.
    fn often(&mut self, i: &Item) {
        let Some((r, words)) = crate::draw::times_at(i, false) else { return };
        self.next += 1;
        let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"There {} times\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>{}</p:spPr><p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/><a:p><a:pPr algn=\"ctr\"/><a:r><a:rPr lang=\"en\" sz=\"{}\"><a:solidFill>{}</a:solidFill><a:latin typeface=\"+mn-lt\"/></a:rPr><a:t>{words}</a:t></a:r></a:p></p:txBody></p:sp>",
            self.next, i.times, self.at(&r, ""), round(0.5), self.line(&self.paint.line, 1.1, false, ""), self.letters(13.0), color_of(&self.paint.text));
    }
    /// What a thing means, in a small circle at its corner.
    fn sign(&mut self, i: &Item) {
        for (n, d) in crate::draw::signs(i).into_iter().enumerate() {
            let b = self.paint.badge(i);
            let size = if i.kind == Kind::Text { 26.0 } else { 30.0 };
            let (x, y) = crate::draw::badge_at(i);
            let x = x + n as f64 * size * if i.kind == Kind::Section { -0.86 } else { 0.86 };
            let disc = Rect::new(x - size / 2.0, y - size / 2.0, size, size);
            let sign = Rect::new(x - size * 0.27, y - size * 0.27, size * 0.54, size * 0.54);
            self.next += 2;
            let ring = self.line(if b.ring.is_empty() { &b.back } else { &b.ring }, 1.2, false, "");
            let _ = write!(self.out, "<p:grpSp><p:nvGrpSpPr><p:cNvPr id=\"{}\" name=\"Sign\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{}</p:grpSpPr>", self.next + 100_000, self.at(&disc, "").replace("</a:xfrm>", &{ let (x, y, w, h) = self.place(&disc); format!("<a:chOff x=\"{x}\" y=\"{y}\"/><a:chExt cx=\"{w}\" cy=\"{h}\"/></a:xfrm>") }));
            let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"Circle\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom><a:solidFill>{}</a:solidFill>{ring}</p:spPr></p:sp>", self.next - 1, self.at(&disc, ""), color_of(&b.back));
            let _ = write!(self.out, "<p:sp><p:nvSpPr><p:cNvPr id=\"{}\" name=\"Icon\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/>{}</p:spPr></p:sp></p:grpSp>", self.next, self.at(&sign, ""), drawn(&[(d.to_string(), false)], &Rect::new(0.0, 0.0, 24.0, 24.0), self.size(&sign), &[]), self.line(&b.ink, 1.5, false, "<a:round/>"));
        }
    }
}

/// `#RRGGBB`, with two more digits for how much one sees of it. Mixed with the white of the slide here, because not every
/// program that shows slides knows colours one sees through.
pub fn color_of(c: &str) -> String {
    let much = c.get(7..9).and_then(|a| u32::from_str_radix(a, 16).ok()).unwrap_or(255);
    let part = |k: usize| u32::from_str_radix(&hex(c)[k..k + 2], 16).unwrap_or(0) * much / 255 + 255 - much;
    format!("<a:srgbClr val=\"{:02X}{:02X}{:02X}\"/>", part(0), part(2), part(4))
}
pub fn round(share: f64) -> String {
    format!("<a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {}\"/></a:avLst></a:prstGeom>", (share * 100_000.0).clamp(0.0, 50_000.0) as i64)
}

/// A way with corners as one of the lines of Office, with how it is turned. `None` if there is no such line for it.
pub fn bent(p: &[(f64, f64)]) -> Option<(String, String)> {
    let (a, b) = (p[0], *p.last()?);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if p.len() == 2 {
        let flip = format!("{}{}", if dx < 0.0 { " flipH=\"1\"" } else { "" }, if dy < 0.0 { " flipV=\"1\"" } else { "" });
        return Some(("<a:prstGeom prst=\"line\"><a:avLst/></a:prstGeom>".replace("line", "straightConnector1"), flip));
    }
    let straight = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 0.5 || (a.1 - b.1).abs() < 0.5;
    if p.len() > 6 || dx.abs() < 1.0 || dy.abs() < 1.0 || !p.windows(2).all(|w| straight(w[0], w[1])) {
        return None;
    }
    // Along: the way it sets out. The line of Office always sets out to the right and ends below, so it is turned and flipped.
    let flat = (p[1].0 - a.0).abs() > (p[1].1 - a.1).abs();
    let turn = if flat {
        format!("{}{}", if dx < 0.0 { " flipH=\"1\"" } else { "" }, if dy < 0.0 { " flipV=\"1\"" } else { "" })
    } else {
        let flip = (dy > 0.0) == (dx > 0.0);
        format!(" rot=\"{}\"{}", if dy > 0.0 { 5_400_000 } else { 16_200_000 }, if flip { " flipV=\"1\"" } else { "" })
    };
    // How far each corner is on the way from one end to the other, in thousandths of a percent.
    let along = |q: (f64, f64)| if flat { (q.0 - a.0) / dx } else { (q.1 - a.1) / dy };
    let across = |q: (f64, f64)| if flat { (q.1 - a.1) / dy } else { (q.0 - a.0) / dx };
    let parts: Vec<f64> = (1..p.len().saturating_sub(2)).map(|k| if k % 2 == 1 { along(p[k]) } else { across(p[k]) }).collect();
    if parts.iter().any(|v| v.abs() > 200.0) {
        return None;
    }
    let guides: String = parts.iter().enumerate().map(|(k, v)| format!("<a:gd name=\"adj{}\" fmla=\"val {}\"/>", k + 1, (v * 100_000.0).round() as i64)).collect();
    Some((format!("<a:prstGeom prst=\"bentConnector{}\"><a:avLst>{guides}</a:avLst></a:prstGeom>", p.len() - 1), turn))
}

/// The places every shape has for arrows, in the order of Office: above, on the left, below, on the right.
const MIDDLES: [(f64, f64); 4] = [(0.5, 0.0), (0.0, 0.5), (0.5, 1.0), (1.0, 0.5)];
fn share(r: &Rect, p: (f64, f64)) -> (f64, f64) {
    ((p.0 - r.x) / r.w.max(1.0), (p.1 - r.y) / r.h.max(1.0))
}
fn near(r: &Rect, a: (f64, f64), b: (f64, f64)) -> bool {
    ((a.0 - b.0) * r.w).abs() < 1.5 && ((a.1 - b.1) * r.h).abs() < 1.5
}
/// A thing with our own outline, and with places for arrows wherever they are needed.
fn own(i: &Item, r: &Rect, size: (i64, i64), more: &[(f64, f64)], paint: &Paint) -> String {
    let mut all = vec![(crate::draw::outline(i.kind, i.shape, r, 0.0, paint), true)];
    if i.kind == Kind::Note {
        let f = crate::draw::FOLD.min(r.w / 2.0).min(r.h / 2.0);
        all.push((format!("M{0} {1}V{2}H{3}", r.right() - f, r.bottom(), r.bottom() - f, r.right()), false));
    }
    if i.kind == Kind::Box && i.shape == Shape::Cylinder {
        let l = crate::look::lid(r);
        all.push((format!("M{} {}a{} {l} 0 0 0 {} 0", r.x, r.y + l, r.w / 2.0, r.w), false));
    }
    drawn(&all, r, size, &MIDDLES.iter().chain(more).copied().collect::<Vec<_>>())
}

/// Paths of ours as a shape, each filled or only a line. `room` is the area their numbers are in, `sites` are the places for
/// arrows. `size` is how large it gets on the slide: written in its units there is nothing to scale, which some programs forget.
pub fn drawn(paths: &[(String, bool)], room: &Rect, size: (i64, i64), sites: &[(f64, f64)]) -> String {
    let all: String = paths.iter().map(|(d, full)| format!("<a:path w=\"{}\" h=\"{}\"{}>{}</a:path>", size.0, size.1, if *full { "" } else { " fill=\"none\"" }, steps(d, room, size))).collect();
    let guides: String = sites.iter().enumerate().map(|(k, s)| format!("<a:gd name=\"x{k}\" fmla=\"*/ w {} 100000\"/><a:gd name=\"y{k}\" fmla=\"*/ h {} 100000\"/>", (s.0 * 100_000.0).round() as i64, (s.1 * 100_000.0).round() as i64)).collect();
    // The way an arrow comes in at each place.
    let turn = |s: &(f64, f64)| {
        let far = [(1.0 - s.0).abs(), (1.0 - s.1).abs(), s.0.abs(), s.1.abs()];
        (0..4).min_by(|a, b| far[*a].total_cmp(&far[*b])).unwrap_or(0) * 5_400_000
    };
    let places: String = sites.iter().enumerate().map(|(k, s)| format!("<a:cxn ang=\"{}\"><a:pos x=\"x{k}\" y=\"y{k}\"/></a:cxn>", turn(s))).collect();
    format!("<a:custGeom><a:avLst/><a:gdLst>{guides}</a:gdLst><a:ahLst/><a:cxnLst>{places}</a:cxnLst><a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/><a:pathLst>{all}</a:pathLst></a:custGeom>")
}
fn steps(d: &str, room: &Rect, size: (i64, i64)) -> String {
    use resvg::usvg::{self, Node, tiny_skia_path::PathSegment as S};
    // The drawing library knows all the short ways to write a path.
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"{2} {3} {0} {1}\"><path d=\"{d}\" fill=\"none\" stroke=\"#000\"/></svg>", room.w.max(1.0), room.h.max(1.0), room.x, room.y);
    let mut out = String::new();
    let (kx, ky) = (size.0 as f64 / room.w.max(1.0), size.1 as f64 / room.h.max(1.0));
    if let Ok(tree) = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()) {
        let mut all = vec![tree.root()];
        while let Some(g) = all.pop() {
            for c in g.children() {
                match c {
                    Node::Group(g) => all.push(g),
                    Node::Path(p) => {
                        let Some(path) = p.data().clone().transform(p.abs_transform()) else { continue };
                        for s in path.segments() {
                            let pt = |p: usvg::tiny_skia_path::Point| format!("<a:pt x=\"{}\" y=\"{}\"/>", (f64::from(p.x) * kx).round() as i64, (f64::from(p.y) * ky).round() as i64);
                            let _ = match s {
                                S::MoveTo(p) => write!(out, "<a:moveTo>{}</a:moveTo>", pt(p)),
                                S::LineTo(p) => write!(out, "<a:lnTo>{}</a:lnTo>", pt(p)),
                                S::QuadTo(a, b) => write!(out, "<a:quadBezTo>{}{}</a:quadBezTo>", pt(a), pt(b)),
                                S::CubicTo(a, b, c) => write!(out, "<a:cubicBezTo>{}{}{}</a:cubicBezTo>", pt(a), pt(b), pt(c)),
                                S::Close => write!(out, "<a:close/>"),
                            };
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

fn theme() -> String {
    let color = |name: &str, c: &str| format!("<a:{name}><a:srgbClr val=\"{c}\"/></a:{name}>");
    let colors: String = [("dk1", "343A62"), ("lt1", "FFFFFF"), ("dk2", "424874"), ("lt2", "F3F0F9"), ("accent1", "474E83"), ("accent2", "B43728"), ("accent3", "3F8F6B"), ("accent4", "B98A2C"), ("accent5", "3D7FA6"), ("accent6", "7C5BA6"), ("hlink", "3B49A8"), ("folHlink", "626894")].iter().map(|(n, c)| color(n, c)).collect();
    let font = |name: &str| format!("<a:{name}><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:{name}>");
    let fill = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let line = |w: usize| format!("<a:ln w=\"{w}\">{fill}</a:ln>");
    let effect = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    format!("{XML}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Board\"><a:themeElements><a:clrScheme name=\"Board\">{colors}</a:clrScheme><a:fontScheme name=\"Board\">{}{}</a:fontScheme><a:fmtScheme name=\"Board\"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst><a:lnStyleLst>{}{}{}</a:lnStyleLst><a:effectStyleLst>{effect}{effect}{effect}</a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>", font("majorFont"), font("minorFont"), line(9525), line(12_700), line(19_050))
}
