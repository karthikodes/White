//! A board as a PDF: lines stay lines and words stay words, sharp at any size and there to be selected. Our letters go
//! into the file, each font once. Written by hand, because the drawing library already says where every line and
//! letter is, and all else a PDF needs is little.

use crate::draw::{Picture, tree_of};
use resvg::usvg::{self, Group, ImageKind, Node, Transform, tiny_skia_path::PathSegment};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

/// Points of a PDF for one of ours, as a browser prints it, and the largest page there can be.
const POINT: f32 = 0.75;
const LARGEST: f32 = 14_400.0;

/// One colour for a paint, and how much one sees of it. The middle stands for a fade: on a document nobody misses it.
fn flat(paint: &usvg::Paint) -> (usvg::Color, f32) {
    let stops = match paint {
        usvg::Paint::Color(c) => return (*c, 1.0),
        usvg::Paint::LinearGradient(g) => g.stops(),
        usvg::Paint::RadialGradient(g) => g.stops(),
        usvg::Paint::Pattern(_) => return (usvg::Color::black(), 1.0),
    };
    let (Some(a), Some(b)) = (stops.first(), stops.last()) else { return (usvg::Color::black(), 1.0) };
    let mid = |x: u8, y: u8| ((x as u16 + y as u16) / 2) as u8;
    let (p, q) = (a.color(), b.color());
    (usvg::Color::new_rgb(mid(p.red, q.red), mid(p.green, q.green), mid(p.blue, q.blue)), (a.opacity().get() + b.opacity().get()) / 2.0)
}
/// One page for each picture.
pub fn write(pages: &[Picture], title: &str) -> Result<Vec<u8>, String> {
    let mut file = File::default();
    let (catalog, all) = (file.keep(), file.keep());
    let mut kids = vec![];
    for p in pages {
        let tree = tree_of(p)?;
        let k = POINT.min(LARGEST / tree.size().width().max(tree.size().height()));
        let (w, h) = (tree.size().width() * k, tree.size().height() * k);
        let mut page = Page { file: &mut file, tree: &tree, out: format!("{} 0 0 {} 0 {} cm\n", n(k), n(-k), n(h)), fonts: BTreeMap::new(), pictures: vec![], veils: BTreeMap::new() };
        page.group(tree.root(), Transform::identity(), 1.0);
        let Page { out, fonts, pictures, veils, .. } = page;
        let content = file.stream("", out.as_bytes());
        let named = |all: Vec<(String, usize)>| all.iter().map(|(name, id)| format!("/{name} {id} 0 R")).collect::<String>();
        let fonts = named(fonts.into_iter().map(|(k, id)| (format!("F{k}"), id)).collect());
        let pictures = named(pictures.into_iter().enumerate().map(|(k, id)| (format!("P{k}"), id)).collect());
        let veils: String = veils.keys().map(|v| format!("/V{v}<</ca {0}/CA {0}>>", n(*v as f32 / 255.0))).collect();
        kids.push(file.add(&format!(
            "<</Type/Page/Parent {all} 0 R/MediaBox[0 0 {} {}]/Contents {content} 0 R/Resources<</Font<<{fonts}>>/XObject<<{pictures}>>/ExtGState<<{veils}>>>>>>",
            n(w), n(h)
        )));
    }
    file.finish_fonts();
    let list: Vec<String> = kids.iter().map(|k| format!("{k} 0 R")).collect();
    file.put(all, format!("<</Type/Pages/Count {}/Kids[{}]>>", kids.len(), list.join(" ")).into_bytes());
    file.put(catalog, format!("<</Type/Catalog/Pages {all} 0 R>>").into_bytes());
    let about = file.add(&format!("<</Title {}/Producer({})>>", words(title), crate::name::NAME));
    Ok(file.done(catalog, about))
}

/// A number as short as it can be.
fn n(v: f32) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}
/// Words outside of a page, in any language.
fn words(t: &str) -> String {
    t.encode_utf16().fold("<FEFF".to_string(), |s, u| format!("{s}{u:04X}")) + ">"
}
fn matrix(t: Transform) -> String {
    [t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(n).join(" ")
}

/// A font of ours: which letters were used, and what they stand for.
struct Letters {
    id: usize,
    data: Vec<u8>,
    used: BTreeMap<u32, String>,
}
#[derive(Default)]
struct File {
    objects: Vec<Vec<u8>>,
    fonts: Vec<Letters>,
}
impl File {
    fn keep(&mut self) -> usize {
        self.objects.push(vec![]);
        self.objects.len()
    }
    fn put(&mut self, id: usize, what: Vec<u8>) {
        self.objects[id - 1] = what;
    }
    fn add(&mut self, what: &str) -> usize {
        let id = self.keep();
        self.put(id, what.as_bytes().to_vec());
        id
    }
    fn stream(&mut self, about: &str, data: &[u8]) -> usize {
        self.packed(&format!("{about}/Filter/FlateDecode"), &miniz_oxide::deflate::compress_to_vec_zlib(data, 7))
    }
    fn packed(&mut self, about: &str, data: &[u8]) -> usize {
        let mut out = format!("<<{about}/Length {}>>stream\n", data.len()).into_bytes();
        out.extend(data);
        out.extend(b"\nendstream");
        let id = self.keep();
        self.put(id, out);
        id
    }
    /// The place of a font in the list, for one that can go into the file as it is.
    fn font(&mut self, data: &[u8]) -> Option<usize> {
        if let Some(k) = self.fonts.iter().position(|f| f.data == data) {
            return Some(k);
        }
        // Only our own: they are small, and may be given away.
        if !crate::draw::FONTS.iter().any(|f| f.1 == data) || table(data, b"glyf").is_none() {
            return None;
        }
        let id = self.keep();
        self.fonts.push(Letters { id, data: data.to_vec(), used: BTreeMap::new() });
        Some(self.fonts.len() - 1)
    }
    fn finish_fonts(&mut self) {
        for f in std::mem::take(&mut self.fonts) {
            let (per, name) = (per_em(&f.data), format!("WHITE{}+White", (b'A' + (f.id % 26) as u8) as char));
            let k = 1000.0 / per;
            let hhea = table(&f.data, b"hhea").unwrap_or_default();
            let (up, down) = (signed(hhea, 4) * k, signed(hhea, 6) * k);
            let body = self.stream(&format!("/Length1 {}", f.data.len()), &f.data);
            let about = self.add(&format!("<</Type/FontDescriptor/FontName/{name}/Flags 4/FontBBox[-200 {0} 1200 {1}]/ItalicAngle 0/Ascent {1}/Descent {0}/CapHeight {1}/StemV 80/FontFile2 {body} 0 R>>", n(down), n(up)));
            let wide: String = f.used.keys().map(|g| format!("{g}[{}]", n(advance(&f.data, *g) * k))).collect();
            let inner = self.add(&format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/{name}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/FontDescriptor {about} 0 R/CIDToGIDMap/Identity/W[{wide}]>>"));
            let mut map = "/CIDInit/ProcSet findresource begin 12 dict begin begincmap/CMapName/W def/CMapType 2 def 1 begincodespacerange<0000><FFFF>endcodespacerange\n".to_string();
            for part in f.used.iter().collect::<Vec<_>>().chunks(100) {
                let _ = write!(map, "{} beginbfchar\n", part.len());
                for (g, t) in part {
                    let _ = write!(map, "<{g:04X}><{}>\n", t.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>());
                }
                map.push_str("endbfchar\n");
            }
            map.push_str("endcmap end end");
            let map = self.stream("", map.as_bytes());
            self.put(f.id, format!("<</Type/Font/Subtype/Type0/BaseFont/{name}/Encoding/Identity-H/DescendantFonts[{inner} 0 R]/ToUnicode {map} 0 R>>").into_bytes());
        }
    }
    fn done(self, catalog: usize, about: usize) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut at = vec![];
        for (k, o) in self.objects.iter().enumerate() {
            at.push(out.len());
            out.extend(format!("{} 0 obj\n", k + 1).bytes());
            out.extend(o);
            out.extend(b"\nendobj\n");
        }
        let start = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes());
        at.iter().for_each(|p| out.extend(format!("{p:010} 00000 n \n").bytes()));
        out.extend(format!("trailer<</Size {}/Root {catalog} 0 R/Info {about} 0 R>>\nstartxref\n{start}\n%%EOF\n", at.len() + 1).bytes());
        out
    }
}

// What has to be known of a font

fn table<'a>(font: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let word = |at: usize| Some(u32::from_be_bytes(font.get(at..at + 4)?.try_into().ok()?) as usize);
    let count = u16::from_be_bytes(font.get(4..6)?.try_into().ok()?) as usize;
    let at = (0..count).map(|k| 12 + k * 16).find(|at| font.get(*at..at + 4) == Some(name))?;
    font.get(word(at + 8)?..word(at + 8)? + word(at + 12)?)
}
fn signed(t: &[u8], at: usize) -> f32 {
    t.get(at..at + 2).map_or(0.0, |b| i16::from_be_bytes([b[0], b[1]]) as f32)
}
fn unsigned(t: &[u8], at: usize) -> usize {
    t.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize)
}
fn per_em(font: &[u8]) -> f32 {
    unsigned(table(font, b"head").unwrap_or_default(), 18).max(1) as f32
}
fn advance(font: &[u8], letter: u32) -> f32 {
    let count = unsigned(table(font, b"hhea").unwrap_or_default(), 34).max(1);
    unsigned(table(font, b"hmtx").unwrap_or_default(), (letter as usize).min(count - 1) * 4) as f32
}

struct Page<'a> {
    file: &'a mut File,
    tree: &'a usvg::Tree,
    out: String,
    fonts: BTreeMap<usize, usize>,
    pictures: Vec<usize>,
    /// How much shows through, from 0 to 255.
    veils: BTreeMap<u8, ()>,
}
impl Page<'_> {
    fn group(&mut self, g: &Group, above: Transform, veil: f32) {
        // Shadows are soft, and paper has none.
        if !g.filters().is_empty() {
            return;
        }
        let (at, veil) = (above.pre_concat(g.transform()), veil * g.opacity().get());
        self.out.push_str("q\n");
        if let Some(Node::Path(p)) = g.clip_path().and_then(|c| c.root().children().first()) {
            self.shape(p.data(), at);
            self.out.push_str("W n\n");
        }
        for node in g.children() {
            match node {
                Node::Group(g) => self.group(g, at, veil),
                Node::Path(p) => self.path(p, at, veil),
                Node::Image(i) => self.image(i, at, veil),
                Node::Text(t) => {
                    if !self.text(t, at, veil) {
                        // Letters that are not ours, such as Chinese: they are drawn.
                        self.group(t.flattened(), at, veil);
                    }
                }
            }
        }
        self.out.push_str("Q\n");
    }

    fn shape(&mut self, p: &usvg::tiny_skia_path::Path, at: Transform) {
        let Some(p) = p.clone().transform(at) else { return };
        let mut last = usvg::tiny_skia_path::Point::zero();
        for s in p.segments() {
            let _ = match s {
                PathSegment::MoveTo(a) => write!(self.out, "{} {} m ", n(a.x), n(a.y)),
                PathSegment::LineTo(a) => write!(self.out, "{} {} l ", n(a.x), n(a.y)),
                PathSegment::QuadTo(c, a) => {
                    let near = |e: usvg::tiny_skia_path::Point| (e.x + (c.x - e.x) * 2.0 / 3.0, e.y + (c.y - e.y) * 2.0 / 3.0);
                    let (one, two) = (near(last), near(a));
                    write!(self.out, "{} {} {} {} {} {} c ", n(one.0), n(one.1), n(two.0), n(two.1), n(a.x), n(a.y))
                }
                PathSegment::CubicTo(b, c, a) => write!(self.out, "{} {} {} {} {} {} c ", n(b.x), n(b.y), n(c.x), n(c.y), n(a.x), n(a.y)),
                PathSegment::Close => write!(self.out, "h "),
            };
            if let PathSegment::MoveTo(a) | PathSegment::LineTo(a) | PathSegment::QuadTo(_, a) | PathSegment::CubicTo(_, _, a) = s {
                last = a;
            }
        }
    }
    fn ink(&mut self, paint: &usvg::Paint, line: bool) {
        let c = flat(paint).0;
        let _ = write!(self.out, "{} {} ", [c.red, c.green, c.blue].map(|v| n(v as f32 / 255.0)).join(" "), if line { "RG" } else { "rg" });
    }
    fn veil(&mut self, much: f32) {
        let v = (much * 255.0).round() as u8;
        self.veils.insert(v, ());
        let _ = write!(self.out, "/V{v} gs ");
    }
    fn path(&mut self, p: &usvg::Path, at: Transform, veil: f32) {
        if !p.is_visible() {
            return;
        }
        if let Some(f) = p.fill() {
            self.veil(veil * f.opacity().get() * flat(f.paint()).1);
            self.ink(f.paint(), false);
            self.shape(p.data(), at);
            self.out.push_str(if f.rule() == usvg::FillRule::EvenOdd { "f*\n" } else { "f\n" });
        }
        if let Some(s) = p.stroke() {
            let k = (at.sx * at.sy - at.kx * at.ky).abs().sqrt();
            self.veil(veil * s.opacity().get() * flat(s.paint()).1);
            self.ink(s.paint(), true);
            let dash: Vec<String> = s.dasharray().unwrap_or_default().iter().map(|d| n(d * k)).collect();
            let cap = match s.linecap() { usvg::LineCap::Butt => 0, usvg::LineCap::Round => 1, usvg::LineCap::Square => 2 };
            let join = match s.linejoin() { usvg::LineJoin::Round => 1, usvg::LineJoin::Bevel => 2, _ => 0 };
            let _ = write!(self.out, "{} w {cap} J {join} j [{}] {} d ", n(s.width().get() * k), dash.join(" "), n(s.dashoffset() * k));
            self.shape(p.data(), at);
            self.out.push_str("S\n");
        }
    }

    /// Words as words. `false`, and nothing written, when some of the letters are not from a font of ours.
    fn text(&mut self, t: &usvg::Text, at: Transform, veil: f32) -> bool {
        let mut fonts: HashMap<usvg::FontKey, usize> = HashMap::new();
        for g in t.layouted().iter().flat_map(|s| &s.positioned_glyphs) {
            if !fonts.contains_key(&g.font) {
                let Some(k) = self.tree.font(g.font).and_then(|f| self.file.font((*f.data).as_ref())) else { return false };
                fonts.insert(g.font, k);
            }
        }
        for s in t.layouted().iter().filter(|s| s.visible) {
            let Some(fill) = &s.fill else { continue };
            for line in [&s.underline, &s.overline].into_iter().flatten() {
                self.path(line, at, veil);
            }
            self.veil(veil * fill.opacity().get());
            self.ink(fill.paint(), false);
            self.out.push_str("BT ");
            // Letters that stand beside each other go together, with what is between them where that is not as usual.
            let mut open: Option<(usize, Transform, f32)> = None;
            for g in &s.positioned_glyphs {
                let k = fonts[&g.font];
                let font = &mut self.file.fonts[k];
                let (per, wide) = (per_em(&font.data), advance(&font.data, g.id.0));
                let place = at.pre_concat(g.outline_transform()).pre_concat(Transform::from_scale(per, per));
                font.used.entry(g.id.0).or_insert_with(|| g.text.clone());
                self.fonts.insert(k, font.id);
                let same = open.filter(|(f, m, _)| *f == k && [m.sx - place.sx, m.kx - place.kx, m.ky - place.ky, m.sy - place.sy, m.ty - place.ty].iter().all(|d| d.abs() < 0.01) && place.sx > 0.0);
                match same {
                    Some((_, m, end)) => {
                        let gap = (place.tx - end) / m.sx * 1000.0;
                        if gap.abs() > 0.5 {
                            let _ = write!(self.out, ">{}<", n(-gap));
                        }
                    }
                    None => {
                        if open.is_some() {
                            self.out.push_str(">] TJ ");
                        }
                        let _ = write!(self.out, "/F{k} 1 Tf {} Tm [<", matrix(place));
                    }
                }
                let _ = write!(self.out, "{:04X}", g.id.0);
                open = Some((k, place, place.tx + wide / per * place.sx));
            }
            self.out.push_str(if open.is_some() { ">] TJ ET\n" } else { "ET\n" });
            if let Some(line) = &s.line_through {
                self.path(line, at, veil);
            }
        }
        true
    }

    fn image(&mut self, i: &usvg::Image, at: Transform, veil: f32) {
        let size = i.size();
        let id = match i.kind() {
            ImageKind::JPEG(data) if jpeg(data).is_some() => {
                let (w, h, gray) = jpeg(data).unwrap();
                let color = if gray { "/DeviceGray" } else { "/DeviceRGB" };
                self.file.packed(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace{color}/BitsPerComponent 8/Filter/DCTDecode"), data)
            }
            kind => {
                let Some((w, h, rgb, clear)) = points(kind, size) else { return };
                let mask = clear.map(|a| self.file.stream(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceGray/BitsPerComponent 8"), &a));
                let mask = mask.map_or(String::new(), |m| format!("/SMask {m} 0 R"));
                self.file.stream(&format!("/Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8{mask}"), &rgb)
            }
        };
        self.out.push_str("q ");
        self.veil(veil);
        // A picture is one by one and stands on its feet.
        let place = at.pre_concat(Transform::from_row(size.width(), 0.0, 0.0, -size.height(), 0.0, size.height()));
        let _ = writeln!(self.out, "{} cm /P{} Do Q", matrix(place), self.pictures.len());
        self.pictures.push(id);
    }
}

/// How large a JPEG is, and whether it is only grey. `None` for the kinds a PDF would show wrongly.
fn jpeg(d: &[u8]) -> Option<(usize, usize, bool)> {
    let mut at = 2;
    loop {
        let (mark, long) = (*d.get(at + 1)?, unsigned(d, at + 2));
        if matches!(mark, 0xC0..=0xC2) {
            let parts = *d.get(at + 9)?;
            return (parts != 4).then_some((unsigned(d, at + 7), unsigned(d, at + 5), parts == 1));
        }
        at += 2 + long;
    }
}
/// Any other picture as plain points: the colours, and how much shows through if something does.
#[allow(clippy::type_complexity)]
fn points(kind: &ImageKind, size: usvg::Size) -> Option<(u32, u32, Vec<u8>, Option<Vec<u8>>)> {
    use base64::Engine;
    let own;
    let (tree, k) = match kind {
        // A drawing in the drawing: three times its size is sharp on paper.
        ImageKind::SVG(tree) => (tree, 3.0),
        ImageKind::PNG(d) | ImageKind::GIF(d) | ImageKind::WEBP(d) | ImageKind::JPEG(d) => {
            let kind = match kind { ImageKind::PNG(_) => "png", ImageKind::GIF(_) => "gif", ImageKind::WEBP(_) => "webp", _ => "jpeg" };
            let (w, h) = (size.width(), size.height());
            let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\"><image width=\"{w}\" height=\"{h}\" href=\"data:image/{kind};base64,{}\"/></svg>", base64::engine::general_purpose::STANDARD.encode(d.as_slice()));
            own = usvg::Tree::from_str(&svg, &Default::default(), &Default::default()).ok()?;
            (&own, 1.0f32)
        }
    };
    let k = k.min(4000.0 / tree.size().width().max(tree.size().height()));
    let side = |v: f32| ((v * k).round() as u32).max(1);
    let mut map = resvg::tiny_skia::Pixmap::new(side(tree.size().width()), side(tree.size().height()))?;
    resvg::render(tree, Transform::from_scale(k, k), &mut map.as_mut());
    let mut rgb = Vec::with_capacity(map.pixels().len() * 3);
    let clear: Vec<u8> = map.pixels().iter().map(|p| { let c = p.demultiply(); rgb.extend([c.red(), c.green(), c.blue()]); c.alpha() }).collect();
    Some((map.width(), map.height(), rgb, clear.iter().any(|a| *a < 255).then_some(clear)))
}
