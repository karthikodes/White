//! What a table says by itself, so that nobody has to say it: which numbers belong together and which is the best, which column is a
//! difference, which cells say nothing, and which row is one's own. Only tables of the compact way are read like this.
//! `web/src/wise.ts` does the same; a test keeps the two equal.

use crate::table::{Side, side, tint};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wise {
    /// Cells that say nothing: `none`, `not told`, `-`.
    pub quiet: Vec<Vec<bool>>,
    /// The best of those it can be compared with.
    pub best: Vec<Vec<bool>>,
    /// Columns that begin with a number stand at the right.
    pub right: Vec<bool>,
    /// Columns of plain amounts, not of years or post codes: long numbers get their signs there.
    pub counts: Vec<bool>,
    /// A column of differences: the largest of them, and whether some are below zero and some above it.
    pub bars: Vec<Option<(f64, bool, bool)>>,
    /// Rows and a column that are one's own.
    pub own_rows: Vec<bool>,
    pub own_column: Option<usize>,
    /// Short words, a job for each column: tinted cells and no lines.
    pub tiles: bool,
}

const NOTHING: &[&str] = &["none", "not told", "not known", "unknown", "n/a", "na", "-", "\u{2013}", "\u{2014}", "?", "nothing", "no data", "not given", "not measured", "not tested", "not stated", "no", "tbd"];

fn plain(cell: &str) -> &str {
    tint(cell).0.trim().trim_matches('*')
}
pub fn is_quiet(cell: &str) -> bool {
    let w = plain(cell).to_lowercase();
    w.is_empty() || NOTHING.contains(&w.as_str())
}
fn value(cell: &str) -> Option<f64> {
    let w = plain(cell).replace('\u{2212}', "-");
    let sign = if w.starts_with('-') { -1.0 } else { 1.0 };
    crate::chart::number(w.trim_start_matches(['+', '-']), false).map(|r| r.v * sign)
}
fn is_own(cell: &str) -> bool {
    let w = plain(cell).to_lowercase();
    w.contains("(ours)") || w.contains("(our ") || w == "ours" || w == "us" || w == "we" || w.starts_with("ours ") || w.starts_with("ours,") || w.starts_with("our ")
}
/// Numbers that are names.
fn is_code(head: &str) -> bool {
    let w = plain(head).to_lowercase();
    ["zip", "code", "post", "id", "no.", "nr", "number", "phone", "year", "port", "account"].iter().any(|n| w.split([' ', '-']).any(|t| t == *n)) || w.contains("postcode") || w.contains("plz")
}
/// Whether more is better (1), less is (-1), or nobody said.
pub fn aim(words: &str) -> i32 {
    let w = words.to_lowercase();
    let says = |a: &[&str]| a.iter().any(|a| w.contains(a));
    if says(&["higher is better", "more is better", "bigger is better", "larger is better", "higher the better", "higher = better", "\u{2191}"]) { 1 } else if says(&["lower is better", "less is better", "smaller is better", "lower the better", "lower = better", "\u{2193}"]) { -1 } else { 0 }
}

pub fn read(name: &str, rows: &[Vec<String>]) -> Wise {
    let (n, m) = (rows.len(), rows.first().map_or(0, Vec::len));
    let mut w = Wise {
        quiet: rows.iter().enumerate().map(|(k, r)| r.iter().map(|c| k > 0 && is_quiet(c)).collect()).collect(),
        best: vec![vec![false; m]; n],
        right: vec![false; m],
        counts: vec![false; m],
        bars: vec![None; m],
        own_rows: rows.iter().enumerate().map(|(k, r)| k > 0 && r.first().is_some_and(|c| is_own(c))).collect(),
        ..Default::default()
    };
    if n < 2 || m < 2 {
        return w;
    }
    let body = |c: usize| rows[1..].iter().map(move |r| r[c].as_str()).filter(|c| !is_quiet(c));
    let mut numbers = vec![false; m];
    for c in 1..m {
        let all = body(c).count();
        let begin = body(c).filter(|t| plain(t).trim_start_matches(['+', '-', '\u{2212}', '~', '<', '>', '$', '\u{20ac}', '\u{a3}', ' ']).starts_with(|c: char| c.is_ascii_digit())).count();
        let real = body(c).filter(|t| value(t).is_some()).count();
        w.right[c] = all > 0 && begin * 10 >= all * 7 && real * 2 >= all;
        numbers[c] = all > 0 && real * 10 >= all * 7;
        w.counts[c] = numbers[c] && !is_code(&rows[0][c]);
        // Whole phrases that only begin with a number are words.
        if w.right[c] && body(c).map(|t| plain(t).chars().count()).sum::<usize>() > all * 15 { w.right[c] = false }
        let signed = body(c).filter(|t| plain(t).starts_with(['+', '-', '\u{2212}'])).count();
        if numbers[c] && signed >= 2 && body(c).all(|t| plain(t).starts_with(['+', '-', '\u{2212}']) || value(t) == Some(0.0)) {
            let v: Vec<f64> = body(c).filter_map(value).collect();
            w.bars[c] = Some((v.iter().fold(0.0, |a: f64, v| a.max(v.abs())), v.iter().any(|v| *v < 0.0), v.iter().any(|v| *v > 0.0)));
        }
    }
    w.own_column = (1..m).find(|c| w.bars[*c].is_none() && is_own(&rows[0][*c]));
    // Which numbers are of one kind: those of a row, or those of a column? The ones that lie closer together.
    let columns: Vec<usize> = (1..m).filter(|c| numbers[*c] && w.bars[*c].is_none()).collect();
    let spread = |v: &[f64]| if v.len() < 2 { None } else { let (a, b) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |s, x| (s.0.min(*x), s.1.max(*x))); Some((b - a) / v.iter().map(|x| x.abs()).sum::<f64>().max(1e-9) * v.len() as f64) };
    let mean = |v: Vec<f64>| if v.is_empty() { f64::INFINITY } else { v.iter().sum::<f64>() / v.len() as f64 };
    let down = mean(columns.iter().filter_map(|c| spread(&(1..n).filter_map(|r| value(&rows[r][*c])).collect::<Vec<_>>())).collect());
    let across = mean((1..n).filter_map(|r| spread(&columns.iter().filter_map(|c| value(&rows[r][*c])).collect::<Vec<_>>())).collect());
    let whole = aim(name);
    let mut mark = |cells: Vec<(usize, usize)>, way: i32| {
        let all: Vec<((usize, usize), f64)> = cells.into_iter().filter_map(|(r, c)| Some(((r, c), value(&rows[r][c]).filter(|_| !is_quiet(&rows[r][c]))?))).collect();
        if way == 0 || all.len() < 2 {
            return;
        }
        let top = all.iter().map(|a| a.1 * way as f64).fold(f64::NEG_INFINITY, f64::max);
        all.iter().filter(|a| (a.1 * way as f64 - top).abs() < 1e-9).for_each(|((r, c), _)| w.best[*r][*c] = true);
    };
    if across * 2.0 < down && columns.len() > 1 {
        (1..n).for_each(|r| mark(columns.iter().map(|c| (r, *c)).collect(), whole));
    } else {
        for c in &columns {
            let own = aim(&rows[0][*c]);
            mark((1..n).map(|r| (r, *c)).collect(), if own != 0 { own } else { whole });
        }
    }
    let letters: Vec<usize> = (1..m).flat_map(|c| body(c).map(|t| plain(t).chars().count()).collect::<Vec<_>>()).collect();
    w.tiles = m > 3 && n > 2 && numbers[1..].iter().all(|n| !n) && !w.right[1..].iter().any(|r| *r) && !letters.is_empty() && letters.iter().sum::<usize>() <= letters.len() * 26 && rows[0][1..].iter().all(|h| !plain(h).is_empty()) && !rows.iter().flatten().any(|c| side(c) == Some(Side::Right));
    w
}

/// What a number counts, by a word near it.
const UNITS: &[(&str, &[&str])] = &[
    ("money", &["euro", "euros", "eur", "dollar", "dollars", "usd", "pound", "pounds", "francs", "price", "prices", "cost", "costs", "rent", "salary", "revenue", "budget", "$", "\u{20ac}", "\u{a3}", "thousand", "thousands", "million", "millions"]),
    ("time", &["years", "year", "months", "month", "weeks", "week", "days", "day", "hours", "hour", "h", "minutes", "min", "seconds", "sec", "s", "ms", "lasts", "duration", "latency", "yrs"]),
    ("weight", &["kg", "g", "tons", "kilos", "kilo", "pounds of", "weight"]),
    ("way", &["km", "m", "cm", "mm", "miles", "metres", "meters", "distance"]),
    ("size", &["gb", "mb", "kb", "tb", "bytes"]),
    ("part", &["%", "percent", "share"]),
    ("score", &["db", "points", "score", "stars", "psnr", "fps"]),
];
fn unit(words: &str) -> Option<&'static str> {
    let low = words.to_lowercase();
    let all: Vec<&str> = low.split(|c: char| c.is_whitespace() || "(),:;/".contains(c)).filter(|w| !w.is_empty()).collect();
    // The last one is what it is said in: `Costs in thousands`, `Price per day` is money all the same.
    let mut found = all.iter().enumerate().filter(|(k, _)| *k == 0 || !matches!(all[k - 1], "per" | "this" | "last" | "next" | "a" | "each" | "every")).filter_map(|(_, w)| UNITS.iter().find(|u| u.1.contains(w)).map(|u| u.0));
    let first = found.next();
    found.last().or(first)
}
/// What the two columns of a comparison count, if that is not the same.
pub fn apart(c: &crate::chart::Chart) -> Option<(String, String)> {
    let [a, b] = c.series.get(..2)? else { return None };
    let of = |k: usize, name: &str| {
        let cells: Vec<Option<&'static str>> = c.rows.iter().filter(|r| r.values[k].is_some()).map(|r| unit(&r.said[k].trim_start_matches(|c: char| c.is_ascii_digit() || " .,+-~<>".contains(c)).replace(['$', '\u{20ac}', '\u{a3}'], " $ "))).collect();
        cells.first().copied().flatten().filter(|u| cells.iter().all(|c| *c == Some(u))).or_else(|| unit(name))
    };
    // What is said about all of it counts for a column that says nothing itself.
    let whole = unit(&c.name);
    let (ua, ub) = (of(0, &a.name), of(1, &b.name));
    let (x, y) = (ua.or(whole)?, ub.or(whole)?);
    (x != y && (ua.is_some() || ub.is_some())).then(|| (format!("{}: {x}", a.name), format!("{}: {y}", b.name)))
}

/// `3 encoders 1.6 M`: the amount at the end stands out.
pub fn with_amount(cell: &str) -> String {
    let words: Vec<&str> = cell.split(' ').collect();
    let begins = |w: &str| w.starts_with(|c: char| c.is_ascii_digit());
    let unit = |w: &str| w.chars().count() <= 4 && w.chars().all(|c| c.is_alphabetic() || c == '%');
    let n = words.len();
    if cell.contains(['*', '`', '[', '\n']) || n < 2 {
        return cell.into();
    }
    let from = if begins(words[n - 1]) { n - 1 } else if n > 2 && begins(words[n - 2]) && unit(words[n - 1]) { n - 2 } else { return cell.into() };
    // `down to 1/16` is a place and no amount.
    if from == 0 || words[from].contains('/') || matches!(words[from - 1], "to" | "of" | "up" | "from" | "at" | "in") {
        return cell.into();
    }
    format!("{} **{}**", words[..from].join(" "), words[from..].join(" "))
}
