//! Files that lie beside a board: kept once each, read for their pages and words, and opened with what this computer
//! has for them. `plan-3f2a9c11.pdf#3` in an item means the third page of that file.

use crate::home::true_name;
use crate::name::NAME;
use crate::store::short_hash;
use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask, interpret_page};
use hayro::hayro_syntax::{LoadPdfError, Pdf, page::Page};
use hayro::kurbo::{BezPath, Point, Rect};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The largest file that can be put beside a board.
pub const LARGEST: usize = 200 << 20;
/// From here on the person hears how much the files of a board weigh together.
pub const HEAVY: u64 = 200 << 20;
/// Longer ones are kept and shown, but their later pages are not read for words.
const READ: usize = 3000;

/// What the page needs to know to put it on the board.
pub struct Kept {
    pub src: String,
    /// picture, pdf, text or file
    pub kind: &'static str,
    /// How large each page is.
    pub pages: Vec<(f32, f32)>,
}

/// What it is: the bytes decide, not what somebody calls it.
fn what(bytes: &[u8], name: &str) -> (&'static str, String) {
    let end: String = name.rsplit_once('.').map_or("", |(_, e)| e).chars().filter(char::is_ascii_alphanumeric).take(8).collect::<String>().to_lowercase();
    let picture = |e: &str| ("picture", e.to_string());
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => picture("png"),
        [0xFF, 0xD8, 0xFF, ..] => picture("jpg"),
        [b'G', b'I', b'F', b'8', ..] => picture("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => picture("webp"),
        [_, _, _, _, b'f', b't', b'y', b'p', a, b, c, d, ..] if [b"heic", b"heix", b"mif1", b"hevc"].contains(&&[*a, *b, *c, *d]) => ("heic", "heic".into()),
        _ if bytes[..bytes.len().min(1024)].windows(5).any(|w| w == b"%PDF-") => ("pdf", "pdf".into()),
        _ if end == "svg" && bytes[..bytes.len().min(4096)].windows(4).any(|w| w == b"<svg") => picture("svg"),
        // A picture that is broken or of a kind nobody here can read stays a file.
        _ if ["png", "jpg", "jpeg", "gif", "webp", "pdf", "svg", "heic"].contains(&end.as_str()) => ("file", format!("{end}-")),
        _ if !bytes.is_empty() && bytes.len() < 2 << 20 && !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok() => ("text", if end.is_empty() { "txt".into() } else { end }),
        _ => ("file", if end.is_empty() { "bin".into() } else { end }),
    }
}

/// Keeps a file in the board's folder, once, whatever it is called. Pictures go by what is in them, everything else
/// keeps enough of its name to be found again in the folder.
pub fn keep(files: &Path, bytes: &[u8], name: &str) -> Result<Kept, String> {
    if bytes.is_empty() {
        return Err(format!("\"{name}\" is empty."));
    }
    let (mut kind, end) = what(bytes, name);
    let mut converted = None;
    if kind == "heic" {
        converted = heic(bytes);
        kind = if converted.is_some() { "picture" } else { "file" };
    }
    let (bytes, end) = converted.as_ref().map_or((bytes, end.trim_end_matches('-')), |b| (b.as_slice(), "jpg"));
    let hash = short_hash(bytes);
    let src = if kind == "picture" {
        format!("{hash}.{end}")
    } else {
        let tail = format!("-{}.{end}", &hash[..8]);
        let there = std::fs::read_dir(files).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).find(|n| n.ends_with(&tail));
        there.unwrap_or_else(|| format!("{}{tail}", slug(name)))
    };
    let mut pages = vec![];
    if kind == "pdf" {
        (pages, kind) = match careful(|| pages_of(bytes)) {
            Some(Ok(p)) if !p.is_empty() => (p, "pdf"),
            Some(Err(e)) => return Err(format!("\"{name}\" {e}")),
            _ => (vec![], "file"),
        };
    }
    let path = files.join(&src);
    // Here already, and wanted again just now: nobody may clean it up before it is on the board.
    let _ = std::fs::File::options().append(true).open(&path).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    if !path.exists() {
        std::fs::create_dir_all(files).and_then(|()| write(&path, bytes)).map_err(|e| format!("\"{name}\" could not be saved: {e}"))?;
    }
    let beside = files.join(format!("{src}.txt"));
    if kind == "pdf" && !beside.exists() {
        // For the search and for agents, a page after the other.
        let words = careful(|| words_of(bytes)).unwrap_or_default().join("\u{c}");
        let _ = write(&beside, words.as_bytes());
    }
    Ok(Kept { src, kind, pages })
}

/// What is known of a PDF that is here already.
pub fn again(files: &Path, src: &str) -> Option<Kept> {
    keep(files, &read(files, src)?, src).ok()
}

/// Never half a file under its name.
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let temp = path.with_file_name(format!(".{name}.tmp-{}", std::process::id()));
    std::fs::write(&temp, bytes).and_then(|()| crate::home::swap(&temp, path))
}

fn slug(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let words: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let words = words.split('-').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    let short: String = words.chars().take(60).collect();
    if short.is_empty() { "file".into() } else { short }
}

/// Macs can read these pictures, browsers mostly cannot.
fn heic(bytes: &[u8]) -> Option<Vec<u8>> {
    let dir = std::env::temp_dir().join(format!("{NAME}-{}-{}", std::process::id(), short_hash(bytes)));
    std::fs::create_dir_all(&dir).ok()?;
    let (from, to) = (dir.join("in.heic"), dir.join("out.jpg"));
    let made = std::fs::write(&from, bytes).ok().and_then(|()| {
        let run = Command::new("/usr/bin/sips").args(["-s", "format", "jpeg"]).arg(&from).arg("--out").arg(&to).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        run.ok().filter(|s| s.success()).and_then(|_| std::fs::read(&to).ok())
    });
    let _ = std::fs::remove_dir_all(&dir);
    made
}

/// Items that were copied on another board bring their files along.
pub fn bring(from: &Path, to: &Path, names: &[&str]) -> Result<(), String> {
    for name in names {
        let Some(bytes) = read(from, name) else { return Err("A file of these items is not there any more.".into()) };
        let name = at(name).0;
        for (name, bytes) in [(name.to_string(), Some(bytes)), (format!("{name}.txt"), read(from, &format!("{name}.txt")))] {
            if let Some(b) = bytes.filter(|_| !to.join(&name).exists()) {
                std::fs::create_dir_all(to).and_then(|()| write(&to.join(&name), &b)).map_err(|e| format!("\"{name}\" could not be saved: {e}"))?;
            }
        }
    }
    Ok(())
}

/// All files of a board together, in bytes.
pub fn weight(files: &Path) -> u64 {
    std::fs::read_dir(files).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()
}

/// The file an item means, and the page in it.
pub fn at(src: &str) -> (&str, usize) {
    match src.split_once('#') {
        Some((name, n)) => (name, n.parse().unwrap_or(1).max(1)),
        None => (src, 1),
    }
}
pub fn is_pdf(src: &str) -> bool {
    at(src).0.ends_with(".pdf")
}

/// Where a file of this board lies. `None` for a name that is no plain name, and for a link that leads out of the
/// folder: a board from somebody else could have one that points anywhere.
pub fn inside(files: &Path, src: &str) -> Option<PathBuf> {
    let name = at(src).0;
    let real = true_name(&files.join(name)).ok().filter(|_| crate::model::is_file_name(name))?;
    (real.is_file() && real.parent() == Some(true_name(files).ok()?.as_path())).then_some(real)
}
fn read(files: &Path, src: &str) -> Option<Vec<u8>> {
    std::fs::read(inside(files, src)?).ok()
}
/// A picture as it is, or one page of a PDF, so many points wide.
pub fn picture(files: &Path, src: &str, wide: f32) -> Option<Vec<u8>> {
    if is_pdf(src) { page(files, src, wide) } else { read(files, src) }
}

/// Files come from anywhere, and a reader that gives up on one must not take the board with it.
fn careful<T>(act: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(act)).ok()
}

fn open_pdf(bytes: &[u8]) -> Result<Pdf, String> {
    Pdf::new(bytes.to_vec()).map_err(|e| match e {
        LoadPdfError::Decryption(_) => "is locked with a password. Save it without one, then it can come in.".into(),
        _ => "is not a PDF that can be read.".to_string(),
    })
}
fn pages_of(bytes: &[u8]) -> Result<Vec<(f32, f32)>, String> {
    match open_pdf(bytes) {
        Ok(pdf) => Ok(pdf.pages().iter().map(|p| p.render_dimensions()).collect()),
        Err(e) if e.contains("password") => Err(e),
        // Kept as a file, which opens in whatever can read it.
        Err(_) => Ok(vec![]),
    }
}

/// A page as a PNG, so many points wide.
fn page(files: &Path, src: &str, wide: f32) -> Option<Vec<u8>> {
    let (bytes, n) = (read(files, src)?, at(src).1);
    careful(|| {
        let pdf = open_pdf(&bytes).ok()?;
        let page = pdf.pages().get(n - 1)?;
        let (w, h) = page.render_dimensions();
        let k = (wide / w).min(8000.0 / w.max(h)).max(0.01);
        let how = PixmapSettings { x_scale: k, y_scale: k, bg_color: WHITE };
        let map = render(page, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &how);
        quick_png(map.width() as u32, map.height() as u32, map.data_as_u8_slice())
    })?
}
/// The way to the page on the same computer is short, so packing it well would only cost time. White lies under all of
/// it, so nothing shows through.
fn quick_png(w: u32, h: u32, points: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    let mut head = png::Encoder::new(&mut out, w, h);
    head.set_color(png::ColorType::Rgb);
    head.set_depth(png::BitDepth::Eight);
    head.set_compression(png::Compression::Fastest);
    let plain: Vec<u8> = points.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    head.write_header().ok()?.write_image_data(&plain).ok()?;
    Some(out)
}

/// What is written in a file, or on one page of it. `None` when it has no words that can be read here.
pub fn words(files: &Path, src: &str) -> Option<String> {
    let (name, n) = at(src);
    if is_pdf(src) {
        let all = String::from_utf8(read(files, &format!("{name}.txt"))?).ok()?;
        return all.split('\u{c}').nth(n - 1).map(|w| w.trim().to_string()).filter(|w| !w.is_empty());
    }
    let bytes = read(files, name)?;
    (what(&bytes, name).0 == "text").then(|| String::from_utf8(bytes).ok()).flatten()
}

fn words_of(bytes: &[u8]) -> Vec<String> {
    let Ok(pdf) = open_pdf(bytes) else { return vec![] };
    let (cache, how) = (InterpreterCache::new(), InterpreterSettings::default());
    pdf.pages().iter().take(READ).map(|p| careful(|| page_words(p, &cache, &how)).unwrap_or_default()).collect()
}
fn page_words<'a>(page: &'a Page<'a>, cache: &InterpreterCache<'a>, how: &InterpreterSettings) -> String {
    let (w, h) = page.render_dimensions();
    let mut ctx = Context::new(page.initial_transform(true).to_kurbo(), Rect::new(0.0, 0.0, w as f64, h as f64), cache, page.xref(), how.clone());
    let mut found = Letters::default();
    interpret_page(page, &mut ctx, &mut found);
    found.lines().join("\n")
}

struct Letter {
    x: f64,
    y: f64,
    end: f64,
    high: f64,
    text: String,
}
/// Listens to a page being drawn and only takes note of the letters.
#[derive(Default)]
struct Letters(Vec<Letter>);
impl<'a> Device<'a> for Letters {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for g in run.glyphs() {
            let text = match g.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(s)) => s,
                None => continue,
            };
            let place = props.transform * g.transform();
            let wide = if let Glyph::Outline(o) = &**g { o.advance_width().unwrap_or(500.0) as f64 } else { 500.0 };
            let (from, up, to) = (place * Point::ZERO, place * Point::new(0.0, 1000.0), place * Point::new(wide, 0.0));
            self.0.push(Letter { x: from.x, y: from.y, end: to.x, high: (up - from).hypot(), text });
        }
    }
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
impl Letters {
    /// The letters come in the order in which they are drawn. A new height is a new line, a gap is a space.
    fn lines(self) -> Vec<String> {
        let mut lines: Vec<Vec<Letter>> = vec![];
        for l in self.0 {
            match lines.last_mut() {
                Some(line) if (line.last().unwrap().y - l.y).abs() <= l.high.max(line.last().unwrap().high) * 0.5 => line.push(l),
                _ => lines.push(vec![l]),
            }
        }
        let read = |mut line: Vec<Letter>| {
            let from_right = line.iter().any(|l| l.text.chars().any(is_from_right));
            if from_right {
                line.sort_by(|a, b| a.x.total_cmp(&b.x));
            }
            let mut out = String::new();
            let mut last: Option<(f64, f64)> = None;
            for l in line {
                if last.is_some_and(|(end, high)| l.x - end > high.max(l.high) * 0.12) && !out.ends_with(' ') && !l.text.starts_with(' ') {
                    out.push(' ');
                }
                last = Some((l.end, l.high));
                out.push_str(&l.text);
            }
            let out = out.replace('\0', "");
            if from_right { turned(&out) } else { out }.trim().to_string()
        };
        lines.into_iter().map(read).filter(|l| !l.is_empty()).collect()
    }
}
pub fn is_from_right(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
}
/// A line of Hebrew or Arabic as it stands on the paper, in the order in which one reads it. Names and numbers in
/// other letters keep their direction.
fn turned(line: &str) -> String {
    let mut out: Vec<char> = line.chars().rev().collect();
    let mut k = 0;
    while k < out.len() {
        let end = out[k..].iter().position(|c| is_from_right(*c)).map_or(out.len(), |n| k + n);
        let run = |c: &char| c.is_alphanumeric();
        if let (Some(a), Some(b)) = (out[k..end].iter().position(run), out[k..end].iter().rposition(run)) {
            out[k + a..=k + b].reverse();
        }
        k = end + 1;
    }
    out.into_iter().collect()
}

/// Documents that open in a program of their own. Everything else could do something by being opened, so it is only
/// shown in its folder.
const OPENS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "pages", "numbers", "key", "odt", "ods", "odp", "rtf", "txt", "md", "csv", "tsv", "json", "png",
    "jpg", "jpeg", "gif", "webp", "heic", "tif", "tiff", "mp3", "m4a", "wav", "mp4", "mov", "epub",
];
/// Opens the file with what this computer has for it. `false` when it was only shown in its folder.
pub fn open(files: &Path, src: &str) -> Result<bool, String> {
    let path = &inside(files, src).ok_or("This file is not beside the board any more.")?;
    let opens = path.extension().and_then(|e| e.to_str()).is_some_and(|e| OPENS.contains(&e));
    let folder = path.parent().unwrap_or(path).to_path_buf();
    // For tests, which must not open anything.
    let other = std::env::var_os(format!("{}_OPENER", NAME.to_uppercase()));
    let (program, words): (std::ffi::OsString, Vec<PathBuf>) = match (other, std::env::consts::OS, opens) {
        (Some(p), ..) => (p, vec![path.into()]),
        (_, "macos", true) => ("open".into(), vec![path.into()]),
        (_, "macos", false) => ("open".into(), vec!["-R".into(), path.into()]),
        (_, "windows", true) => ("explorer".into(), vec![path.into()]),
        (_, "windows", false) => ("explorer".into(), vec![folder]),
        (_, _, true) => ("xdg-open".into(), vec![path.into()]),
        (_, _, false) => ("xdg-open".into(), vec![folder]),
    };
    let mut child = Command::new(program).args(words).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("It could not be opened: {e}"))?;
    std::thread::spawn(move || child.wait());
    Ok(opens)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A small PDF with a line of words on each page.
    pub fn pdf(pages: &[&str]) -> Vec<u8> {
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut places = vec![];
        let kids: Vec<String> = (0..pages.len()).map(|k| format!("{} 0 R", 4 + k * 2)).collect();
        let mut all = vec![
            "<</Type/Catalog/Pages 2 0 R>>".to_string(),
            format!("<</Type/Pages/Kids[{}]/Count {}>>", kids.join(" "), pages.len()),
            "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".into(),
        ];
        for (k, words) in pages.iter().enumerate() {
            let draw = format!("BT /F1 24 Tf 40 700 Td ({words}) Tj ET");
            all.push(format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Resources<</Font<</F1 3 0 R>>>>/Contents {} 0 R>>", 5 + k * 2));
            all.push(format!("<</Length {}>>stream\n{draw}\nendstream", draw.len()));
        }
        for (k, o) in all.iter().enumerate() {
            places.push(out.len());
            out.extend(format!("{} 0 obj{o}endobj\n", k + 1).bytes());
        }
        let start = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", all.len() + 1).bytes());
        places.iter().for_each(|p| out.extend(format!("{p:010} 00000 n \n").bytes()));
        out.extend(format!("trailer<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF", all.len() + 1).bytes());
        out
    }
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("white-files-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_pdf_is_kept_once_with_its_pages_and_its_words() {
        let d = folder("pdf");
        let bytes = pdf(&["Rent goes up in May", "Second page"]);
        let k = keep(&d, &bytes, "Lease, new (2).pdf").unwrap();
        assert_eq!((k.kind, k.pages.as_slice()), ("pdf", [(600.0, 800.0); 2].as_slice()));
        assert!(k.src.starts_with("Lease-new-2-") && crate::model::is_file_name(&k.src), "{}", k.src);
        assert_eq!(words(&d, &k.src).as_deref(), Some("Rent goes up in May"));
        assert_eq!(words(&d, &format!("{}#2", k.src)).as_deref(), Some("Second page"));
        // The same file under another name is the same file.
        assert_eq!(keep(&d, &bytes, "copy.pdf").unwrap().src, k.src);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        // A page is as sharp as somebody asks for, and one that is not there is not made up.
        let png = picture(&d, &format!("{}#2", k.src), 900.0).unwrap();
        assert_eq!((&png[..4], u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap())), (&[0x89, b'P', b'N', b'G'][..], 900, 1200));
        assert!(picture(&d, &format!("{}#3", k.src), 900.0).is_none());
        assert_eq!(weight(&d), std::fs::metadata(d.join(&k.src)).unwrap().len() + std::fs::metadata(d.join(format!("{}.txt", k.src))).unwrap().len());
    }

    #[test]
    fn whatever_it_is_it_comes_in_as_something() {
        let d = folder("any");
        let kept = |bytes: &[u8], name: &str| keep(&d, bytes, name).map(|k| (k.kind, k.src.rsplit_once('.').unwrap().1.to_string()));
        assert_eq!(kept(&[0x89, b'P', b'N', b'G', 1], "x.txt"), Ok(("picture", "png".into())));
        assert_eq!(kept(b"<svg xmlns='http://www.w3.org/2000/svg'/>", "logo.svg"), Ok(("picture", "svg".into())));
        assert_eq!(kept(b"a,b\n1,2", "Prices.CSV"), Ok(("text", "csv".into())));
        assert_eq!(kept(b"PK\x03\x04\0", "Budget 2027.xlsx"), Ok(("file", "xlsx".into())));
        assert_eq!(kept(b"no picture", "fake.png"), Ok(("file", "png".into())));
        assert_eq!(kept(b"%PDF-1.4 and then nothing", "broken.pdf"), Ok(("file", "pdf".into())));
        assert_eq!(kept(&[0, 1, 2], "\u{65e5}\u{672c}"), Ok(("file", "bin".into())));
        assert!(kept(b"", "nothing.txt").is_err());
        assert!(d.read_dir().unwrap().flatten().any(|f| f.file_name().to_string_lossy().starts_with("Budget-2027-")));
    }

    /// Not on Windows: making a link needs special rights there.
    #[cfg(unix)]
    #[test]
    fn nothing_outside_the_folder_is_read_copied_or_opened() {
        let (d, other) = (folder("walls"), folder("walls-other"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.with_extension("secret.txt"), "secret").unwrap();
        std::os::unix::fs::symlink(d.with_extension("secret.txt"), d.join("notes-12345678.txt")).unwrap();
        for bad in ["notes-12345678.txt", "../x.txt", "..", ".", "", "a/b.txt", "/etc/hosts", ".hidden", "gone.txt"] {
            assert!(words(&d, bad).is_none() && picture(&d, bad, 100.0).is_none() && open(&d, bad).is_err() && bring(&d, &other, &[bad]).is_err(), "{bad}");
        }
        assert!(!other.exists());
        let k = keep(&d, &pdf(&["Hello"]), "a.pdf").unwrap().src;
        bring(&d, &other, &[&format!("{k}#1")]).unwrap();
        assert_eq!(words(&other, &k).as_deref(), Some("Hello"));
    }

    #[test]
    fn lines_from_the_right_read_in_their_own_order() {
        // As they stand on the paper, from left to right.
        assert_eq!(turned("iPhone 15 \u{5dd}\u{5d5}\u{5dc}\u{5e9}"), "\u{5e9}\u{5dc}\u{5d5}\u{5dd} iPhone 15");
        assert_eq!(turned("\u{5d1}\u{5d0}"), "\u{5d0}\u{5d1}");
    }
}
