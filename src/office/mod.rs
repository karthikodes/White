//! A board as a real document: Word, Excel, PowerPoint, Markdown. A document is no photo of the board. One outline says what
//! is on it in the order one reads it, and each format makes what it is good at out of that. Written by hand: an Office file
//! is a zip with a few XML files in it.

mod chart;
mod excel;
mod markdown;
mod outline;
mod slides;
mod snug;
#[cfg(test)]
mod tests;
mod word;

use crate::model::Board;
use std::path::PathBuf;

/// One page of a project, or one box of it with everything inside.
pub struct Page {
    pub title: String,
    pub board: Board,
    /// The box to begin in. `None`: the page.
    pub from: Option<String>,
    pub files: PathBuf,
}

pub use outline::{called, name_of};
/// Words without the signs that make them bold or a link.
pub fn words(text: &str) -> String {
    outline::plain(&outline::line(text))
}

/// Boxes in boxes are read one within the other, and somewhere that has to end. No document has so many levels.
const DEEP: usize = 64;

/// The ending of a file, and what kind of file that is.
pub const KINDS: [(&str, &str); 5] = [
    ("docx", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
    ("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
    ("pptx", "application/vnd.openxmlformats-officedocument.presentationml.presentation"),
    ("md", "text/markdown; charset=utf-8"),
    ("mmd", "text/plain; charset=utf-8"),
];

pub fn make(kind: &str, pages: &[Page], title: &str) -> Result<Vec<u8>, String> {
    match kind {
        "docx" => word::write(pages, title),
        "xlsx" => excel::write(pages, title),
        "pptx" => slides::write(pages, title),
        "md" => Ok(markdown::write(pages, title).into_bytes()),
        "mmd" => Ok(pages.iter().map(|p| markdown::mermaid(&p.board, p.from.as_deref())).collect::<Vec<_>>().join("\n").into_bytes()),
        _ => Err(format!("There is no export to \"{kind}\". There are docx, xlsx, pptx, md and mmd, besides png, pdf and svg.")),
    }
}

/// What one will find in it, for a look before saving: headings of a document, sheets, or slides, with how deep they lie.
pub fn contents(kind: &str, pages: &[Page], title: &str) -> Vec<(usize, String)> {
    match kind {
        "xlsx" => excel::names(pages).into_iter().map(|n| (0, n)).collect(),
        "pptx" => slides::plan(pages, title).into_iter().map(|s| (s.depth, s.title)).collect(),
        _ => {
            let mut out = vec![(0, title.to_string())];
            for d in outline::read(pages, title) {
                d.headings(1, &mut out);
            }
            out
        }
    }
}

// XML

/// Words between tags. Letters that XML does not know are left out.
fn esc(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    for c in words.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' => out.push(c),
            c if c < ' ' || matches!(c, '\u{FFFE}' | '\u{FFFF}') => {}
            // Our own icons between words. No other program has them.
            c if crate::rich::is_icon(c) => {}
            c => out.push(c),
        }
    }
    out
}
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// What one part of an Office file points to: other parts, and addresses.
#[derive(Default)]
struct Links(Vec<(String, String, bool)>);
impl Links {
    /// Returns its name in the part, such as `rId3`. The same target twice is one link.
    fn to(&mut self, kind: &str, target: &str, outside: bool) -> String {
        let at = self.0.iter().position(|l| l.0 == kind && l.1 == target).unwrap_or_else(|| {
            self.0.push((kind.into(), target.into(), outside));
            self.0.len() - 1
        });
        format!("rId{}", at + 1)
    }
    fn xml(&self) -> String {
        let all: String = self.0.iter().enumerate().map(|(k, (kind, target, outside))| format!("<Relationship Id=\"rId{}\" Type=\"{REL}/{kind}\" Target=\"{}\"{}/>", k + 1, esc(target), if *outside { " TargetMode=\"External\"" } else { "" })).collect();
        format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{all}</Relationships>")
    }
}
fn about(title: &str) -> String {
    let at = crate::store::now().0 as i64;
    let (y, m, d) = date(at.div_euclid(86_400));
    let s = at.rem_euclid(86_400);
    let time = format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60);
    format!("{XML}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dcterms:created xsi:type=\"dcterms:W3CDTF\">{time}</dcterms:created><dcterms:modified xsi:type=\"dcterms:W3CDTF\">{time}</dcterms:modified></cp:coreProperties>", esc(title))
}
/// Year, month and day of a day counted from 1970.
fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

// The zip

/// Collects the parts of an Office file.
#[derive(Default)]
struct Zip {
    out: Vec<u8>,
    list: Vec<u8>,
    count: u16,
}
impl Zip {
    fn add(&mut self, name: &str, data: &[u8]) {
        // What is packed already only gets larger.
        let packed = (!name.ends_with(".png") && !name.ends_with(".jpg") && !name.ends_with(".xlsx")).then(|| miniz_oxide::deflate::compress_to_vec(data, 6));
        let (how, body) = packed.as_deref().map_or((0u16, data), |p| (8, p));
        let at = self.out.len() as u32;
        let mut head = vec![];
        // The names are in UTF-8, and every file is from the first of January 1980, so the same board gives the same file.
        for v in [20u16, 0x0800, how, 0, 0x21] {
            head.extend(v.to_le_bytes());
        }
        for v in [crc(data), body.len() as u32, data.len() as u32] {
            head.extend(v.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        self.out.extend(b"PK\x03\x04");
        self.out.extend(&head);
        self.out.extend(name.as_bytes());
        self.out.extend(body);
        self.list.extend(b"PK\x01\x02\x14\0");
        self.list.extend(&head);
        self.list.extend([0; 10]);
        self.list.extend(at.to_le_bytes());
        self.list.extend(name.as_bytes());
        self.count += 1;
    }
    fn text(&mut self, name: &str, data: &str) {
        self.add(name, data.as_bytes());
    }
    fn done(mut self) -> Vec<u8> {
        let at = self.out.len() as u32;
        self.out.extend(&self.list);
        self.out.extend(b"PK\x05\x06\0\0\0\0");
        self.out.extend(self.count.to_le_bytes());
        self.out.extend(self.count.to_le_bytes());
        self.out.extend((self.list.len() as u32).to_le_bytes());
        self.out.extend(at.to_le_bytes());
        self.out.extend([0, 0]);
        self.out
    }
}
fn crc(data: &[u8]) -> u32 {
    static TABLE: std::sync::LazyLock<[u32; 256]> = std::sync::LazyLock::new(|| std::array::from_fn(|n| (0..8).fold(n as u32, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })));
    !data.iter().fold(!0, |c, b| TABLE[((c ^ u32::from(*b)) & 255) as usize] ^ (c >> 8))
}

/// The parts every Office file has. `main` is where one begins, `types` what each part is.
fn frame(zip: &mut Zip, title: &str, main: &str, types: &[(String, &str)]) {
    let types: String = types.iter().map(|(part, kind)| format!("<Override PartName=\"/{part}\" ContentType=\"application/vnd.openxmlformats-officedocument.{kind}+xml\"/>")).collect();
    zip.text("[Content_Types].xml", &format!("{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpg\" ContentType=\"image/jpeg\"/><Default Extension=\"xlsx\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet\"/>{types}<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>"));
    zip.text("_rels/.rels", &format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"{main}\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>"));
    zip.text("docProps/core.xml", &about(title));
}

/// A chart as a part of a document, and the workbook its numbers are in.
fn charts(zip: &mut Zip, folder: &str, k: usize, item: &crate::model::Item, letters: i64, title: bool) {
    let (Some(xml), Some(data)) = (chart::xml(item, &chart::Dress { sheet: "Sheet1", letters, title, book: Some("rId1") }), chart::data(item)) else { return };
    let mut links = Links::default();
    links.to("package", &format!("../embeddings/numbers{k}.xlsx"), false);
    zip.text(&format!("{folder}/charts/chart{k}.xml"), &xml);
    zip.text(&format!("{folder}/charts/_rels/chart{k}.xml.rels"), &links.xml());
    zip.add(&format!("{folder}/embeddings/numbers{k}.xlsx"), &excel::book(data.rows));
}

/// `#RRGGBB` and whatever follows it, as Office wants it.
fn hex(color: &str) -> &str {
    color.get(1..7).unwrap_or("000000")
}

/// Pictures that Office can show. Anything else is drawn by us first.
fn picture(files: &std::path::Path, item: &crate::model::Item) -> Option<(Vec<u8>, &'static str)> {
    let kind = |b: &[u8]| if b.starts_with(b"\x89PNG") { Some("png") } else if b.starts_with(b"\xFF\xD8") { Some("jpg") } else { None };
    if let Some(bytes) = crate::files::picture(files, &item.src, (item.w * 3.0) as f32) {
        if let Some(k) = kind(&bytes) {
            return Some((bytes, k));
        }
    }
    let mut alone = Board::default();
    alone.items.insert(item.id.clone(), crate::model::Item { inside: None, ..item.clone() });
    let made = crate::draw::svg_on(&alone, Some(item.rect()), if item.snug { crate::palette::paint("day") } else { crate::paint::paper() }, false, files, crate::draw::Ground::Nothing);
    Some((crate::draw::png(&made, 3.0, 4000.0).ok()?, "png"))
}
