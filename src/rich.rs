//! Words with a little Markdown in them: **bold**, ~~strike~~, ==highlight==, `code`, [links](https://example.com),
//! bullets, numbers and checkboxes. Works out the rows and where each piece of text stands.
//! `web/src/rich.ts` does the same; a test keeps the two equal.

use crate::look::{Role, look, plain_face, role, size_as};
use crate::model::{Font, Item, Kind};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    pub bold: bool,
    pub strike: bool,
    pub high: bool,
    pub code: bool,
    pub link: Option<String>,
}
/// Words of one kind next to each other. `x` is from the start of the row.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub mark: Mark,
    pub x: f64,
    pub w: f64,
}
/// What stands before a paragraph of a list.
#[derive(Clone, Debug, PartialEq)]
pub enum Lead {
    Dot,
    Check(bool),
    Number(String),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub runs: Vec<Run>,
    pub w: f64,
    pub indent: f64,
    /// Only in the first row of a paragraph.
    pub lead: Option<Lead>,
    /// Part of a list, which stands on the left also where other words are centred.
    pub listed: bool,
    pub size: f64,
    pub role: Role,
    /// From the top of the words to the top of this row.
    pub y: f64,
    /// The paragraph it belongs to.
    pub line: usize,
}

struct Paragraph {
    letters: Vec<(char, usize)>,
    marks: Vec<Mark>,
    lead: Option<Lead>,
    level: f64,
    size: f64,
    role: Role,
}

/// "- ", "* ", "[ ] ", "- [x] " or "1. " at the start: what it means and how long it is.
fn lead_of(t: &str) -> Option<(Lead, usize)> {
    let dash = if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("\u{2022} ") { t.chars().next().unwrap().len_utf8() + 1 } else { 0 };
    let rest = &t[dash..];
    if rest.starts_with("[ ] ") {
        return Some((Lead::Check(false), dash + 4));
    }
    if rest.starts_with("[x] ") || rest.starts_with("[X] ") {
        return Some((Lead::Check(true), dash + 4));
    }
    if dash > 0 {
        return Some((Lead::Dot, dash));
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    ((1..=2).contains(&digits) && t[digits..].starts_with(". ")).then(|| (Lead::Number(t[..=digits].into()), digits + 2))
}

const PAIRS: [(&str, usize); 4] = [("**", 0), ("~~", 1), ("==", 2), ("`", 3)];

/// Takes the signs out of a paragraph. One that is not closed, or has a space after it, is only a sign.
fn inline(text: &str) -> (Vec<(char, usize)>, Vec<Mark>) {
    let mut letters = vec![];
    let mut marks: Vec<Mark> = vec![Mark::default()];
    let mut now = Mark::default();
    let mut open = [false; 4];
    let mut at = 0;
    let index = |m: &Mark, marks: &mut Vec<Mark>| marks.iter().position(|o| o == m).unwrap_or_else(|| {
        marks.push(m.clone());
        marks.len() - 1
    });
    'letters: while at < text.len() {
        let rest = &text[at..];
        for (sign, k) in PAIRS {
            if !rest.starts_with(sign) || (now.code && k != 3) {
                continue;
            }
            let after = &rest[sign.len()..];
            let opens = !open[k] && !after.starts_with([' ', '\u{0}']) && after.find(sign).is_some_and(|e| e > 0 && !after[..e].ends_with(' '));
            if open[k] || opens {
                open[k] = !open[k];
                match k {
                    0 => now.bold = open[k],
                    1 => now.strike = open[k],
                    2 => now.high = open[k],
                    _ => now.code = open[k],
                }
                at += sign.len();
                continue 'letters;
            }
        }
        if !now.code && now.link.is_none() {
            // [words](address), or just an address.
            let named = rest.strip_prefix('[').and_then(|r| r.split_once("](")).filter(|(w, _)| !w.is_empty() && !w.contains(['[', ']'])).and_then(|(w, r)| Some((w, r.split_once(')')?.0)));
            let (words, address, long) = match named {
                Some((w, a)) if safe(a) => (w, a, w.len() + a.len() + 4),
                _ if rest.starts_with("https://") || rest.starts_with("http://") => {
                    let end = rest.find([' ', '"', '<', '>', ')']).unwrap_or(rest.len());
                    let a = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?']);
                    (a, a, a.len())
                }
                _ => ("", "", 0),
            };
            if long > 8 {
                let m = Mark { link: Some(address.into()), ..now.clone() };
                let k = index(&m, &mut marks);
                letters.extend(words.chars().map(|c| (c, k)));
                at += long;
                continue;
            }
        }
        // :cloud: is an icon, if there is one by that name.
        let icon = rest.strip_prefix(':').filter(|_| !now.code).and_then(|r| r.split_once(':')).filter(|(w, _)| w.len() < 20);
        if let Some((w, n)) = icon.and_then(|(w, _)| Some((w, crate::icons::number(crate::icons::find(w)?)?))) {
            let k = index(&now, &mut marks);
            letters.push((char::from_u32(0xE000 + n).unwrap(), k));
            at += w.len() + 2;
            continue;
        }
        let c = rest.chars().next().unwrap();
        let k = index(&now, &mut marks);
        letters.push((c, k));
        at += c.len_utf8();
    }
    (letters, marks)
}
/// Only addresses that open a page or a letter.
pub fn safe(address: &str) -> bool {
    ["https://", "http://", "mailto:"].iter().any(|s| address.starts_with(s)) && !address.contains([' ', '"', '<', '>'])
}

/// A section's title and the words on an arrow are taken as they are.
fn plain(kind: Kind) -> bool {
    matches!(kind, Kind::Section | Kind::Arrow)
}

fn paragraphs(item: &Item, first: Role) -> Vec<Paragraph> {
    let size = size_as(item, first);
    let large = item.snug && item.kind == Kind::Text && matches!(item.size, crate::model::Size::L | crate::model::Size::Xl);
    let caption = item.snug && item.shape == crate::model::Shape::Frame;
    let mut named = item.kind == Kind::Box || large;
    crate::facts::shown(item)
        .split('\n')
        .enumerate()
        .map(|(n, t)| {
            if plain(item.kind) || item.is_literal() {
                return Paragraph { letters: t.chars().map(|c| (c, 0)).collect(), marks: vec![Mark::default()], lead: None, level: 0.0, size, role: first };
            }
            let spaces = t.len() - t.trim_start_matches(' ').len();
            let lead = lead_of(&t[spaces..]);
            let (rest, level) = match &lead {
                Some((_, long)) => (&t[spaces + long..], (spaces / 2).min(3) as f64),
                None => (t, 0.0),
            };
            // A box is a name in bold with short lines under it, unless it starts with a list.
            named &= n > 0 || lead.is_none();
            let under = (item.kind == Kind::Box || large) && (n > 0 || !named);
            // `Check: a person who looks` in a note: the word that is explained stands out.
            let bold = n == 0 && item.snug && item.kind == Kind::Note && !rest.contains("**");
            let named_note = rest.split_once(": ").filter(|(w, _)| bold && w.split(' ').count() <= 4 && w.chars().count() <= 32 && !w.contains(['`', '[', '=', '~', '"'])).map(|(w, t)| format!("**{w}** {t}"));
            let rest = named_note.as_deref().unwrap_or(rest);
            let (letters, mut marks) = inline(rest);
            // A finished task is crossed out. In a table a tick means yes.
            if matches!(&lead, Some((Lead::Check(true), _))) && item.id != crate::table::CELL {
                marks.iter_mut().for_each(|m| m.strike = true);
            }
            Paragraph { letters, marks, lead: lead.map(|l| l.0), level, size: if caption { 14.0 } else if under && named && large { 15.5 } else if under && named { look().under[item.size.word()] * if item.letters.is_empty() { 1.0 } else { size / look().sizes["box"][item.size.word()] } } else { size }, role: if caption { Role::Under } else if !under { first } else if named { Role::Under } else { Role::Words } }
        })
        .collect()
}

/// How wide each letter is, and what comes before it.
fn sums(item: &Item, p: &Paragraph) -> Vec<f64> {
    let mut all = vec![0.0; p.letters.len() + 1];
    for (k, (c, m)) in p.letters.iter().enumerate() {
        let m = &p.marks[*m];
        let font = if m.code { Font::Code } else { item.font };
        all[k + 1] = all[k] + plain_face(font, p.role, m.bold).letter(*c) * p.size * if m.code { CODE } else { 1.0 };
    }
    all
}
/// Icons stand in the words as letters that no language uses.
pub fn is_icon(c: char) -> bool {
    ('\u{E000}'..='\u{E0FF}').contains(&c)
}
/// How wide an icon between words is.
pub const ICON: f64 = 1.3;
/// Code between other words is a little smaller, as its letters are wide.
pub const CODE: f64 = 0.94;
/// Room for the sign of a list, and for each level of it, in letter sizes.
const LEAD: f64 = 1.4;

pub fn rows(item: &Item, room: f64) -> Vec<Row> {
    rows_as(item, room, role(item))
}
/// The same for words that have another part to play, such as those in a table.
pub fn rows_as(item: &Item, room: f64, first: Role) -> Vec<Row> {
    let mut out: Vec<Row> = vec![];
    let mut y = 0.0;
    let all = paragraphs(item, first);
    for (n, p) in all.iter().enumerate() {
        let indent = if p.lead.is_some() { (LEAD * (p.level + 1.0) * p.size * 100.0).round() / 100.0 } else { 0.0 };
        let (sum, max) = (sums(item, p), if item.is_literal() { f64::INFINITY } else { room - indent + 0.01 });
        let wide = |a: usize, b: usize| sum[b] - sum[a];
        let mut lines: Vec<(usize, usize)> = vec![];
        let mut line: Option<(usize, usize)> = None;
        let mut start = 0;
        while start <= p.letters.len() {
            let end = p.letters[start..].iter().position(|(c, _)| *c == ' ').map_or(p.letters.len(), |k| start + k);
            let joined = line.map_or(start, |l| l.0);
            if wide(joined, end) <= max {
                line = if line.is_none() && start == end { None } else { Some((joined, end)) };
            } else {
                lines.extend(line.take());
                // A word that is too long for a row is cut where it has to be.
                let mut from = start;
                for k in start..end {
                    if k > from && wide(from, k + 1) > max {
                        lines.push((from, k));
                        from = k;
                    }
                }
                line = Some((from, end));
            }
            start = end + 1;
        }
        lines.push(line.unwrap_or((0, 0)));
        for (k, (a, b)) in lines.into_iter().enumerate() {
            let mut runs: Vec<Run> = vec![];
            for i in a..b {
                let (c, m) = p.letters[i];
                match runs.last_mut() {
                    Some(r) if r.mark == p.marks[m] && r.text.ends_with(is_icon) == is_icon(c) => {
                        r.text.push(c);
                        r.w = sum[i + 1] - sum[a] - r.x;
                    }
                    _ => runs.push(Run { text: c.into(), mark: p.marks[m].clone(), x: sum[i] - sum[a], w: sum[i + 1] - sum[i] }),
                }
            }
            out.push(Row { runs, w: sum[b] - sum[a], indent, lead: if k == 0 { p.lead.clone() } else { None }, listed: p.lead.is_some(), size: p.size, role: p.role, y, line: n });
            y += p.size * look().line_height;
        }
    }
    out
}
/// How high rows are together.
pub fn height(rows: &[Row]) -> f64 {
    rows.last().map_or(0.0, |r| r.y + r.size * look().line_height)
}
/// The widest line when nothing is broken.
pub fn natural(item: &Item) -> f64 {
    natural_as(item, role(item))
}
pub fn natural_as(item: &Item, first: Role) -> f64 {
    rows_as(item, 1e9, first).iter().map(|r| r.indent + r.w).fold(0.0, f64::max)
}
/// The words without their signs, for documents and lists.
pub fn bare(text: &str) -> String {
    text.split('\n').map(|t| { let t = t.trim_start(); inline(lead_of(t).map_or(t, |(_, n)| &t[n..])).0.iter().map(|l| l.0).filter(|c| !is_icon(*c)).collect::<String>() }).collect::<Vec<_>>().join("\n")
}
