//! A board as a workbook: one sheet with everything on it, one with the arrows, and each table as a sheet of its own, where
//! numbers are numbers.

use super::outline::{self, line, plain};
use super::chart::CHART;
use super::{Links, Page, REL, XML, Zip, esc, frame};
use crate::model::{Item, Kind, Meaning};
use crate::rich::Lead;
use std::fmt::Write;

#[derive(Clone)]
pub enum Cell {
    Words(String),
    /// A number, and how it is shown.
    Number(f64, String),
    /// One that Excel works out, what it comes to now, and how it is shown.
    Sum(String, f64, String),
    None,
}
struct Sheet {
    name: String,
    rows: Vec<Vec<Cell>>,
    /// The chart that is drawn beside the rows.
    chart: Option<Item>,
}
/// A cell that is a number and nothing else, and how Excel has to show it so that it looks as it was written. What only looks
/// like a number, as a phone number or `007`, stays as it is.
fn number(words: &str) -> Option<(f64, String)> {
    let t = words.trim();
    let (minus, t) = t.strip_prefix(['-', '\u{2212}']).map_or((false, t), |t| (true, t));
    let money = ['$', '\u{20AC}', '\u{A3}'].into_iter().find(|c| t.starts_with(*c));
    let t = money.map_or(t, |c| t[c.len_utf8()..].trim_start());
    let (percent, t) = t.strip_suffix('%').map_or((false, t), |t| (true, t.trim_end()));
    let (whole, cents) = t.split_once('.').map_or((t, None), |(a, b)| (a, Some(b)));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let groups: Vec<&str> = whole.split(',').collect();
    let grouped = groups.len() > 1;
    let right = digits(groups[0]) && if grouped { groups[0].len() <= 3 && groups[1..].iter().all(|g| g.len() == 3 && digits(g)) } else { true };
    let plain = whole.replace(',', "");
    if !right || cents.is_some_and(|c| !digits(c)) || plain.len() > 1 && plain.starts_with('0') || plain.len() + cents.map_or(0, str::len) > 15 || money.is_some() && percent {
        return None;
    }
    let v: f64 = format!("{plain}.{}", cents.unwrap_or("0")).parse().ok()?;
    let v = if minus { -v } else { v };
    if money.is_none() && !percent && !grouped && cents.is_none() {
        return Some((v, "General".into()));
    }
    // As many places behind the point as were written: 7.00 is not 7.
    let format = format!("{}{}{}{}", money.map_or(String::new(), |c| format!("\"{c}\"")), if grouped { "#,##0" } else { "0" }, cents.map_or(String::new(), |c| format!(".{}", "0".repeat(c.len()))), if percent { "%" } else { "" });
    Some((if percent { v / 100.0 } else { v }, format))
}

fn sheets(pages: &[Page]) -> Vec<Sheet> {
    let (mut things, mut arrows, mut tables) = (vec![], vec![], vec![]);
    let many = pages.len() > 1;
    let w = |s: &str| if s.is_empty() { Cell::None } else { Cell::Words(s.into()) };
    for p in pages {
        let tree = p.board.tree();
        let homes = outline::homes(&p.board);
        let place = |i: &Item| -> (String, String) {
            let section = homes.get(i.id.as_str()).map_or(String::new(), |h| outline::called(h));
            // The nearest ones say where it is.
            let mut around: Vec<String> = tree.around(&i.id).take(8).filter_map(|b| p.board.get(b)).map(outline::called).collect();
            if tree.around(&i.id).nth(8).is_some() {
                around.push("...".into());
            }
            around.reverse();
            (section, around.join(" / "))
        };
        let all = outline::order(&p.board, p.from.as_deref());
        let place_of: std::collections::HashMap<&str, usize> = all.iter().enumerate().map(|(k, i)| (i.id.as_str(), k)).collect();
        for i in all.iter().copied().filter(|i| !matches!(i.kind, Kind::Pen | Kind::Legend)) {
            let (section, around) = place(i);
            if let Some(data) = super::chart::data(i) {
                let name = crate::chart::read(i).name;
                tables.push(Sheet { name: if !name.is_empty() { name } else if !section.is_empty() { section } else { "Chart".into() }, rows: data.rows, chart: Some(i.clone()) });
                continue;
            }
            if i.kind == Kind::Table {
                let (name, rows) = crate::table::read(&i.text);
                let name = plain(&line(&name));
                let rows = rows.iter().enumerate().map(|(n, r)| r.iter().map(|c| {
                    let words = plain(&line(crate::table::tint(c).0));
                    if n > 0 { number(&words).map_or_else(|| w(&words), |(v, f)| Cell::Number(v, f)) } else { w(&words) }
                }).collect()).collect();
                tables.push(Sheet { name: if !name.is_empty() { name } else if !section.is_empty() { section } else { "Table".into() }, rows, chart: None });
                continue;
            }
            if i.kind == Kind::Section || i.text.trim().is_empty() && i.src.is_empty() {
                continue;
            }
            let pt = outline::point(i);
            let led = |l: &outline::Line| {
                let sign = match &l.lead {
                    None => String::new(),
                    Some(Lead::Dot) => "\u{2022} ".into(),
                    Some(Lead::Check(d)) => (if *d { "\u{2612} " } else { "\u{2610} " }).into(),
                    Some(Lead::Number(n)) => format!("{} ", n.trim()),
                };
                format!("{}{sign}{}", "   ".repeat(l.level), plain(l))
            };
            let mut words: Vec<String> = pt.name.iter().chain(&pt.lines).map(led).collect();
            let first = if words.is_empty() { outline::called(i) } else { words.remove(0) };
            let open = match (i.done, i.is_open()) {
                (Some(true), _) => "done",
                (_, true) => "open",
                _ => "",
            };
            let kind = match i.kind { Kind::Box => "Box", Kind::Note => "Note", Kind::Image => "Picture", _ => "Text" };
            let meaning = match i.meaning { Some(Meaning::Task) => "Task", m if outline::sign(m).is_empty() => m.map_or("", |m| m.word()), m => outline::sign(m) };
            let mut row = vec![w(&first), w(&words.join("\n")), w(meaning), w(open), w(&outline::far(i.state)), w(&section), w(&around), w(kind)];
            if many {
                row.insert(0, w(&p.title));
            }
            things.push(row);
        }
        let name = |id: &Option<String>| id.as_deref().and_then(|i| p.board.get(i)).map(outline::called);
        // In the order of the things they come from.
        let at = |e: &Option<String>| e.as_deref().and_then(|e| place_of.get(e)).copied();
        let mut joins: Vec<(usize, usize, &Item)> = p.board.arrows().filter_map(|a| Some((at(&a.from)?, at(&a.to)?, a))).collect();
        joins.sort_by_key(|j| (j.0, j.1, j.2.z));
        for (_, _, a) in joins {
            if let (Some(f), Some(t)) = (name(&a.from), name(&a.to)) {
                let with = |n: String, row: &str| if row.is_empty() { n } else { format!("{n}, {row}") };
                let mut row = vec![w(&with(f, &a.from_row)), w(&with(t, &a.to_row)), w(&plain(&line(&a.text)))];
                if many {
                    row.insert(0, w(&p.title));
                }
                arrows.push(row);
            }
        }
    }
    let mut out = vec![];
    let mut put = |name: &str, heads: &[&str], rows: Vec<Vec<Cell>>| {
        if !rows.is_empty() {
            let heads = heads.iter().skip(usize::from(!many)).map(|h| w(h)).collect();
            out.push(Sheet { name: name.into(), rows: std::iter::once(heads).chain(rows).collect(), chart: None });
        }
    };
    put("Board", &["Page", "Name", "More", "Meaning", "Open or done", "State", "Section", "Inside", "Kind"], things);
    put("Arrows", &["Page", "From", "To", "Words"], arrows);
    out.extend(tables);
    // No two sheets with one name, and only names that Excel takes.
    let mut taken: Vec<String> = vec![];
    for s in &mut out {
        let clean: String = s.name.chars().map(|c| if matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') || c < ' ' { ' ' } else { c }).collect();
        let clean = clean.trim().trim_matches('\'').trim();
        let clean = if clean.is_empty() || clean.eq_ignore_ascii_case("history") { "Table" } else { clean };
        s.name = (1..).map(|k| if k == 1 { clean.chars().take(31).collect::<String>().trim().to_string() } else { format!("{} {k}", clean.chars().take(27).collect::<String>().trim()) }).find(|n| !taken.contains(&n.to_lowercase())).unwrap();
        taken.push(s.name.to_lowercase());
    }
    out
}
pub fn names(pages: &[Page]) -> Vec<String> {
    sheets(pages).into_iter().map(|s| format!("{} ({} {})", s.name, s.rows.len() - 1, if s.rows.len() == 2 { "row" } else { "rows" })).collect()
}

pub fn write(pages: &[Page], title: &str) -> Result<Vec<u8>, String> {
    let all = sheets(pages);
    if all.is_empty() {
        return Err("There is nothing on it yet.".into());
    }
    Ok(packed(&all, title))
}
/// A workbook with one sheet, which a chart in another document has its numbers from.
pub fn book(rows: Vec<Vec<Cell>>) -> Vec<u8> {
    packed(&[Sheet { name: "Sheet1".into(), rows, chart: None }], "Numbers")
}
fn packed(all: &[Sheet], title: &str) -> Vec<u8> {
    let mut zip = Zip::default();
    let mut types = vec![("xl/workbook.xml".to_string(), "spreadsheetml.sheet.main"), ("xl/styles.xml".to_string(), "spreadsheetml.styles")];
    types.extend((1..=all.len()).map(|k| (format!("xl/worksheets/sheet{k}.xml"), "spreadsheetml.worksheet")));
    let real: Vec<(usize, &Item, String)> = all.iter().enumerate().filter_map(|(k, s)| {
        let i = s.chart.as_ref()?;
        Some((k + 1, i, super::chart::xml(i, &super::chart::Dress { sheet: &s.name, letters: 1000, title: true, book: None })?))
    }).collect();
    types.extend(real.iter().flat_map(|(k, ..)| [(format!("xl/drawings/drawing{k}.xml"), "drawing"), (format!("xl/charts/chart{k}.xml"), "drawingml.chart")]));
    frame(&mut zip, title, "xl/workbook.xml", &types);
    let mut links = Links::default();
    let names: String = all.iter().enumerate().map(|(k, s)| format!("<sheet name=\"{}\" sheetId=\"{}\" r:id=\"{}\"/>", esc(&s.name), k + 1, links.to("worksheet", &format!("worksheets/sheet{}.xml", k + 1), false))).collect();
    links.to("styles", "styles.xml", false);
    // The heads of a sheet are found again by the filter through this name.
    let filters: String = all.iter().enumerate().map(|(k, s)| format!("<definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"{k}\" hidden=\"1\">'{}'!$A$1:${}${}</definedName>", esc(&s.name.replace('\'', "''")), column(s.rows[0].len() - 1), s.rows.len())).collect();
    zip.text("xl/workbook.xml", &format!("{XML}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{REL}\"><sheets>{names}</sheets><definedNames>{filters}</definedNames></workbook>"));
    zip.text("xl/_rels/workbook.xml.rels", &links.xml());
    let mut formats: Vec<&str> = all.iter().flat_map(|s| s.rows.iter().flatten()).filter_map(|c| if let Cell::Number(_, f) | Cell::Sum(_, _, f) = c { Some(f.as_str()) } else { None }).filter(|f| *f != "General").collect();
    formats.sort();
    formats.dedup();
    zip.text("xl/styles.xml", &styles(&formats));
    for (k, s) in all.iter().enumerate() {
        zip.text(&format!("xl/worksheets/sheet{}.xml", k + 1), &sheet(s, k == 0, &formats, real.iter().any(|r| r.0 == k + 1)));
    }
    for (k, i, xml) in &real {
        // Beside the rows, as large as on the board.
        let (wide, size) = (all[k - 1].rows[0].len() + 1, |v: f64| (v * 9525.0) as i64);
        let one = |kind: &str, target: String| { let mut l = Links::default(); l.to(kind, &target, false); l.xml() };
        zip.text(&format!("xl/worksheets/_rels/sheet{k}.xml.rels"), &one("drawing", format!("../drawings/drawing{k}.xml")));
        zip.text(&format!("xl/drawings/_rels/drawing{k}.xml.rels"), &one("chart", format!("../charts/chart{k}.xml")));
        zip.text(&format!("xl/drawings/drawing{k}.xml"), &format!("{XML}<xdr:wsDr xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><xdr:oneCellAnchor><xdr:from><xdr:col>{wide}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>1</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:ext cx=\"{}\" cy=\"{}\"/><xdr:graphicFrame macro=\"\"><xdr:nvGraphicFramePr><xdr:cNvPr id=\"2\" name=\"{}\"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/></xdr:xfrm><a:graphic><a:graphicData uri=\"{CHART}\"><c:chart xmlns:c=\"{CHART}\" xmlns:r=\"{REL}\" r:id=\"rId1\"/></a:graphicData></a:graphic></xdr:graphicFrame><xdr:clientData/></xdr:oneCellAnchor></xdr:wsDr>", size(i.w * 1.2), size(i.h * 1.2), esc(&all[k - 1].name)));
        zip.text(&format!("xl/charts/chart{k}.xml"), xml);
    }
    zip.done()
}

/// `A`, `B`, ... `Z`, `AA`.
pub fn column(k: usize) -> String {
    let own = ((b'A' + (k % 26) as u8) as char).to_string();
    if k < 26 { own } else { column(k / 26 - 1) + &own }
}
fn sheet(s: &Sheet, first: bool, formats: &[&str], drawing: bool) -> String {
    let wide = s.rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut out = format!("{XML}<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{REL}\">{}<sheetViews><sheetView{} workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews><sheetFormatPr defaultRowHeight=\"15\"/><cols>", if drawing { "<sheetPr><pageSetUpPr fitToPage=\"1\"/></sheetPr>" } else { "" }, if first { " tabSelected=\"1\"" } else { "" });
    for k in 0..wide {
        let long = s.rows.iter().filter_map(|r| r.get(k)).map(|c| match c {
            Cell::Words(t) => t.lines().map(|l| l.chars().count()).max().unwrap_or(0),
            Cell::Number(..) | Cell::Sum(..) => 10,
            Cell::None => 0,
        }).max().unwrap_or(0);
        let _ = write!(out, "<col min=\"{0}\" max=\"{0}\" width=\"{1}\" customWidth=\"1\"/>", k + 1, (long as f64 * 1.05 + 4.0).clamp(9.0, 52.0));
    }
    out.push_str("</cols><sheetData>");
    for (n, row) in s.rows.iter().enumerate() {
        let _ = write!(out, "<row r=\"{}\">", n + 1);
        for (k, c) in row.iter().enumerate() {
            let at = format!("{}{}", column(k), n + 1);
            let _ = match c {
                // Words are said to be words, so nothing that begins with `=` is ever worked out.
                Cell::Words(t) => write!(out, "<c r=\"{at}\" s=\"{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", if n == 0 { 1 } else { 0 }, esc(&t.chars().take(32_000).collect::<String>())),
                Cell::Number(v, f) => write!(out, "<c r=\"{at}\" s=\"{}\"><v>{v}</v></c>", 2 + formats.binary_search(&f.as_str()).map_or(0, |k| k + 1)),
                Cell::Sum(how, v, f) => write!(out, "<c r=\"{at}\" s=\"{}\"><f>{}</f><v>{v}</v></c>", 2 + formats.binary_search(&f.as_str()).map_or(0, |k| k + 1), esc(how)),
                Cell::None => write!(out, "<c r=\"{at}\" s=\"{}\"/>", if n == 0 { 1 } else { 0 }),
            };
        }
        out.push_str("</row>");
    }
    let _ = write!(out, "</sheetData><autoFilter ref=\"A1:{}{}\"/><pageMargins left=\"0.5\" right=\"0.5\" top=\"0.6\" bottom=\"0.6\" header=\"0.3\" footer=\"0.3\"/><pageSetup orientation=\"landscape\" fitToHeight=\"0\"/>{}</worksheet>", column(wide - 1), s.rows.len(), if drawing { "<drawing r:id=\"rId1\"/>" } else { "" });
    out
}
/// 0 is for words, 1 for the heads, 2 for plain numbers, and from 3 on there is one for each way to write a number.
fn styles(formats: &[&str]) -> String {
    let list: String = formats.iter().enumerate().map(|(k, f)| format!("<numFmt numFmtId=\"{}\" formatCode=\"{}\"/>", 165 + k, esc(f))).collect();
    let list = if formats.is_empty() { String::new() } else { format!("<numFmts count=\"{}\">{list}</numFmts>", formats.len()) };
    let numbers: String = (0..=formats.len()).map(|k| format!("<xf numFmtId=\"{}\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\" applyAlignment=\"1\"><alignment vertical=\"top\"/></xf>", if k == 0 { 0 } else { 164 + k })).collect();
    format!("{XML}<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">{list}<fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font><font><b/><sz val=\"11\"/><color rgb=\"FF343A62\"/><name val=\"Calibri\"/><family val=\"2\"/></font></fonts><fills count=\"3\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill><fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFECEEFA\"/><bgColor indexed=\"64\"/></patternFill></fill></fills><borders count=\"2\"><border><left/><right/><top/><bottom/><diagonal/></border><border><left/><right/><top/><bottom style=\"thin\"><color rgb=\"FF7880C0\"/></bottom><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"{}\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyAlignment=\"1\"><alignment vertical=\"top\" wrapText=\"1\"/></xf><xf numFmtId=\"0\" fontId=\"1\" fillId=\"2\" borderId=\"1\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\" applyAlignment=\"1\"><alignment vertical=\"top\"/></xf>{numbers}</cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>", formats.len() + 3)
}

#[cfg(test)]
pub fn as_number(words: &str) -> Option<(f64, String)> {
    number(words)
}
