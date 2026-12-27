//! Charts. A chart is a table shown another way: its style says which way, and its numbers stay rows. This file reads the
//! numbers as people write them, finds out what is a head, a series and a total, and picks a kind where nobody named one.
//! `src/plot.rs` works out where everything goes. `web/src/chart.ts` does the same as this file; a test keeps the two equal.

use crate::model::{Item, Kind, Style};
use crate::rich;
use crate::table::{self, tint};

/// What a chart can be. `chart` picks one of them.
pub const STYLES: &[Style] = &[
    Style::Bars, Style::Columns, Style::Stacked, Style::Line, Style::Share, Style::Ring, Style::Dots, Style::Waterfall, Style::Number, Style::Compare, Style::Chart,
];

/// A number out of a cell, and how it was written.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Read {
    pub v: f64,
    /// What stands before it, such as `$`, and after it, such as `%` or ` kg`.
    pub lead: String,
    pub tail: String,
    pub decimals: usize,
    /// The sign between thousands, if there was one.
    pub group: Option<char>,
    /// What a word behind it makes of it, such as 1000 for `k`.
    pub times: f64,
}

const MONEY: &str = "$€£¥₹₩₽₺₿฿₫₴₦₱¢";
const BEFORE: &[&str] = &["usd", "eur", "gbp", "chf", "inr", "jpy", "cny", "aud", "cad", "rs", "kr", "us", "about", "approx", "circa", "ca", "around", "nearly", "almost", "over", "under", "up", "down", "to"];

/// Whether a cell can only be meant the continental way, 1.284,50 (1), or only the other way, 1,284.50 (-1).
fn way(words: &str) -> i32 {
    let c: Vec<char> = words.chars().collect();
    // Days and versions have points, too.
    let Some(at) = c.iter().position(char::is_ascii_digit).filter(|_| number(words, false).is_some()) else { return 0 };
    let (runs, seps) = runs(&c, at, true);
    let kinds = (seps.contains(&','), seps.contains(&'.'));
    match (kinds, seps.len()) {
        ((false, false), _) => 0,
        ((true, true), _) => if seps.last() == Some(&',') { 1 } else { -1 },
        // Twice the same sign stands between thousands.
        (_, n) if n > 1 => if runs[1..].iter().any(|r| r.1 != 3) { 0 } else if kinds.0 { -1 } else { 1 },
        _ if runs[runs.len() - 1].1 != 3 => if kinds.0 { 1 } else { -1 },
        _ => 0,
    }
}
/// Runs of digits from `at` on, as where they begin and how long they are, and the signs between them.
fn runs(c: &[char], at: usize, only: bool) -> (Vec<(usize, usize)>, Vec<char>) {
    let digits = |from: usize| c[from.min(c.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
    let (mut runs, mut seps) = (vec![(at, digits(at))], vec![]);
    loop {
        let (from, long) = runs[runs.len() - 1];
        let end = from + long;
        let Some(&s) = c.get(end) else { break };
        let next = digits(end + 1);
        let thin = matches!(s, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\'' | '\u{2019}');
        // A space or a high comma only stands between thousands.
        let fits = if thin { next == 3 && (1..=3).contains(&long) && (runs.len() == 1 || long == 3) } else { matches!(s, ',' | '.') && next > 0 };
        if !fits {
            break;
        }
        runs.push((end + 1, next));
        if !(thin && only) {
            seps.push(s);
        }
    }
    (runs, seps)
}

/// The number a cell begins with: "$2,140", "3.5k", "12 %", "1 284", "(300)" or "about 5". `comma`: decimals stand after a comma.
/// Nothing for words, dates and versions.
pub fn number(words: &str, comma: bool) -> Option<Read> {
    let bare = rich::bare(words);
    let c: Vec<char> = bare.trim().chars().collect();
    let (mut at, mut minus, mut paren, mut lead) = (0, false, false, String::new());
    loop {
        let s = *c.get(at)?;
        if s.is_ascii_digit() || matches!(s, '.' | ',') && c.get(at + 1).is_some_and(char::is_ascii_digit) {
            break;
        }
        if s.is_alphabetic() {
            let word: String = c[at..].iter().take_while(|c| c.is_alphabetic()).collect();
            if !BEFORE.contains(&word.to_lowercase().as_str()) {
                return None;
            }
            at += word.chars().count();
            if word.chars().count() < 4 && word.chars().all(char::is_uppercase) {
                lead.push_str(&word);
            }
            continue;
        }
        match s {
            '-' | '\u{2212}' | '\u{2013}' => minus = true,
            '(' => paren = true,
            _ if MONEY.contains(s) => lead.push(s),
            _ if s.is_whitespace() => if !lead.is_empty() && !lead.ends_with(' ') { lead.push(' ') },
            '+' | '~' | '\u{2248}' | '<' | '>' | '=' | '.' => {}
            _ => return None,
        }
        at += 1;
    }
    let whole = c[at].is_ascii_digit();
    let (all, seps) = if whole { runs(&c, at, false) } else { (vec![(at, 0), (at + 1, c[at + 1..].iter().take_while(|c| c.is_ascii_digit()).count())], vec!['.']) };
    let text = |r: &(usize, usize)| c[r.0..r.0 + r.1].iter().collect::<String>();
    let (mut int, mut part, mut group) = (text(&all[0]), String::new(), None);
    let marks: Vec<char> = seps.iter().copied().filter(|s| matches!(s, ',' | '.')).collect();
    let mixed = marks.contains(&',') && marks.contains(&'.');
    for (k, s) in seps.iter().enumerate() {
        let (r, last) = (&all[k + 1], k + 1 == seps.len());
        let decimal = match s {
            ',' | '.' if !whole => true,
            ',' | '.' if mixed => last && marks.iter().filter(|m| *m == s).count() == 1,
            ',' | '.' if marks.len() > 1 => false,
            ',' | '.' => r.1 != 3 || all[0].1 > 3 || int == "0" || (*s == ',') == comma,
            _ => false,
        };
        if decimal {
            part = text(r);
        } else if r.1 != 3 {
            // 1.2.3 is a version and 01.02.2025 a day.
            return None;
        } else {
            int.push_str(&text(r));
            group = Some(if s.is_whitespace() { ' ' } else { *s });
        }
    }
    let mut v = format!("{int}.{part}0").parse::<f64>().ok()?;
    at = all.last().map(|r| r.0 + r.1)?;
    let two = |at: usize| (c.get(at) == Some(&':') && c.len() > at + 2 && c[at + 1].is_ascii_digit() && c[at + 2].is_ascii_digit()).then(|| (c[at + 1] as u32 as f64 - 48.0) * 10.0 + c[at + 2] as u32 as f64 - 48.0);
    if let Some(m) = two(at).filter(|_| part.is_empty()) {
        v += m / 60.0;
        at += 3;
        if let Some(s) = two(at) {
            v += s / 3600.0;
            at += 3;
        }
    }
    if matches!(c.get(at), Some('/' | '-')) && c.get(at + 1).is_some_and(char::is_ascii_digit) && c[at..].iter().filter(|s| **s == c[at]).count() > 1 {
        return None;
    }
    let apart = c.get(at).is_some_and(|c| c.is_whitespace());
    let from = at + c[at..].iter().take_while(|c| c.is_whitespace()).count();
    let word: String = c[from..].iter().take_while(|c| c.is_alphabetic()).collect();
    let money = lead.chars().any(|c| MONEY.contains(c));
    let times = match word.as_str() {
        "k" | "K" => 1e3,
        "M" => 1e6,
        "m" if money && !apart => 1e6,
        "B" | "b" if money && !apart => 1e9,
        w => match w.to_lowercase().as_str() {
            "tsd" | "thousand" => 1e3,
            "mn" | "mio" | "mln" | "million" | "millions" => 1e6,
            "bn" | "mrd" | "billion" | "billions" => 1e9,
            _ => 1.0,
        },
    };
    let rest = if times > 1.0 { from + word.chars().count() } else { at };
    let tail: String = c[rest.min(c.len())..].iter().filter(|s| !(paren && **s == ')')).collect();
    let v = v * times * if minus || paren { -1.0 } else { 1.0 };
    Some(Read { v, lead, tail: tail.trim_end().into(), decimals: part.len(), group, times }).filter(|r| r.v.abs() < 1e15)
}

/// How numbers of a chart are said that nobody wrote: at an axis, and sums.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Format {
    pub lead: String,
    pub tail: String,
    pub group: String,
    pub comma: bool,
    pub decimals: usize,
}
/// With so many digits after the point, and a sign between thousands.
fn fixed(v: f64, digits: usize, f: &Format) -> String {
    let p = 10f64.powi(digits as i32);
    let n = (v.abs() * p + 0.5 + 1e-9).floor();
    let whole = format!("{}", (n / p).floor());
    let mut out = String::new();
    for (k, c) in whole.chars().enumerate() {
        if k > 0 && (whole.len() - k).is_multiple_of(3) {
            out.push_str(&f.group);
        }
        out.push(c);
    }
    if digits > 0 {
        let part = n - (n / p).floor() * p;
        out.push(if f.comma { ',' } else { '.' });
        out.push_str(&format!("{:0>digits$}", format!("{part}")));
    }
    out
}
/// Without zeros that say nothing.
fn plain(v: f64, digits: usize, f: &Format) -> String {
    let t = fixed(v, digits, f);
    if digits == 0 { t } else { t.trim_end_matches('0').trim_end_matches(['.', ',']).to_string() }
}
fn wear(v: f64, words: String, f: &Format) -> String {
    let minus = if v < 0.0 && words.contains(|c: char| ('1'..='9').contains(&c)) { "-" } else { "" };
    format!("{minus}{}{words}{}", f.lead, f.tail)
}
/// A sum: 97, 12.3K, 1.2M.
pub fn say(v: f64, f: &Format) -> String {
    let (per, sign) = match v.abs() {
        a if a >= 999_950_000.0 => (1e9, "B"),
        a if a >= 999_950.0 => (1e6, "M"),
        a if a >= 1e4 => (1e3, "K"),
        _ => (1.0, ""),
    };
    wear(v, plain(v / per, if per > 1.0 { 1 } else { f.decimals.min(3) }, f) + sign, f)
}
/// `63000` as `63,000`. Shorter numbers, and those that have their signs already, stay as they are.
pub fn thousands(words: &str, sign: &str) -> String {
    let all: Vec<char> = words.chars().collect();
    let Some(from) = all.iter().position(char::is_ascii_digit) else { return words.into() };
    let many = all[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mark = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || matches!(c, '.' | ',' | '_' | '/' | ':' | '#'));
    let after = &all[from + many..];
    // `12.345.678` has them, `12345.6` and `12345,60` have not.
    let grouped = matches!(after.first(), Some('.' | ',')) && after[1..].iter().take_while(|c| c.is_ascii_digit()).count() == 3;
    if many < 5 || grouped || from > 0 && mark(all.get(from - 1)) || matches!(after.first(), Some('/' | ':' | '-')) { return words.into() }
    let mut out: String = all[..from].iter().collect();
    for k in 0..many {
        if k > 0 && (many - k).is_multiple_of(3) { out.push_str(sign) }
        out.push(all[from + k]);
    }
    out.extend(after);
    out
}
/// How many digits stand behind the point.
pub fn digits(said: &str, f: &Format) -> usize {
    said.rsplit_once(if f.comma { ',' } else { '.' }).map_or(0, |(_, t)| t.chars().take_while(char::is_ascii_digit).count()).min(3)
}
/// With so many digits, also if the last ones are zeros: 2.20.
pub fn exactly(v: f64, digits: usize, f: &Format) -> String {
    if v.abs() >= 1e4 { say(v, f) } else { wear(v, fixed(v, digits, f), f) }
}
/// The same with all its digits: 36,900.
pub fn full(v: f64, f: &Format) -> String {
    wear(v, plain(v, f.decimals.min(3), f), f)
}
/// The numbers of an axis, all of one kind.
pub fn ticks(all: &[f64], step: f64, f: &Format) -> Vec<String> {
    let most = all.iter().fold(0.0, |a: f64, v| a.max(v.abs()));
    let (per, sign) = if most >= 1e9 { (1e9, "B") } else if most >= 1e6 { (1e6, "M") } else if most >= 1e4 { (1e3, "K") } else { (1.0, "") };
    let mut digits = 0;
    while digits < 6 && ((step / per) * 10f64.powi(digits) + 1e-6).fract() > 1e-5 {
        digits += 1;
    }
    all.iter().map(|v| if *v == 0.0 { wear(0.0, "0".into(), f) } else { wear(*v, fixed(v / per, digits as usize, f) + sign, f) }).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub name: String,
    /// A colour in braces behind its name.
    pub tint: Option<String>,
    /// The column of the table it is in.
    pub column: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    /// A colour in braces, `aim` or `hurts`.
    pub tint: Option<String>,
    /// The row of the table it is in.
    pub at: usize,
    /// For each series: the number, nothing for an empty cell or words.
    pub values: Vec<Option<f64>>,
    /// The same as it is written.
    pub said: Vec<String>,
    pub tints: Vec<Option<String>>,
    /// Stands on the ground in a waterfall.
    pub total: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    /// What it is drawn as, never `chart`.
    pub kind: Style,
    pub name: String,
    pub series: Vec<Series>,
    pub rows: Vec<Row>,
    pub goal: Option<(f64, String)>,
    pub format: Format,
    /// Whether the first row is the head.
    pub head: bool,
}

const TIMES: &str = " today yesterday tomorrow now this last next am pm week day month year quarter hour weekend \
jan january januar enero janvier feb february februar febrero mar march maerz märz marzo mars apr april abril avril may mai mayo jun june juni junio juin \
jul july juli julio juillet aug august agosto août sep sept september septiembre septembre oct october okt oktober octubre octobre nov november noviembre novembre \
dec december dez dezember dic diciembre \
mon monday montag lunes lundi tue tues tuesday dienstag martes mardi wed wednesday mittwoch miércoles mercredi thu thur thurs thursday donnerstag jueves jeudi \
fri friday freitag viernes vendredi sat saturday samstag sábado samedi sun sunday sonntag domingo dimanche morning noon afternoon evening night midnight spring summer autumn fall winter ";
/// "Jan", "Q3 2025", "2025-01-03", "Week 12", "8:30": something that has an order in time. A number alone only below a head such as "Day".
pub fn is_time(words: &str, counted: bool) -> bool {
    let low = words.to_lowercase();
    let parts: Vec<&str> = low.split(|c: char| c.is_whitespace() || matches!(c, '-' | '/' | '.' | ',' | ':' | '\'' | '\u{2019}' | '\u{2013}')).filter(|p| !p.is_empty()).collect();
    let digits = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    let year = |p: &str| p.len() == 4 && digits(p) && (p.starts_with("19") || p.starts_with("20"));
    let sure = |p: &&str| {
        let (a, b) = p.split_at(p.find(|c: char| c.is_ascii_digit()).unwrap_or(p.len()));
        let end = p.trim_start_matches(|c: char| c.is_ascii_digit());
        year(p) || TIMES.contains(&format!(" {p} ")) || matches!(a, "q" | "h" | "w" | "kw" | "cw" | "wk" | "fy") && digits(b) && b.len() < 5 || p.len() > end.len() && matches!(end, "am" | "pm" | "h")
    };
    let clock = low.contains(':') && parts.iter().all(|p| digits(p)) && parts.len() > 1;
    let some = parts.iter().filter(|p| sure(p)).count();
    !parts.is_empty() && (some > 0 || counted || clock) && parts.iter().all(|p| sure(p) || digits(p) && p.len() < 3 || digits(p) && p.len() == 4 && some > 0)
}
/// Four digits that are most likely a year.
fn yearlike(words: &str) -> bool {
    let w = words.trim();
    w.len() == 4 && (w.starts_with("19") || w.starts_with("20")) && w.chars().all(|c| c.is_ascii_digit())
}
pub const GOALS: &[&str] = &["goal", "target", "ziel"];
const TOTALS: &[&str] = &["total", "sum", "result", "end", "net", "balance", "gesamt", "summe", "ergebnis"];
const LEFT: &[&str] = &["profit", "margin", "left", "remaining", "remainder", "income", "earnings", "surplus", "loss", "gewinn", "rest", "today", "now", "closing", "final"];
fn named_as(words: &str, list: &[&str]) -> bool {
    words.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| list.contains(&w))
}
/// A row called Total, or one marked with `= `.
fn is_total(words: &str) -> bool {
    words.starts_with("= ") || TOTALS.contains(&words.trim().to_lowercase().as_str())
}

pub fn is_style(s: Style) -> bool {
    STYLES.contains(&s) || crate::echarts::KINDS.contains(&s)
}
/// Whether the first row of a table only names its columns.
fn headed(rows: &[Vec<String>], comma: bool) -> bool {
    let has = |c: &String| number(tint(c).0, comma).is_some();
    let year = |c: &String| yearlike(tint(c).0);
    let later = &rows[0][1.min(rows[0].len())..];
    if later.is_empty() || later.iter().all(|c| c.is_empty()) && !rows[0][0].is_empty() {
        return false;
    }
    if !later.iter().any(has) {
        return true;
    }
    // Years over the columns are names, not numbers.
    let below = rows[1..].iter().any(|r| r[1..].iter().any(|c| has(c) && !year(c)));
    below && (later.iter().all(|c| !has(c) || year(c)) || rows[0][0].is_empty() && later.len() > 1)
}
pub fn continental(rows: &[Vec<String>]) -> bool {
    rows.iter().flat_map(|r| r.iter().skip(1)).map(|c| way(tint(c).0)).sum::<i32>() > 0
}

/// Bars as they were before there were other charts: two columns without a head, drawn as boxes with their numbers in them.
/// Boards that have them look as they always did.
pub fn classic(item: &Item) -> bool {
    if item.style != Style::Bars || !item.goal.is_empty() {
        return false;
    }
    let rows = table::read(&item.text).1;
    let comma = continental(&rows);
    rows[0].len() < 3 && (rows[0].len() < 2 || !headed(&rows, comma) && !rows.iter().any(|r| number(tint(&r[1]).0, comma).is_some_and(|n| n.v < 0.0)))
}
/// Whether a table is drawn as a chart.
pub fn is(item: &Item) -> bool {
    item.kind == Kind::Table && is_style(item.style) && !classic(item)
}

/// Signs for steps that are written without any, so that they lead from the first number to the last: 900, 320, 280, 90, 60, 270.
/// Only if there is just one way.
fn signs(v: &[f64]) -> Option<Vec<f64>> {
    let steps = v.len().checked_sub(2).filter(|n| (1..=12).contains(n) && v.iter().all(|v| *v >= 0.0))?;
    let (first, last, near) = (v[0], v[v.len() - 1], v.iter().fold(0.0, |a: f64, b| a.max(*b)) * 1e-6 + 1e-9);
    let sum = |m: usize| (0..steps).fold(first, |a, k| a + if m >> k & 1 == 1 { -v[k + 1] } else { v[k + 1] });
    let mut found = (0..1usize << steps).filter(|m| (sum(*m) - last).abs() <= near);
    let one = found.next().filter(|_| found.next().is_none())?;
    Some((0..steps).map(|k| if one >> k & 1 == 1 { -1.0 } else { 1.0 }).collect())
}
/// Whether these numbers go up and down from the first to the last, and that was meant.
fn leads(rows: &[Row]) -> bool {
    let v: Option<Vec<f64>> = rows.iter().map(|r| r.values[0]).collect();
    let (Some(v), true) = (v, rows.len() > 2) else { return false };
    let (last, end) = (v.len() - 1, &rows[v.len() - 1].name);
    let sum: f64 = v[..last].iter().sum();
    let near = v.iter().fold(0.0, |a: f64, b| a.max(b.abs())) * 0.006;
    if v[1..last].iter().any(|v| *v < 0.0) {
        return (sum - v[last]).abs() <= near || is_total(end);
    }
    v[last] < v[0] && last < 8 && (named_as(end, LEFT) || is_total(end)) && signs(&v).is_some()
}

fn pick(rows: &[Row], series: &[Series], corner: &str, format: &Format) -> Style {
    let full: Vec<&Row> = rows.iter().filter(|r| r.values.iter().any(Option::is_some)).collect();
    let counted = is_time(corner, false);
    if series.is_empty() {
        return Style::Columns;
    }
    if full.len() == 1 && series.len() == 1 {
        return Style::Number;
    }
    if full.len() > 2 && rows.iter().all(|r| is_time(&r.name, counted)) {
        return Style::Line;
    }
    if series.len() == 1 && leads(rows) {
        return Style::Waterfall;
    }
    let of = |k: usize| full.iter().filter_map(|r| r.values[k]).collect::<Vec<f64>>();
    if series.len() == 1 && (2..=10).contains(&full.len()) {
        let v = of(0);
        if v.iter().all(|v| *v > 0.0) && (v.iter().sum::<f64>() - 100.0).abs() <= if format.tail.trim() == "%" { 1.5 } else { 0.05 } {
            return Style::Share;
        }
    }
    if series.len() == 2 && full.len() > 2 && !series.iter().any(|s| yearlike(&s.name) || is_time(&s.name, false)) {
        // Two numbers of one kind stand side by side. Of two kinds, such as a price and a rating, they make a place.
        let most = |k: usize| of(k).iter().fold(0.0, |a: f64, v| a.max(v.abs()));
        let (a, b) = (most(0), most(1));
        if !series[0].name.is_empty() && a.max(b) >= 2.5 * a.min(b) {
            return Style::Dots;
        }
    }
    if full.len() <= 6 && rows.iter().all(|r| r.name.chars().count() <= 10) { Style::Columns } else { Style::Bars }
}

pub fn read(item: &Item) -> Chart {
    let (name, rows) = table::read(&item.text);
    let comma = continental(&rows);
    let head = headed(&rows, comma);
    let plain = |c: &str| rich::bare(tint(c).0).split_whitespace().collect::<Vec<_>>().join(" ");
    let body = &rows[usize::from(head)..];
    let mut series: Vec<Series> = (1..rows[0].len())
        .filter(|k| body.iter().any(|r| number(tint(&r[*k]).0, comma).is_some()))
        .map(|k| Series { name: if head { plain(&rows[0][k]) } else { String::new() }, tint: if head { tint(&rows[0][k]).1 } else { None }, column: k })
        .collect();
    if series.is_empty() && rows[0].len() > 1 {
        series.push(Series { name: if head { plain(&rows[0][1]) } else { String::new() }, tint: None, column: 1 });
    }
    // A column that says `Goal` and the same number in every row is the goal, not one more thing to compare.
    let mut aimed = None;
    if item.goal.is_empty() && series.len() > 1 && !crate::echarts::KINDS.contains(&item.style) {
        aimed = series.iter().position(|s| GOALS.contains(&s.name.to_lowercase().as_str())).and_then(|k| {
            let all: Vec<Option<Read>> = body.iter().filter(|r| r.iter().any(|c| !c.is_empty())).map(|r| number(tint(&r[series[k].column]).0, comma)).collect();
            let first = all[0].clone()?;
            all.iter().all(|r| r.as_ref().is_some_and(|r| r.v == first.v)).then(|| {
                let s = series.remove(k);
                (first.v, format!("{} {}", s.name, plain(&body.iter().find(|r| !r[s.column].is_empty()).unwrap()[s.column])))
            })
        });
    }
    let (mut lines, mut found): (Vec<Row>, Vec<Read>) = (vec![], vec![]);
    for (n, r) in body.iter().enumerate().filter(|(_, r)| r.iter().any(|c| !c.is_empty())) {
        let read: Vec<Option<Read>> = series.iter().map(|s| number(tint(&r[s.column]).0, comma)).collect();
        found.extend(read.iter().flatten().cloned());
        let name = plain(&r[0]);
        lines.push(Row {
            total: is_total(&name),
            name: name.strip_prefix("= ").unwrap_or(&name).into(),
            tint: tint(&r[0]).1,
            at: n + usize::from(head),
            values: read.iter().map(|r| r.as_ref().map(|r| r.v)).collect(),
            said: series.iter().map(|s| plain(&r[s.column])).collect(),
            tints: series.iter().map(|s| tint(&r[s.column]).1).collect(),
        });
    }
    let same = |of: fn(&Read) -> &String| found.first().map(of).filter(|a| found.iter().all(|r| of(r) == *a)).cloned().unwrap_or_default();
    let tail = same(|r| &r.tail);
    let format = Format {
        lead: same(|r| &r.lead),
        tail: if tail.trim().chars().count() < 3 { tail } else { String::new() },
        group: found.iter().find_map(|r| r.group).unwrap_or(if comma { '.' } else { ',' }).to_string(),
        comma,
        decimals: found.iter().map(|r| if r.v.abs() < 1e4 { r.decimals } else { 0 }).max().unwrap_or(0),
    };
    if item.snug {
        lines.iter_mut().flat_map(|r| r.said.iter_mut()).for_each(|t| *t = thousands(t, &format.group));
    }
    let goal = {
        let (n, words) = item.goal.split_once(": ").unwrap_or((&item.goal, ""));
        aimed.or(number(n, comma).map(|r| (r.v, if words.is_empty() { format!("Goal {}", n.trim()) } else { words.trim().to_string() })))
    };
    let less = lines.iter().any(|r| r.values.iter().flatten().any(|v| *v < 0.0));
    let kind = match item.style {
        Style::Chart => pick(&lines, &series, if head { &rows[0][0] } else { "" }, &format),
        // Parts of a whole have one series and nothing below zero.
        Style::Share | Style::Ring if less => Style::Bars,
        Style::Share | Style::Ring if series.len() > 1 => Style::Stacked,
        Style::Dots | Style::Stacked if series.len() < 2 => Style::Columns,
        Style::Waterfall if series.len() > 1 => Style::Columns,
        Style::Compare if series.len() < 2 => Style::Bars,
        s => s,
    };
    let mut chart = Chart { kind, name, series, rows: lines, goal, format, head };
    match kind {
        Style::Waterfall if !chart.series.is_empty() => chart.steps(),
        // The sum of the others is not one more part.
        Style::Share | Style::Ring if chart.rows.len() > 2 && !chart.series.is_empty() => {
            let (last, rest) = chart.rows.split_last().unwrap();
            let sum: f64 = rest.iter().filter_map(|r| r.values[0]).sum();
            if last.total && last.values[0].is_none_or(|v| (v - sum).abs() <= sum * 0.006) {
                chart.rows.pop();
            }
        }
        _ => {}
    }
    chart
}

impl Chart {
    /// Which rows stand on the ground, and which way steps go that have no sign.
    fn steps(&mut self) {
        let v: Option<Vec<f64>> = self.rows.iter().map(|r| r.values[0]).collect();
        if let Some(s) = v.filter(|_| !self.rows.iter().rev().skip(1).any(|r| r.total)).and_then(|v| signs(&v)) {
            for (r, s) in self.rows[1..].iter_mut().zip(s) {
                r.values[0] = r.values[0].map(|v| v * s);
            }
        }
        let (mut now, count) = (0.0, self.rows.len());
        for k in 0..count {
            let r = &mut self.rows[k];
            let near = 1e-9 + r.values[0].unwrap_or(0.0).abs() * 0.006;
            // A total that nobody worked out yet.
            if r.total && r.values[0].is_none() && k > 0 {
                r.values[0] = Some(now);
                r.said[0] = full(now, &self.format);
            }
            let Some(v) = r.values[0] else { continue };
            // What is called Profit stands on the ground also when it is no longer the sum: then one sees that.
            r.total = k == 0 || r.total || k + 1 == count && count > 2 && ((v - now).abs() <= near || named_as(&r.name, LEFT));
            now = if r.total { v } else { now + v };
        }
    }
    pub fn aimed(&self) -> bool {
        self.rows.iter().any(|r| r.aim())
    }
}
impl Row {
    pub fn aim(&self) -> bool {
        self.tint.as_deref() == Some("aim") || self.tints.iter().any(|t| t.as_deref() == Some("aim"))
    }
}
