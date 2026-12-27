//! Charts as the real ones of Office, with their numbers in a workbook one can open and change. What Office has no chart for,
//! one large number, is drawn. A waterfall is made of stacked columns with an invisible foot, as every Office knows those.

use super::excel::{Cell, column};
use super::{XML, esc, hex};
use crate::chart::{Chart, Read, Row, is, number, read};
use crate::model::{Item, Style};
use crate::plot::MOST;
use crate::table::{self, tint};
use std::fmt::Write;

pub const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

/// A row of numbers in a chart, as a column of its sheet.
struct Series {
    column: usize,
    name: String,
    /// The colour of all of it, and of single points that have another one.
    ink: String,
    points: Vec<(usize, String)>,
    values: Vec<Option<f64>>,
    code: String,
}
/// What is in the sheet, and which of its columns the chart shows. The first row is the head, the first column has the names.
pub struct Data {
    pub rows: Vec<Vec<Cell>>,
    names: Vec<String>,
    series: Vec<Series>,
    chart: Chart,
}
pub struct Dress<'a> {
    pub sheet: &'a str,
    /// The size of letters, in hundredths of a point.
    pub letters: i64,
    /// Whether the name stands in the chart, or above it already.
    pub title: bool,
    /// The link to the workbook, if the chart is not in one itself.
    pub book: Option<&'a str>,
}

/// How Excel has to show a number so that it looks as it was written. A hundredth is a hundredth there.
fn shown(r: &Read) -> (f64, String) {
    let quoted = |t: &str| if t.is_empty() { String::new() } else { format!("\"{}\"", t.replace('"', "")) };
    let percent = r.tail.trim_start().starts_with('%');
    let (commas, word) = match r.times {
        1e3 => (",", "k"),
        1e6 => (",,", "M"),
        1e9 => (",,,", "bn"),
        _ => ("", ""),
    };
    if r.lead.is_empty() && r.tail.is_empty() && r.group.is_none() && r.decimals == 0 && commas.is_empty() {
        return (r.v, "General".into());
    }
    let point = if r.decimals > 0 { format!(".{}", "0".repeat(r.decimals.min(9))) } else { String::new() };
    let tail = if percent { "%".to_string() } else { quoted(&format!("{word}{}", r.tail)) };
    (if percent { r.v / 100.0 } else { r.v }, format!("{}{}{point}{commas}{tail}", quoted(&r.lead), if r.group.is_some() { "#,##0" } else { "0" }))
}

/// The numbers of a chart. Nothing for what is no chart, or has none.
pub fn data(item: &Item) -> Option<Data> {
    if !is(item) {
        return None;
    }
    let c = read(item);
    if c.series.is_empty() || c.rows.iter().all(|r| r.values.iter().all(Option::is_none)) {
        return None;
    }
    let all = table::read(&item.text).1;
    let comma = c.format.comma;
    let words = |t: &str| {
        let t = super::outline::plain(&super::outline::line(tint(t).0));
        if t.is_empty() { Cell::None } else { Cell::Words(t) }
    };
    let mut head: Vec<Cell> = if c.head { all[0].iter().map(|t| words(t)).collect() } else { vec![Cell::None; all[0].len()] };
    for s in &c.series {
        if matches!(head[s.column], Cell::None) {
            head[s.column] = Cell::Words(if c.series.len() > 1 { format!("Series {}", s.column) } else if c.name.is_empty() { "Value".into() } else { c.name.clone() });
        }
    }
    let mut rows = vec![head];
    // Rows without anything in them are no rows, and what is left out of the chart, such as a sum, stands at the end.
    for (n, r) in all[usize::from(c.head)..].iter().filter(|r| r.iter().any(|t| !t.is_empty())).enumerate() {
        let mine = c.rows.get(n);
        rows.push(r.iter().enumerate().map(|(k, t)| match (c.series.iter().position(|s| s.column == k), number(tint(t).0, comma)) {
            (Some(s), Some(mut read)) => {
                // A step that is written without its sign gets it.
                read.v = mine.and_then(|m| m.values[s]).unwrap_or(read.v);
                let (v, code) = shown(&read);
                Cell::Number(v, code)
            }
            // A column that became the goal.
            (None, Some(read)) if k > 0 => {
                let (v, code) = shown(&read);
                Cell::Number(v, code)
            }
            (None, _) if k == 0 => words(mine.map_or(t.trim_start_matches("= "), |m| &m.name)),
            _ => words(t),
        }).collect());
    }
    let names: Vec<String> = c.rows.iter().map(|r| r.name.clone()).collect();
    let share = |v: Option<f64>, k: usize| v.map(|v| if c.rows.iter().any(|r| r.said[k].ends_with('%')) { v / 100.0 } else { v });
    let mut series: Vec<Series> = c.series.iter().enumerate().map(|(k, s)| Series {
        column: s.column,
        name: if let Cell::Words(t) = &rows[0][s.column] { t.clone() } else { String::new() },
        ink: base(&c, k),
        points: vec![],
        values: c.rows.iter().map(|r| share(r.values[k], k)).collect(),
        code: rows[1..].iter().find_map(|r| if let Cell::Number(_, f) = &r[s.column] { Some(f.clone()) } else { None }).unwrap_or("General".into()),
    }).collect();
    for (k, s) in series.iter_mut().enumerate() {
        s.points = c.rows.iter().enumerate().filter_map(|(n, r)| Some((n, own(&c, r, k, n)?))).filter(|p| p.1 != s.ink).collect();
    }
    let mut d = Data { rows, names, series, chart: c };
    if d.chart.kind == Style::Waterfall {
        d.steps();
    }
    if let Some((at, name)) = d.chart.goal.clone().filter(|_| matches!(d.chart.kind, Style::Columns | Style::Stacked | Style::Line | Style::Waterfall)) {
        let (count, column, code) = (d.names.len(), d.rows[0].len(), d.series[0].code.clone());
        let at = if code.ends_with('%') { at / 100.0 } else { at };
        d.put(&name, |_| Cell::Number(at, code.clone()));
        d.series.push(Series { column, name, ink: "soft".into(), points: vec![], values: vec![Some(at); count], code });
    }
    Some(d)
}
/// The colour of a series.
fn base(c: &Chart, k: usize) -> String {
    let own = c.series[k].tint.clone().filter(|t| t != "aim");
    own.unwrap_or_else(|| if c.series.len() > 1 { if k < MOST { format!("s{k}") } else { "rest".into() } } else { "one".into() })
}
/// The colour of a point, if it has one of its own.
fn own(c: &Chart, r: &Row, k: usize, n: usize) -> Option<String> {
    let many = c.series.len() > 1 && c.kind != Style::Dots;
    let own = r.tints[k].clone().or(r.tint.clone().filter(|_| !many)).filter(|t| t != "aim");
    let parts = matches!(c.kind, Style::Ring | Style::Share);
    own.or_else(|| if parts { Some(if n < MOST && (!c.aimed() || r.aim()) { format!("s{n}") } else { "rest".into() }) } else { (!many && c.aimed() && !r.aim()).then(|| "rest".into()) })
}

impl Data {
    /// One more column that the sheet works out.
    fn put(&mut self, name: &str, cell: impl Fn(usize) -> Cell) {
        self.rows[0].push(Cell::Words(name.into()));
        for n in 1..self.rows.len() {
            self.rows[n].push(if n <= self.names.len() { cell(n - 1) } else { Cell::None });
        }
    }
    /// Steps as stacked columns: an invisible foot, and on it a sum, a way up or a way down. What lies below zero needs series
    /// of its own. All of them follow from the numbers, so changing one of those moves the rest.
    fn steps(&mut self) {
        let (own, code) = (self.series[0].column, self.series[0].code.clone());
        let b = column(own);
        let mut now = 0.0;
        let levels: Vec<(f64, f64, bool)> = self.chart.rows.iter().zip(&self.series[0].values).map(|(r, v)| {
            let v = v.unwrap_or(0.0);
            let from = if r.total { 0.0 } else { now };
            now = from + v;
            (from, now, r.total)
        }).collect();
        // A sum that White worked out is one the sheet works out.
        let c = column(self.rows[0].len());
        for n in 1..=self.names.len() {
            if levels[n - 1].2 && !matches!(self.rows[n][own], Cell::Number(..)) {
                self.rows[n][own] = Cell::Sum(format!("{c}{n}"), levels[n - 1].1, code.clone());
            }
        }
        let at = |n: usize| (format!("{c}{}", n + 1), format!("{c}{}", n + 2), format!("{b}{}", n + 2));
        self.put("Level", |n| { let (was, _, v) = at(n); Cell::Sum(if levels[n].2 { v } else { format!("{was}+{v}") }, levels[n].1, code.clone()) });
        let below = levels.iter().any(|l| l.0 < 0.0 || l.1 < 0.0);
        type Of = fn(f64, f64) -> f64;
        let up: Of = |a, b| if b >= a { b.max(0.0) - a.max(0.0) } else { 0.0 };
        let down: Of = |a, b| if b < a { a.max(0.0) - b.max(0.0) } else { 0.0 };
        let low_up: Of = |a, b| if b >= a { a.min(0.0) - b.min(0.0) } else { 0.0 };
        let low_down: Of = |a, b| if b < a { b.min(0.0) - a.min(0.0) } else { 0.0 };
        let foot: Of = |a, b| a.min(b).max(0.0) + a.max(b).min(0.0);
        let mut parts: Vec<(&str, &str, Of, &str)> = vec![
            ("Foot", "", foot, "MAX(0,MIN(@,#))+MIN(0,MAX(@,#))"),
            ("Sum", "one", |_, b| b, ""),
            ("Up", "up", up, "IF($>=0,MAX(0,#)-MAX(0,@),0)"),
            ("Down", "down", down, "IF($<0,MAX(0,@)-MAX(0,#),0)"),
        ];
        if below {
            parts.extend([("Up below zero", "up", low_up, "IF($>=0,MIN(0,@)-MIN(0,#),0)"), ("Down below zero", "down", low_down, "IF($<0,MIN(0,#)-MIN(0,@),0)")] as [(&str, &str, Of, &str); 2]);
        }
        let mut series = vec![];
        for (name, ink, of, how) in parts {
            let place = self.rows[0].len();
            // A sum stands on the ground, and only it is in the column of sums. Zeros and no gaps, over which some programs trip.
            let there = |n: usize| (name == "Sum") == levels[n].2;
            self.put(name, |n| {
                let (was, is, v) = at(n);
                if !there(n) { Cell::Number(0.0, code.clone()) } else if name == "Sum" { Cell::Sum(v, levels[n].1, code.clone()) } else { Cell::Sum(how.replace('@', &was).replace('#', &is).replace('$', &v), of(levels[n].0, levels[n].1), code.clone()) }
            });
            let points = self.chart.rows.iter().enumerate().filter(|(n, _)| there(*n) && !ink.is_empty()).filter_map(|(n, r)| Some((n, r.tints[0].clone().or(r.tint.clone()).filter(|t| t != "aim")?))).collect();
            series.push(Series { column: place, name: name.into(), ink: ink.into(), points, values: (0..levels.len()).map(|n| Some(if there(n) { of(levels[n].0, levels[n].1) } else { 0.0 })).collect(), code: code.clone() });
        }
        // Where the number of each step stands, over it.
        let place = self.rows[0].len();
        self.put("Top", |n| { let (was, is, _) = at(n); if levels[n].2 { Cell::Sum(format!("MAX(0,{is})"), levels[n].1.max(0.0), code.clone()) } else { Cell::Sum(format!("MAX(0,{was},{is})"), levels[n].0.max(levels[n].1).max(0.0), code.clone()) } });
        series.push(Series { column: place, name: "Top".into(), ink: String::new(), points: vec![], values: levels.iter().map(|l| Some(if l.2 { l.1 } else { l.0.max(l.1) }.max(0.0))).collect(), code });
        self.series = series;
    }
}

fn color(ink: &str, item: &Item) -> String {
    let paint = crate::paint::paper();
    let c = if ink == "one" && item.color != "ink" { paint.stroke(&item.color) } else { paint.chart_ink(ink) };
    format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex(&c))
}

/// The chart as Office keeps it.
pub fn xml(item: &Item, dress: &Dress) -> Option<String> {
    if !real(item) {
        return None;
    }
    let d = data(item)?;
    let c = &d.chart;
    let paint = crate::paint::paper();
    let (text, soft) = (hex(&paint.text).to_string(), hex(&paint.second).to_string());
    let letters = |size: f64, color: &str, bold: bool| format!("<a:defRPr sz=\"{}\" b=\"{}\"><a:solidFill><a:srgbClr val=\"{color}\"/></a:solidFill><a:latin typeface=\"Calibri\"/></a:defRPr>", ((dress.letters as f64 * size / 100.0).round() as i64 * 100).clamp(100, 40_000), u8::from(bold));
    let txt = |size: f64, color: &str, bold: bool| format!("<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr>{}</a:pPr><a:endParaRPr lang=\"en\"/></a:p></c:txPr>", letters(size, color, bold));
    let plain_letters = |size: f64, color: &str, bold: bool| letters(size, color, bold).replace("defRPr", "rPr").replacen("<a:rPr ", "<a:rPr lang=\"en\" ", 1);
    let rich = |words: &str, size: f64, color: &str, bold: bool| format!("<c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr>{0}</a:pPr><a:r>{1}<a:t>{2}</a:t></a:r></a:p></c:rich></c:tx>", letters(size, color, bold), plain_letters(size, color, bold), esc(words));
    let count = d.names.len();
    let sheet = format!("'{}'", dress.sheet.replace('\'', "''"));
    let range = |k: usize, one: bool| esc(&if one { format!("{sheet}!${}$1", column(k)) } else { format!("{sheet}!${0}$2:${0}${1}", column(k), count + 1) });
    let names = |tag: &str| {
        let list: String = d.names.iter().enumerate().filter(|(_, t)| !t.is_empty()).map(|(n, t)| format!("<c:pt idx=\"{n}\"><c:v>{}</c:v></c:pt>", esc(t))).collect();
        format!("<c:{tag}><c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val=\"{count}\"/>{list}</c:strCache></c:strRef></c:{tag}>", range(0, false))
    };
    let values = |tag: &str, s: &Series| {
        let list: String = s.values.iter().enumerate().filter_map(|(n, v)| Some(format!("<c:pt idx=\"{n}\"><c:v>{}</c:v></c:pt>", (*v)?))).collect();
        format!("<c:{tag}><c:numRef><c:f>{}</c:f><c:numCache><c:formatCode>{}</c:formatCode><c:ptCount val=\"{count}\"/>{list}</c:numCache></c:numRef></c:{tag}>", range(s.column, false), esc(&s.code))
    };
    let title_of = |s: &Series| format!("<c:tx><c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val=\"1\"/><c:pt idx=\"0\"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>", range(s.column, true), esc(&s.name));
    let fill = |ink: &str| if ink.is_empty() { "<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>".to_string() } else { format!("<c:spPr>{}<a:ln><a:noFill/></a:ln></c:spPr>", color(ink, item)) };
    let line = |ink: &str, w: i64, dash: bool| format!("<c:spPr><a:ln w=\"{w}\" cap=\"rnd\">{}{}<a:round/></a:ln></c:spPr>", color(ink, item), if dash { "<a:prstDash val=\"dash\"/>" } else { "" });
    let dot = |ink: &str| format!("<c:marker><c:symbol val=\"circle\"/><c:size val=\"8\"/><c:spPr>{}<a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill></a:ln></c:spPr></c:marker>", color(ink, item));
    const NO_DOT: &str = "<c:marker><c:symbol val=\"none\"/></c:marker>";
    let show = |value: bool, name: bool, percent: bool| format!("<c:showLegendKey val=\"0\"/><c:showVal val=\"{}\"/><c:showCatName val=\"0\"/><c:showSerName val=\"{}\"/><c:showPercent val=\"{}\"/><c:showBubbleSize val=\"0\"/>", u8::from(value), u8::from(name), u8::from(percent));
    let label = |code: &str, place: &str, how: &str, color: &str| format!("<c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{}{}{how}", esc(code), txt(1.0, color, true), if place.is_empty() { String::new() } else { format!("<c:dLblPos val=\"{place}\"/>") });
    let nothing = format!("<c:dLbls>{}</c:dLbls>", show(false, false, false));

    let many = c.series.len() > 1;
    let lying = c.kind == Style::Bars;
    let goes = d.series.iter().position(|s| s.ink == "soft");
    let goal = goes.and_then(|k| d.series[k].values[0]).unwrap_or(f64::NEG_INFINITY);
    let own: &[Series] = &d.series[..goes.unwrap_or(d.series.len()) - usize::from(c.kind == Style::Waterfall)];
    // Numbers stand on the marks where there are few of them. Then no axis is needed.
    let told = matches!(c.kind, Style::Waterfall | Style::Bars) && count * own.len().min(c.series.len()) <= 24 || c.kind == Style::Columns && !many && count <= 12;
    let head = |k: usize, s: &Series| format!("<c:idx val=\"{k}\"/><c:order val=\"{k}\"/>{}", title_of(s));
    let points = |s: &Series, what: &dyn Fn(&str) -> String| s.points.iter().map(|(n, ink)| format!("<c:dPt><c:idx val=\"{n}\"/>{}</c:dPt>", what(ink))).collect::<String>();

    // Whether a number stands in its column, as the goal would go through it above.
    let stands = |v: f64, top: f64| goal > v && goal < v + top * 0.13 && v > top * 0.2;

    let mut plot = String::new();
    let mut axes = true;
    match c.kind {
        Style::Line => {
            plot.push_str("<c:lineChart><c:grouping val=\"standard\"/><c:varyColors val=\"0\"/>");
            // A number stands over the end of its line, unless another one ends there.
            let all = || own.iter().flat_map(|s| s.values.iter().flatten().copied());
            let room = (all().fold(goal, f64::max) - all().fold(0.0, f64::min)) * 0.09;
            let mut ends: Vec<f64> = vec![];
            for (k, s) in own.iter().enumerate() {
                // The last number stands at the end of its line, as on the board.
                let last = s.values.iter().rposition(Option::is_some).unwrap_or(0);
                let end = s.values[last].unwrap_or(0.0);
                let above = |s: &Series| s.values.iter().rev().flatten().next().is_some_and(|v| *v > end && *v < end + room);
                let free = ends.iter().all(|e| (e - end).abs() >= room) && !own.iter().any(above);
                ends.extend(free.then_some(end));
                // One number between two gaps is no line, so it is a dot.
                let there = |n: usize| s.values.get(n).is_some_and(Option::is_some);
                let alone: String = (0..count).filter(|n| (there(*n) && (*n == 0 || !there(n - 1)) && !there(n + 1)) || *n == last).map(|n| format!("<c:dPt><c:idx val=\"{n}\"/>{}<c:bubble3D val=\"0\"/>{}</c:dPt>", dot(&s.ink), line(&s.ink, 28_575, false))).collect();
                let number = if free { format!("<c:dLbl><c:idx val=\"{last}\"/>{}</c:dLbl>", label(&s.code, "t", &show(true, false, false), &text)) } else { String::new() };
                let _ = write!(plot, "<c:ser>{}{}{NO_DOT}{alone}<c:dLbls>{number}{}</c:dLbls>{}{}<c:smooth val=\"0\"/></c:ser>", head(k, s), line(&s.ink, 28_575, false), show(false, false, false), names("cat"), values("val", s));
            }
            plot.push_str("<c:marker val=\"1\"/><c:axId val=\"1\"/><c:axId val=\"2\"/></c:lineChart>");
        }
        Style::Ring => {
            axes = false;
            let s = &own[0];
            let edge = |ink: &str| format!("<c:bubble3D val=\"0\"/><c:spPr>{}<a:ln w=\"25400\"><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill></a:ln></c:spPr>", color(ink, item));
            // Small parts have no room for their share, and the others have it in letters one can read on their colour.
            let sum: f64 = s.values.iter().flatten().sum();
            let shares: String = s.values.iter().enumerate().map(|(n, v)| if v.unwrap_or(0.0) < sum * 0.05 { format!("<c:dLbl><c:idx val=\"{n}\"/><c:delete val=\"1\"/></c:dLbl>") } else {
                let on = paint.chart_ink(&format!("on {}", s.points.iter().find(|p| p.0 == n).map_or(&s.ink, |p| &p.1)));
                format!("<c:dLbl><c:idx val=\"{n}\"/><c:numFmt formatCode=\"0%\" sourceLinked=\"0\"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{}{}</c:dLbl>", txt(0.9, hex(&on), true), show(false, false, true))
            }).collect();
            let _ = write!(plot, "<c:doughnutChart><c:varyColors val=\"1\"/><c:ser>{}{}<c:dLbls>{shares}<c:numFmt formatCode=\"0%\" sourceLinked=\"0\"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{}{}<c:showLeaderLines val=\"0\"/></c:dLbls>{}{}</c:ser><c:firstSliceAng val=\"0\"/><c:holeSize val=\"62\"/></c:doughnutChart>", head(0, s), points(s, &edge), txt(0.9, "FFFFFF", true), show(false, false, true), names("cat"), values("val", s));
        }
        Style::Dots => {
            plot.push_str("<c:scatterChart><c:scatterStyle val=\"lineMarker\"/><c:varyColors val=\"0\"/>");
            // Names that have room on the board have it here, on the same side of their dots.
            let p = crate::plot::plan(item);
            let side = |n: usize, k: usize| {
                let m = p.marks.iter().find(|m| m.what == "dot" && m.row == n as i32 && m.series == k as i32)?;
                let near = |l: &&crate::plot::Label| (l.y - m.at[1]).abs() + (l.x - m.at[0]).abs();
                let l = p.labels.iter().filter(|l| l.text == d.names[n]).min_by(|a, b| near(a).total_cmp(&near(b)))?;
                Some(if (l.y - m.at[1]).abs() > m.at[2] + l.size * 0.5 { if l.y < m.at[1] { "t" } else { "b" } } else if l.x < m.at[0] { "l" } else { "r" })
            };
            for (k, s) in own.iter().enumerate().skip(1) {
                let named: String = d.names.iter().enumerate().filter_map(|(n, t)| Some((n, t, side(n, k)?))).map(|(n, t, side)| format!("<c:dLbl><c:idx val=\"{n}\"/>{}<c:dLblPos val=\"{side}\"/>{}</c:dLbl>", rich(t, 1.0, &text, false), show(true, false, false))).collect();
                let _ = write!(plot, "<c:ser>{}<c:spPr><a:ln w=\"19050\"><a:noFill/></a:ln></c:spPr>{}{}<c:dLbls>{named}{}</c:dLbls>{}{}<c:smooth val=\"0\"/></c:ser>", head(k - 1, s), dot(&if many && c.series.len() == 2 { "one".to_string() } else { s.ink.clone() }), points(s, &|ink| dot(ink) + "<c:bubble3D val=\"0\"/>"), show(false, false, false), values("xVal", &own[0]), values("yVal", s));
            }
            plot.push_str("<c:axId val=\"1\"/><c:axId val=\"2\"/></c:scatterChart>");
        }
        Style::Share => {
            // Each part is a series of its own, and together they fill the bar.
            axes = false;
            let s = &own[0];
            let sum: f64 = s.values.iter().flatten().sum();
            plot.push_str("<c:barChart><c:barDir val=\"bar\"/><c:grouping val=\"percentStacked\"/><c:varyColors val=\"0\"/>");
            for (n, name) in d.names.iter().enumerate() {
                let Some(v) = s.values[n] else { continue };
                let (at, ink) = (n + 2, s.points.iter().find(|p| p.0 == n).map_or(s.ink.as_str(), |p| &p.1));
                let on = hex(&paint.chart_ink(&format!("on {ink}"))).to_string();
                // In a small part there is no room for a number.
                let long = c.rows[n].said[0].chars().count() as f64 * 0.02 + 0.015;
                let number = if v < sum * long { show(false, false, false) } else { label(&s.code, "ctr", &show(true, false, false), &on) };
                let cell = |k: usize| esc(&format!("{sheet}!${}${at}", column(k)));
                let _ = write!(plot, "<c:ser><c:idx val=\"{n}\"/><c:order val=\"{n}\"/><c:tx><c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val=\"1\"/><c:pt idx=\"0\"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:spPr>{}<a:ln w=\"19050\"><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill></a:ln></c:spPr><c:invertIfNegative val=\"0\"/><c:dLbls>{}</c:dLbls><c:val><c:numRef><c:f>{}</c:f><c:numCache><c:formatCode>{}</c:formatCode><c:ptCount val=\"1\"/><c:pt idx=\"0\"><c:v>{v}</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser>", cell(0), esc(name), color(ink, item), number, cell(s.column), esc(&s.code));
            }
            let _ = write!(plot, "<c:gapWidth val=\"60\"/><c:overlap val=\"100\"/><c:axId val=\"1\"/><c:axId val=\"2\"/></c:barChart><c:catAx><c:axId val=\"1\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"1\"/><c:axPos val=\"l\"/><c:crossAx val=\"2\"/></c:catAx><c:valAx><c:axId val=\"2\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"1\"/><c:axPos val=\"b\"/><c:crossAx val=\"1\"/></c:valAx>");
        }
        _ => {
            let stacked = matches!(c.kind, Style::Stacked | Style::Waterfall);
            let _ = write!(plot, "<c:barChart><c:barDir val=\"{}\"/><c:grouping val=\"{}\"/><c:varyColors val=\"0\"/>", if lying { "bar" } else { "col" }, if stacked { "stacked" } else { "clustered" });
            for (k, s) in own.iter().enumerate() {
                let labels = match s.name.as_str() {
                    _ if !told || c.kind == Style::Waterfall => nothing.clone(),
                    _ => {
                        // Where the goal would go through a number, that one stands in its column.
                        let top = s.values.iter().flatten().fold(goal, |a, b| a.max(*b));
                        let on = |n: usize| hex(&paint.chart_ink(&format!("on {}", s.points.iter().find(|p| p.0 == n).map_or(&s.ink, |p| &p.1)))).to_string();
                        let inside: String = s.values.iter().enumerate().filter(|(_, v)| v.is_some_and(|v| stands(v, top))).map(|(n, _)| format!("<c:dLbl><c:idx val=\"{n}\"/>{}</c:dLbl>", label(&s.code, "inEnd", &show(true, false, false), &on(n)))).collect();
                        format!("<c:dLbls>{inside}{}</c:dLbls>", label(&s.code, "outEnd", &show(true, false, false), &text))
                    }
                };
                let _ = write!(plot, "<c:ser>{}{}<c:invertIfNegative val=\"0\"/>{}{labels}{}{}</c:ser>", head(k, s), fill(&s.ink), points(s, &|ink| format!("<c:invertIfNegative val=\"0\"/><c:bubble3D val=\"0\"/>{}", fill(ink))), names("cat"), values("val", s));
            }
            let gap = match c.kind { Style::Waterfall => 45, Style::Stacked => 130, Style::Bars if !many => 64, _ if many => 80, _ => 130 };
            let _ = write!(plot, "<c:gapWidth val=\"{gap}\"/><c:overlap val=\"{}\"/><c:axId val=\"1\"/><c:axId val=\"2\"/></c:barChart>", if stacked { 100 } else { -4 });
        }
    }
    if c.kind == Style::Waterfall {
        // The numbers hang on a line nobody sees, each over its step: in a step itself a small one would be cut. They are the
        // cells of the sheet, for every Office since 2013, and words for all others.
        let (k, s, column) = (own.len(), &d.series[own.len()], column(c.series[0].column));
        const MORE: &str = "xmlns:c15=\"http://schemas.microsoft.com/office/drawing/2012/chart\"";
        let said = || c.rows.iter().enumerate().filter(|(_, r)| r.values[0].is_some());
        let labels: String = said().map(|(n, r)| format!("<c:dLbl><c:idx val=\"{n}\"/><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr>{0}</a:pPr><a:fld id=\"{{5B1C0D3E-7A42-4F0B-9C11-{1:012X}}}\" type=\"CELLRANGE\">{2}<a:t>{3}</a:t></a:fld></a:p></c:rich></c:tx><c:dLblPos val=\"t\"/>{4}<c:extLst><c:ext uri=\"{{CE6537A1-D6FC-4f65-9D91-7224C49458BB}}\" {MORE}><c15:showDataLabelsRange val=\"1\"/></c:ext></c:extLst></c:dLbl>", letters(1.0, &text, true), n + 1, plain_letters(1.0, &text, true), esc(&r.said[0]), show(false, false, false))).collect();
        let cells: String = said().map(|(n, r)| format!("<c:pt idx=\"{n}\"><c:v>{}</c:v></c:pt>", esc(&r.said[0]))).collect();
        let range = esc(&format!("{sheet}!${column}$2:${column}${}", count + 1));
        let _ = write!(plot, "<c:lineChart><c:grouping val=\"standard\"/><c:varyColors val=\"0\"/><c:ser>{}<c:spPr><a:ln w=\"9525\"><a:noFill/></a:ln></c:spPr>{NO_DOT}<c:dLbls>{labels}{}<c:extLst><c:ext uri=\"{{CE6537A1-D6FC-4f65-9D91-7224C49458BB}}\" {MORE}><c15:showDataLabelsRange val=\"1\"/></c:ext></c:extLst></c:dLbls>{}{}<c:smooth val=\"0\"/><c:extLst><c:ext uri=\"{{02D57815-91ED-43cb-92C2-25804820EDAC}}\" {MORE}><c15:datalabelsRange><c15:f>{range}</c15:f><c15:dlblRangeCache><c:ptCount val=\"{count}\"/>{cells}</c15:dlblRangeCache></c15:datalabelsRange></c:ext></c:extLst></c:ser><c:marker val=\"1\"/><c:axId val=\"1\"/><c:axId val=\"2\"/></c:lineChart>", head(k, s), show(false, false, false), names("cat"), values("val", s));
    }
    let free = goes.and_then(|_| {
        let marks = &d.series[..own.len() + usize::from(c.kind == Style::Waterfall)];
        let top = |n: usize| if c.kind == Style::Stacked { marks.iter().filter_map(|s| s.values[n]).filter(|v| *v > 0.0).sum() } else { marks.iter().filter_map(|s| s.values[n]).fold(f64::NEG_INFINITY, f64::max) };
        let most = (0..count).map(top).fold(goal, f64::max);
        // Clear of a mark and of the number on it.
        (0..count).find(|n| top(*n) < goal - most * if told && !stands(top(*n), most) { 0.13 } else { 0.0 } || c.kind == Style::Line && top(*n) > goal + most * 0.2)
    });
    if let Some(s) = goes.map(|k| &d.series[k]) {
        let name = free.map_or(String::new(), |n| format!("<c:dLbl><c:idx val=\"{n}\"/>{}</c:dLbl>", label("General", "t", &show(false, true, false), &text)));
        // A line across, with its name where nothing else reaches it, or else in the title.
        let k = goes.unwrap_or(0);
        let _ = write!(plot, "<c:lineChart><c:grouping val=\"standard\"/><c:varyColors val=\"0\"/><c:ser>{}{}{NO_DOT}<c:dLbls>{name}{}</c:dLbls>{}{}<c:smooth val=\"0\"/></c:ser><c:marker val=\"1\"/><c:axId val=\"1\"/><c:axId val=\"2\"/></c:lineChart>", head(k, s), line("soft", 19_050, true), show(false, false, false), names("cat"), values("val", s));
    }
    if axes {
        let quiet = format!("<c:spPr><a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"C2C8E8\"/></a:solidFill></a:ln></c:spPr>{}", txt(0.93, &soft, false));
        let grid = "<c:majorGridlines><c:spPr><a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"DFE2F3\"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>";
        let named = |k: usize| if c.kind == Style::Dots && !c.series[k].name.is_empty() && c.series.len() == 2 { format!("<c:title>{}<c:overlay val=\"0\"/></c:title>", rich(&c.series[k].name, 0.93, &text, false)) } else { String::new() };
        let first = own.first().map_or("General", |s| &s.code);
        // Dots begin at zero where they do on the board.
        let from = |k: usize| {
            let v = || own.iter().enumerate().filter(move |(n, _)| (*n == 0) == (k == 0)).flat_map(|(_, s)| s.values.iter().flatten().copied());
            let (min, max) = (v().fold(f64::INFINITY, f64::min), v().fold(f64::NEG_INFINITY, f64::max));
            if min >= 0.0 && !crate::plot::far(min, max) { "<c:min val=\"0\"/>" } else { "" }
        };
        // Points of the axis are round, whatever the numbers are like.
        let code = |c: &str| if c.chars().all(|c| matches!(c, '0' | '.')) { "General".to_string() } else { esc(c) };
        // Below zero the names stay at the edge.
        let ends = |pos: &str| format!("<c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"{pos}\"/>");
        // As many names as there is room for.
        let long = d.names.iter().map(|t| t.chars().count()).max().unwrap_or(1) as f64 * 7.0 + 14.0;
        let skip = if count > 12 { (count as f64 * if lying { 18.0 / item.h } else { long / item.w }).ceil() as usize } else { 1 };
        if c.kind == Style::Dots {
            let _ = write!(plot, "<c:valAx><c:axId val=\"1\"/><c:scaling><c:orientation val=\"minMax\"/>{}</c:scaling><c:delete val=\"0\"/><c:axPos val=\"b\"/>{}<c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/>{}{quiet}<c:crossAx val=\"2\"/><c:crosses val=\"autoZero\"/><c:crossBetween val=\"midCat\"/></c:valAx>", from(0), named(0), code(first), ends("low"));
        } else {
            let _ = write!(plot, "<c:catAx><c:axId val=\"1\"/><c:scaling><c:orientation val=\"{}\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"{}\"/><c:numFmt formatCode=\"General\" sourceLinked=\"0\"/>{}{quiet}<c:crossAx val=\"2\"/><c:crosses val=\"autoZero\"/><c:auto val=\"0\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/>{}<c:noMultiLvlLbl val=\"1\"/></c:catAx>", if lying { "maxMin" } else { "minMax" }, if lying { "l" } else { "b" }, ends("low"), if skip > 1 { format!("<c:tickLblSkip val=\"{skip}\"/>") } else { String::new() });
        }
        let _ = write!(plot, "<c:valAx><c:axId val=\"2\"/><c:scaling><c:orientation val=\"minMax\"/>{}</c:scaling><c:delete val=\"{}\"/><c:axPos val=\"{}\"/>{}{}<c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/>{}<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>{}<c:crossAx val=\"1\"/><c:crosses val=\"autoZero\"/><c:crossBetween val=\"{}\"/></c:valAx>", if c.kind == Style::Dots { from(1) } else { "" }, u8::from(told), if lying { "t" } else { "l" }, if told { "" } else { grid }, named(1), code(if c.kind == Style::Dots { own.get(1).map_or("General", |s| &s.code) } else { first }), ends("nextTo"), txt(0.93, &soft, false), if c.kind == Style::Dots { "midCat" } else { "between" });
    }
    let title = {
        // Lying bars and dots have no line for a goal, so it is said.
        let goal = c.goal.as_ref().filter(|_| free.is_none()).map_or(String::new(), |g| format!("{}{}", if c.name.is_empty() || !dress.title { "" } else { ", " }, if c.name.is_empty() || !dress.title { g.1.clone() } else { g.1.to_lowercase() }));
        let words = format!("{}{goal}", if dress.title { super::outline::plain(&super::outline::line(&c.name)) } else { String::new() });
        if words.is_empty() { "<c:autoTitleDeleted val=\"1\"/>".to_string() } else {
            format!("<c:title>{}<c:layout><c:manualLayout><c:xMode val=\"edge\"/><c:yMode val=\"edge\"/><c:x val=\"0\"/><c:y val=\"0\"/></c:manualLayout></c:layout><c:overlay val=\"0\"/></c:title><c:autoTitleDeleted val=\"0\"/>", rich(&words, 1.55, &text, true))
        }
    };
    let legend = if many && !matches!(c.kind, Style::Dots) || matches!(c.kind, Style::Ring | Style::Share) || c.kind == Style::Dots && c.series.len() > 2 {
        let gone = goes.map_or(String::new(), |_| format!("<c:legendEntry><c:idx val=\"{}\"/><c:delete val=\"1\"/></c:legendEntry>", goes.unwrap_or(0)));
        format!("<c:legend><c:legendPos val=\"{}\"/>{gone}<c:overlay val=\"0\"/>{}</c:legend>", match c.kind { Style::Ring => "r", Style::Share => "b", _ => "t" }, txt(1.0, &soft, false))
    } else {
        String::new()
    };
    let book = dress.book.map_or(String::new(), |b| format!("<c:externalData r:id=\"{b}\"><c:autoUpdate val=\"0\"/></c:externalData>"));
    Some(format!("{XML}<c:chartSpace xmlns:c=\"{CHART}\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"{}\"><c:date1904 val=\"0\"/><c:roundedCorners val=\"0\"/><c:chart>{title}<c:plotArea><c:layout/>{plot}<c:spPr><a:noFill/></c:spPr></c:plotArea>{legend}<c:plotVisOnly val=\"1\"/><c:dispBlanksAs val=\"gap\"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>{}{book}</c:chartSpace>", super::REL, txt(1.0, &soft, false)))
}
/// Whether Office has a chart for it. One large number is drawn, and what ECharts draws is a picture.
pub fn real(item: &Item) -> bool {
    is(item) && !crate::echarts::is(item) && !matches!(read(item).kind, Style::Number | Style::Compare) && data(item).is_some()
}
