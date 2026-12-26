//! Every other kind of chart: flows, funnels, heat maps, trees and whatever else Apache ECharts can draw. The program draws them
//! itself, in a small JavaScript engine that has no files, no network and little time, so the page and every picture show
//! the same. What goes in is a description in JSON. White makes it out of the rows of a table, in the colours and letters of
//! the look, and whoever knows ECharts can lay more over it.

use crate::chart::{number, read};
use crate::model::{Item, Style};
use crate::paint::{Paint, mix};
use crate::plot::MOST;
use crate::table::{self, tint};
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, mpsc};
use std::time::{Duration, Instant};

/// The kinds that ECharts draws.
pub const KINDS: &[Style] = &[Style::Funnel, Style::Sankey, Style::Heatmap, Style::Radar, Style::Treemap, Style::Sunburst, Style::Candles, Style::Boxplot, Style::Gauge, Style::Custom];
/// What a description may be long.
pub const LONGEST: usize = 200_000;

/// All of them in words.
pub fn names() -> String {
    KINDS.iter().map(|k| k.word()).collect::<Vec<_>>().join(", ").replace("custom", "chart custom")
}
pub fn is(item: &Item) -> bool {
    item.kind == crate::model::Kind::Table && KINDS.contains(&item.style)
}

// The rows

/// The rows of a table as they are written, without colours, and those apart.
struct Rows {
    head: Vec<String>,
    all: Vec<Vec<(String, Option<String>)>>,
    comma: bool,
}
fn rows(item: &Item) -> Rows {
    let all = table::read(&item.text).1;
    let comma = crate::chart::continental(&all);
    let has = |r: &Vec<String>| r.iter().any(|c| number(tint(c).0, comma).is_some());
    let plain = |c: &String| { let (t, color) = tint(c); (super::office::words(t), color.filter(|c| c != "aim")) };
    // The first row names the columns if it has no number, or if years stand over them.
    let headed = all.len() > 1 && (!has(&all[0]) && all[1..].iter().any(has) || read(item).head);
    let head = if headed { all[0].iter().map(|c| plain(c).0).collect() } else { vec![] };
    Rows { head, all: all[usize::from(headed)..].iter().filter(|r| r.iter().any(|c| !c.is_empty())).map(|r| r.iter().map(plain).collect()).collect(), comma }
}
impl Rows {
    fn value(&self, row: &[(String, Option<String>)], k: usize) -> Option<f64> {
        number(&row.get(k)?.0, self.comma).map(|n| n.v)
    }
}

// What ECharts is told

struct Pen<'a> {
    item: &'a Item,
    paint: &'a Paint,
    /// The size of letters, and the room without the name.
    s: f64,
    w: f64,
    h: f64,
}
/// ECharts puts something in place of these.
fn safe(words: &str) -> String {
    words.replace(['{', '}', '|'], " ")
}
impl Pen<'_> {
    fn wide(&self, words: &str, bold: bool) -> f64 {
        let (f, scale) = self.paint.face(self.item.font, crate::look::Role::Words, bold);
        words.chars().map(|c| f.letter(c)).sum::<f64>() * self.s * scale
    }
    /// As much of a name as has room.
    fn cut(&self, name: &str, room: f64) -> String {
        if self.wide(name, false) <= room {
            return name.into();
        }
        let mut out = String::new();
        for c in name.chars() {
            out.push(c);
            if self.wide(&out, false) + self.s * 0.8 > room {
                out.pop();
                break;
            }
        }
        format!("{}\u{2026}", out.trim_end())
    }
    /// Names below an axis, each in the middle of its place. Where they are too long some of them are left out, and those that
    /// stay may be longer than their place.
    fn below(&self, names: &[String], wide: f64) -> Vec<String> {
        let slot = wide / names.len().max(1) as f64;
        let need = names.iter().map(|n| self.wide(n, false)).fold(0.0, f64::max).min(self.s * 9.0) + self.s * 0.9;
        let step = ((need / slot).ceil() as usize).clamp(1, names.len().max(1));
        let room = slot * step as f64 - self.s * 0.8;
        // None may reach over the ends of the axis.
        let ends = |k: usize| (k.min(names.len() - 1 - k) as f64 * 2.0 + 1.0) * slot;
        names.iter().enumerate().map(|(k, n)| if k % step == (step - 1) / 2 && ends(k) > self.s * 2.0 { self.cut(n, room.min(ends(k))) } else { String::new() }).collect()
    }
    /// How many parts an axis of numbers has room for.
    fn parts(&self, high: f64) -> usize {
        ((high / (self.s * 3.4)) as usize).clamp(1, 6)
    }
    fn ink(&self, k: usize) -> String {
        self.paint.chart_ink(&if k < MOST { format!("s{k}") } else { "rest".into() })
    }
    fn tone(&self, tint: &Option<String>, k: usize) -> String {
        tint.as_ref().map_or_else(|| self.ink(k), |t| self.paint.chart_ink(t))
    }
    fn on(&self, color: &str) -> &'static str {
        if crate::paint::contrast("#FFFFFF", color) >= crate::paint::contrast("#1D1A14", color) { "#FFFFFF" } else { "#1D1A14" }
    }
    fn one(&self) -> String {
        if self.item.color == "ink" { self.paint.chart_ink("one") } else { self.paint.stroke(&self.item.color) }
    }
    /// Letters of the look, as ECharts wants them.
    fn letters(&self, bold: bool, color: &str, size: f64) -> Value {
        let (f, scale) = self.paint.face(self.item.font, crate::look::Role::Words, bold);
        let (name, weight) = f.name.split_once('-').unwrap();
        json!({ "fontFamily": format!("White {}{}", name[..1].to_uppercase(), &name[1..]), "fontWeight": weight.parse::<u32>().unwrap_or(400), "fontSize": (self.s * scale * size * 10.0).round() / 10.0, "color": color })
    }
    /// A name, and beside it or below it its number.
    fn label(&self, name: &str, said: &str, color: &str, between: &str) -> Value {
        // Both parts get the colour of the whole at the end, so that one colour behind `with` is enough for both.
        let part = |bold: bool| { let mut l = self.letters(bold, color, 1.0); l.as_object_mut().unwrap().shift_remove("color"); l };
        json!({ "show": true, "color": color, "formatter": format!("{{n|{}}}{between}{{v|{}}}", safe(name), safe(said)), "rich": { "n": part(false), "v": part(true) } })
    }
    /// What everything has in common, so that a whole description by somebody else looks right as well.
    fn theme(&self) -> Value {
        let p = self.paint;
        let (soft, line) = (p.second.as_str(), p.between.as_str());
        let quiet = self.letters(false, soft, 0.95);
        let axis = |lines: bool| json!({ "axisLine": { "show": !lines, "lineStyle": { "color": line } }, "axisTick": { "show": false }, "axisLabel": quiet, "nameTextStyle": quiet, "splitLine": { "show": lines, "lineStyle": { "color": line } }, "splitArea": { "show": false } });
        json!({
            "color": (0..MOST).map(|k| self.ink(k)).collect::<Vec<_>>(),
            "backgroundColor": "transparent",
            "textStyle": self.letters(false, &p.text, 1.0),
            "title": { "textStyle": self.letters(true, &p.text, 1.2), "subtextStyle": quiet },
            "legend": { "padding": 0, "textStyle": quiet, "icon": "roundRect", "itemWidth": self.s * 0.9, "itemHeight": self.s * 0.9 },
            "categoryAxis": axis(false), "valueAxis": axis(true), "logAxis": axis(true), "timeAxis": axis(false),
            "line": { "lineStyle": { "width": 2.6 }, "symbol": "circle", "symbolSize": 8, "showSymbol": false },
            "bar": { "itemStyle": { "borderRadius": p.chart.round } },
            "graph": { "lineStyle": { "color": soft, "opacity": 0.5, "width": 1.5 }, "label": self.letters(false, &p.text, 1.0) },
            "tree": { "lineStyle": { "color": line }, "label": self.letters(false, &p.text, 1.0) },
            "visualMap": { "textStyle": quiet, "inRange": { "color": [self.pale(0.12), self.one()] } },
        })
    }
    /// The colour of a chart with one series, so much of it.
    fn pale(&self, much: f64) -> String {
        mix(&self.paint.board, &self.one(), much)
    }
    fn grid(&self) -> Value {
        json!({ "left": 0, "right": 6, "top": self.s * 0.7, "bottom": self.s * 0.2, "containLabel": true })
    }

    fn describe(&self) -> Result<Value, String> {
        let r = rows(self.item);
        if self.item.style == Style::Custom {
            // Rows, if there are any, are what `encode` and `dimensions` speak of.
            let source: Vec<Value> = (!r.head.is_empty()).then(|| json!(r.head)).into_iter().chain(r.all.iter().map(|row| row.iter().map(|c| number(&c.0, r.comma).map_or(json!(c.0), |n| json!(n.v))).collect())).collect();
            return Ok(if r.all.is_empty() { json!({}) } else { json!({ "dataset": { "source": source } }) });
        }
        if r.all.is_empty() {
            return Err("it has no rows yet".into());
        }
        match self.item.style {
            Style::Funnel => self.funnel(),
            Style::Sankey => self.sankey(&r),
            Style::Heatmap => self.heatmap(),
            Style::Radar => self.radar(),
            Style::Treemap => self.tree(&r, false),
            Style::Sunburst => self.tree(&r, true),
            Style::Candles => self.candles(&r),
            Style::Boxplot => self.boxes(&r),
            _ => self.gauge(),
        }
    }

    /// Steps in the order they are written. Words stand in their step where they have room, and else beside it.
    fn funnel(&self) -> Result<Value, String> {
        let c = read(self.item);
        let all: Vec<_> = c.rows.iter().filter(|r| r.values[..].first().copied().flatten().is_some_and(|v| v >= 0.0)).collect();
        let most = all.iter().filter_map(|r| r.values[0]).fold(0.0, f64::max);
        if most <= 0.0 {
            return Err("a funnel needs a name and a number in each row".into());
        }
        let n = all.len() as f64;
        let gap = 3.0;
        let high = (self.h - gap * (n - 1.0)) / n;
        let words: Vec<f64> = all.iter().map(|r| self.wide(&format!("{}  ", r.name), false) + self.wide(&r.said[0], true)).collect();
        let share = |k: usize| all.get(k).map_or(0.0, |r| r.values[0].unwrap_or(0.0) / most);
        // At the lower edge of the words, where a step that gets smaller has the least room.
        let at = (0.5 + self.s * 0.6 / high).min(1.0);
        let least = |k: usize| (share(k) + (share(k + 1) - share(k)) * at).min(share(k) + (share(k + 1) - share(k)) * (1.0 - at));
        let mut wide = self.w;
        let fits = |k: usize, wide: f64| words[k] + 14.0 <= least(k) * wide && high >= self.s * 1.25;
        for _ in 0..6 {
            // Beside: from the middle of its edge, a short line, and then the words.
            let far = (0..all.len()).filter(|k| !fits(*k, wide)).map(|k| wide / 2.0 + (share(k) + share(k + 1)) / 4.0 * wide + 22.0 + words[k]).fold(0.0, f64::max);
            if far <= self.w + 0.5 {
                break;
            }
            wide = (wide - (far - self.w) * 1.05).max(self.w * 0.3);
        }
        let data: Vec<Value> = all.iter().enumerate().map(|(k, r)| {
            let color = self.tone(&r.tint.clone().filter(|t| t != "aim"), k);
            let inside = fits(k, wide);
            let mut label = self.label(&r.name, &r.said[0], if inside { self.on(&color) } else { &self.paint.text }, "  ");
            label["position"] = json!(if inside { "inside" } else { "right" });
            json!({ "name": r.name, "value": r.values[0], "itemStyle": { "color": color }, "label": label, "labelLine": { "show": !inside, "length": 14, "lineStyle": { "color": self.paint.second } } })
        }).collect();
        Ok(json!({ "series": [{ "type": "funnel", "sort": "none", "min": 0, "max": most, "gap": gap, "left": 0, "top": 0, "width": wide, "height": self.h, "itemStyle": { "borderWidth": 0 }, "data": data }] }))
    }

    /// `| from | to | how much |`
    fn sankey(&self, r: &Rows) -> Result<Value, String> {
        let mut names: Vec<(String, Option<String>)> = vec![];
        let mut links = vec![];
        let (mut out, mut into): (HashMap<String, f64>, HashMap<String, f64>) = Default::default();
        for row in &r.all {
            let (Some(from), Some(to), Some(v)) = (row.first().filter(|c| !c.0.is_empty()), row.get(1).filter(|c| !c.0.is_empty()), r.value(row, 2).filter(|v| *v > 0.0)) else {
                return Err(format!("its rows are `| from | to | how much |`, and \"{}\" is not", row.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(" | ")));
            };
            for c in [from, to] {
                match names.iter_mut().find(|n| n.0 == c.0) {
                    Some(n) => n.1 = n.1.take().or(c.1.clone()),
                    None => names.push(c.clone()),
                }
            }
            *out.entry(from.0.clone()).or_default() += v;
            *into.entry(to.0.clone()).or_default() += v;
            links.push(json!({ "source": from.0, "target": to.0, "value": v }));
        }
        // In which column each stands: after everything that flows into it, and at the end if nothing comes out of it.
        let mut depth: HashMap<String, usize> = names.iter().map(|n| (n.0.clone(), 0)).collect();
        for turn in 0..=names.len() {
            let mut moved = false;
            for l in &links {
                let (from, to) = (l["source"].as_str().unwrap_or(""), l["target"].as_str().unwrap_or(""));
                if depth[to] <= depth[from] {
                    let at = depth[from] + 1;
                    depth.insert(to.into(), at);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
            if turn == names.len() {
                return Err("its flows go in a circle, and a sankey only goes one way".into());
            }
        }
        let last = depth.values().copied().max().unwrap_or(1).max(1);
        let column = |n: &str| if out.contains_key(n) { depth[n] } else { last };
        let most = (0..=last).map(|k| names.iter().filter(|n| column(&n.0) == k).count()).max().unwrap_or(1);
        let format = read(self.item).format;
        let said = |n: &str| crate::chart::say(out.get(n).copied().unwrap_or(0.0).max(into.get(n).copied().unwrap_or(0.0)), &format);
        // What nothing comes out of stands at the right, and its words need room there.
        let long = |n: &str, name: &str| self.wide(&format!("{name}  "), false) + self.wide(&said(n), true);
        let far = names.iter().filter(|n| !out.contains_key(&n.0)).map(|n| long(&n.0, &n.0)).fold(0.0, f64::max).min(self.w * 0.36);
        // Names stand beside their nodes, and end before the next column.
        let step = (self.w - far - 14.0 - self.s) / last as f64;
        let nodes: Vec<Value> = names.iter().enumerate().map(|(k, (name, tint))| {
            let color = tint.as_ref().map_or_else(|| self.ink(k % MOST), |t| self.paint.chart_ink(t));
            let room = if out.contains_key(name) { step - self.s - 8.0 } else { far + 4.0 };
            let short = self.cut(name, room - long(name, "") - 2.0);
            let need = [long(name, &short), self.s * 1.2];
            json!({ "name": name, "itemStyle": { "color": color, "borderWidth": 0 }, "label": self.label(&short, &said(name), &self.paint.text, "  "), "need": need, "room": room })
        }).collect();
        Ok(json!({ "series": [{ "type": "sankey", "left": 0, "top": self.s * 0.7, "bottom": self.s * 0.7, "right": far + 14.0, "nodeWidth": self.s, "nodeGap": (self.s * 1.35).min(self.h * 0.6 / most.max(2) as f64), "draggable": false, "lineStyle": { "color": "source", "opacity": if self.paint.dark { 0.42 } else { 0.3 }, "curveness": 0.5 }, "label": { "position": "right", "distance": 6 }, "data": nodes, "links": links }] }))
    }

    fn heatmap(&self) -> Result<Value, String> {
        let c = read(self.item);
        let all: Vec<f64> = c.rows.iter().flat_map(|r| r.values.iter().flatten().copied()).collect();
        if all.is_empty() {
            return Err("a heatmap needs a first row with the names of its columns, and numbers below".into());
        }
        let (min, max) = (all.iter().copied().fold(f64::INFINITY, f64::min), all.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        let max = if max > min { max } else { min + 1.0 };
        let left = c.rows.iter().map(|r| self.wide(&r.name, false)).fold(0.0, f64::max).min(self.w * 0.34) + 10.0;
        let cell = ((self.w - left - 6.0) / c.series.len() as f64, (self.h - self.s * 2.4) / c.rows.len() as f64);
        let said = |r: &crate::chart::Row, k: usize| r.said[k].clone();
        let shown = cell.1 > self.s * 1.5 && c.rows.iter().flat_map(|r| (0..c.series.len()).map(move |k| said(r, k))).all(|t| self.wide(&t, false) + 6.0 < cell.0);
        let mut data = vec![];
        for (y, r) in c.rows.iter().enumerate() {
            for (x, v) in r.values.iter().enumerate() {
                let Some(v) = v else { continue };
                let color = r.tints[x].as_ref().filter(|t| *t != "aim").map_or_else(|| self.pale(0.12 + 0.88 * (v - min) / (max - min)), |t| self.paint.chart_ink(t));
                let mut label = self.letters(false, if crate::paint::contrast(&self.paint.text, &color) >= 4.5 { &self.paint.text } else { self.on(&color) }, 0.95);
                label["show"] = json!(shown);
                label["formatter"] = json!(safe(&said(r, x)));
                data.push(json!({ "value": [x, y, v], "itemStyle": { "color": color }, "label": label }));
            }
        }
        let names = |all: Vec<String>, inverse: bool| json!({ "type": "category", "data": all, "inverse": inverse, "axisLine": { "show": false }, "axisLabel": { "interval": 0 } });
        let every = (self.s * 1.25 / cell.1).ceil().max(1.0) as usize;
        let beside = c.rows.iter().enumerate().map(|(k, r)| if k % every == 0 { self.cut(&r.name, left - 10.0) } else { String::new() }).collect();
        let below = self.below(&c.series.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), self.w - left - 6.0);
        Ok(json!({
            "grid": self.grid(), "xAxis": names(below, false), "yAxis": names(beside, true),
            "visualMap": { "show": false, "min": min, "max": max },
            "series": [{ "type": "heatmap", "itemStyle": { "borderColor": self.paint.board, "borderWidth": 2, "borderRadius": self.paint.chart.round }, "data": data }],
        }))
    }

    /// Each row is a side, each column a shape.
    fn radar(&self) -> Result<Value, String> {
        let c = read(self.item);
        if c.rows.len() < 3 || c.series.is_empty() {
            return Err("a radar needs three rows or more, each with a name and a number".into());
        }
        let most = c.rows.iter().flat_map(|r| r.values.iter().flatten().copied()).fold(0.0, f64::max);
        let most = c.goal.as_ref().map_or_else(|| nice(most), |g| g.0.max(most));
        let many = c.series.len() > 1;
        // The names of the shapes stand above, in as many lines as they need.
        let named: Vec<String> = c.series.iter().map(|s| self.cut(&s.name, self.w * 0.45)).collect();
        let (mut lines, mut x) = (1.0, 0.0);
        for n in &named {
            let w = self.s * 0.9 + 5.0 + self.wide(n, false) + 14.0;
            if x > 0.0 && x + w > self.w { (lines, x) = (lines + 1.0, 0.0); }
            x += w;
        }
        let top = if many { self.s * (0.5 + 1.5 * lines) } else { 0.0 };
        let far = c.rows.iter().map(|r| self.wide(&r.name, false)).fold(0.0, f64::max).min(self.w * 0.27);
        let radius = ((self.h - top) / 2.0 - self.s * 2.2).min(self.w / 2.0 - far - 14.0).max(20.0);
        // Around it stand as many names as have room there.
        let mut there: Vec<crate::model::Rect> = vec![];
        let names: Vec<String> = c.rows.iter().enumerate().map(|(k, r)| {
            let (sin, cos) = (std::f64::consts::TAU * (0.25 + k as f64 / c.rows.len() as f64)).sin_cos();
            let (short, x, y) = (self.cut(&r.name, far + 1.0), cos * (radius + 8.0), -sin * (radius + 8.0));
            let (w, high) = (self.wide(&short, false) + 4.0, self.s * 1.5);
            let at = if cos.abs() < 0.05 { (x - w / 2.0, if y < 0.0 { y - high } else { y }) } else { (if cos > 0.0 { x } else { x - w }, y - high / 2.0) };
            let own = crate::model::Rect::new(at.0, at.1, w, high);
            if there.iter().any(|o| o.touches(&own)) {
                return String::new();
            }
            there.push(own);
            short
        }).collect();
        let data: Vec<Value> = c.series.iter().enumerate().map(|(k, s)| {
            let color = if many { self.tone(&s.tint, k) } else { self.one() };
            json!({ "name": named[k], "value": c.rows.iter().map(|r| r.values[k].unwrap_or(0.0)).collect::<Vec<_>>(), "symbol": "circle", "symbolSize": 7, "itemStyle": { "color": color }, "lineStyle": { "color": color, "width": 2.4 }, "areaStyle": { "color": color, "opacity": 0.12 } })
        }).collect();
        let line = json!({ "lineStyle": { "color": self.paint.between } });
        Ok(json!({
            "legend": { "show": many, "left": 0, "top": self.s * 0.15, "width": self.w, "itemGap": 14, "data": named },
            "radar": { "center": [self.w / 2.0, top + (self.h - top) / 2.0], "radius": radius, "splitNumber": 4, "indicator": names.iter().map(|n| json!({ "name": n, "max": most })).collect::<Vec<_>>(), "axisName": self.letters(false, &self.paint.second, 1.0), "axisNameGap": 8, "splitArea": { "show": false }, "splitLine": line, "axisLine": line },
            "series": [{ "type": "radar", "data": data }],
        }))
    }

    /// `| name | how much |`, or `| group | name | how much |`
    fn tree(&self, r: &Rows, round: bool) -> Result<Value, String> {
        let format = read(self.item).format;
        let deep = r.all.iter().any(|row| row.len() > 2 && r.value(row, 1).is_none() && r.value(row, 2).is_some());
        let mut tops: Vec<(String, Option<String>, Vec<(String, f64, Option<String>)>)> = vec![];
        for row in &r.all {
            let at = usize::from(deep) + 1;
            let Some(v) = r.value(row, at).filter(|v| *v > 0.0) else { continue };
            let (group, name) = if deep { (&row[0], &row[1]) } else { (&row[0], &row[0]) };
            match tops.iter_mut().find(|t| deep && t.0 == group.0) {
                Some(t) => t.2.push((name.0.clone(), v, name.1.clone())),
                None => tops.push((group.0.clone(), group.1.clone(), vec![(name.0.clone(), v, name.1.clone())])),
            }
        }
        if tops.is_empty() {
            return Err("its rows are `| name | how much |`, or `| group | name | how much |`".into());
        }
        let leaf = |name: &str, v: f64, color: &str| {
            let said = crate::chart::say(v, &format);
            if round {
                // In a ring there is only room for the name.
                return json!({ "name": name, "value": v, "itemStyle": { "color": color }, "label": { "color": self.on(color) }, "need": [self.wide(name, false) + 10.0, self.s * 1.15] });
            }
            let need = [self.wide(name, false).max(self.wide(&said, true)) + 11.0, self.s * 2.6 + 9.0];
            json!({ "name": name, "value": v, "itemStyle": { "color": color }, "label": self.label(name, &said, self.on(color), "\n"), "need": need })
        };
        let data: Vec<Value> = tops.iter().enumerate().map(|(k, (group, tint, kids))| {
            let color = self.tone(tint, k);
            if !deep {
                return leaf(group, kids[0].1, &color);
            }
            let own = |t: &Option<String>, n: usize| t.as_ref().map_or_else(|| mix(&color, &self.paint.board, if round { 0.28 } else { (n as f64 * 0.09).min(0.36) }), |t| self.paint.chart_ink(t));
            json!({ "name": group, "itemStyle": { "color": color, "borderColor": self.paint.board }, "label": { "color": self.on(&color) }, "need": if round { json!([self.wide(group, false) + 10.0, self.s * 1.15]) } else { Value::Null }, "children": kids.iter().enumerate().map(|(n, (name, v, t))| leaf(name, *v, &own(t, n))).collect::<Vec<_>>() })
        }).collect();
        let text = self.letters(false, &self.paint.text, 1.0);
        Ok(if round {
            let label = self.letters(false, &self.paint.text, 0.95);
            json!({ "series": [{ "type": "sunburst", "sort": null, "nodeClick": false, "radius": ["16%", "98%"], "itemStyle": { "borderColor": self.paint.board, "borderWidth": 2, "borderRadius": 3 }, "label": label, "data": data }] })
        } else {
            let mut label = text.clone();
            label["position"] = json!("insideTopLeft");
            label["padding"] = json!([4, 5]);
            label["lineHeight"] = json!(self.s * 1.3);
            let mut above = self.letters(true, &self.paint.text, 1.0);
            above["show"] = json!(deep);
            above["height"] = json!(self.s * 1.8);
            let line = json!({ "borderColor": self.paint.board, "borderWidth": 0, "gapWidth": 3, "borderRadius": self.paint.chart.round });
            json!({ "series": [{ "type": "treemap", "left": 0, "top": 0, "right": 0, "bottom": 0, "width": self.w, "height": self.h, "roam": false, "nodeClick": false, "sort": "desc", "breadcrumb": { "show": false }, "label": label, "itemStyle": line, "levels": [{ "itemStyle": line }, { "itemStyle": line, "upperLabel": above }, { "itemStyle": line }], "data": data }] })
        })
    }

    /// `| when | open | close | low | high |`, or in the order its first row says.
    fn candles(&self, r: &Rows) -> Result<Value, String> {
        let place = |words: [&str; 2], usual: usize| r.head.iter().position(|h| words.iter().any(|w| h.to_lowercase().starts_with(w))).filter(|k| *k > 0).unwrap_or(usual);
        // In the order of the stock exchanges, if somebody says so.
        let at = [place(["open", "first"], 1), place(["clos", "last"], 2), place(["low", "min"], 3), place(["high", "max"], 4)];
        let mut data = vec![];
        for row in &r.all {
            let Some(v) = at.iter().map(|k| r.value(row, *k)).collect::<Option<Vec<f64>>>() else {
                return Err(format!("its rows are `| when | open | close | low | high |`, and \"{}\" is not", row[0].0));
            };
            data.push(v);
        }
        let ink = |w: &str| self.paint.chart_ink(w);
        Ok(json!({
            "grid": self.grid(), "xAxis": self.names(r), "yAxis": { "type": "value", "scale": true, "splitNumber": self.parts(self.h), "axisLabel": self.axis() },
            "series": [{ "type": "candlestick", "barMaxWidth": 26, "itemStyle": { "color": ink("up"), "borderColor": ink("up"), "color0": ink("down"), "borderColor0": ink("down"), "borderWidth": 1.6 }, "data": data }],
        }))
    }
    /// The first cells of all rows, below the chart. The numbers beside it take some of the width.
    fn names(&self, r: &Rows) -> Value {
        let f = read(self.item).format;
        let most = r.all.iter().flat_map(|row| (1..row.len()).filter_map(|k| r.value(row, k))).fold(0.0, |a: f64, v| a.max(v.abs()));
        let left = self.wide(&crate::chart::full((most * 1.2).round(), &f), false) + self.s;
        json!({ "type": "category", "data": self.below(&r.all.iter().map(|row| row[0].0.clone()).collect::<Vec<_>>(), self.w - left - 6.0), "axisLabel": { "interval": 0 } })
    }
    /// The signs around numbers, for an axis.
    fn axis(&self) -> Value {
        let f = read(self.item).format;
        json!({ "formatter": format!("{}{{value}}{}", safe(&f.lead), safe(&f.tail)) })
    }

    /// Five numbers are least, quarter, middle, three quarters and most. Any other count is what was measured.
    fn boxes(&self, r: &Rows) -> Result<Value, String> {
        let mut data = vec![];
        for row in &r.all {
            let mut v: Vec<f64> = (1..row.len()).filter_map(|k| r.value(row, k)).collect();
            if v.len() < 5 {
                return Err(format!("its rows are `| name | least | quarter | middle | three quarters | most |`, or five measured numbers and more, and \"{}\" is not", row[0].0));
            }
            if v.len() != 5 || !v.is_sorted() {
                v.sort_by(f64::total_cmp);
                let at = |q: f64| { let p = q * (v.len() - 1) as f64; let k = p.floor() as usize; v[k] + (v[(k + 1).min(v.len() - 1)] - v[k]) * (p - k as f64) };
                v = vec![v[0], at(0.25), at(0.5), at(0.75), v[v.len() - 1]];
            }
            let color = row[0].1.as_ref().map_or_else(|| self.one(), |t| self.paint.chart_ink(t));
            data.push(json!({ "value": v, "itemStyle": { "color": mix(&self.paint.board, &color, 0.2), "borderColor": color } }));
        }
        Ok(json!({
            "grid": self.grid(), "xAxis": self.names(r), "yAxis": { "type": "value", "splitNumber": self.parts(self.h), "axisLabel": self.axis() },
            "series": [{ "type": "boxplot", "boxWidth": [8, 46], "itemStyle": { "borderWidth": 2 }, "data": data }],
        }))
    }

    /// The last number, on its way to the goal.
    fn gauge(&self) -> Result<Value, String> {
        let c = read(self.item);
        let Some((r, v)) = c.rows.iter().rev().find_map(|r| Some((r, r.values.first().copied().flatten()?))) else { return Err("a gauge needs a number".into()) };
        let share = r.said[0].trim_end().ends_with('%');
        let most = c.goal.as_ref().map(|g| g.0).filter(|g| *g > 0.0).unwrap_or(if share && v <= 100.0 { 100.0 } else { nice(v.max(1.0)) });
        let width = (self.w.min(self.h * 1.5) * 0.075).clamp(8.0, 40.0);
        let radius = (self.w / 2.0 - 4.0).min(self.h / 1.36);
        let mut detail = self.letters(true, &self.paint.text, (radius / self.s * 0.3).clamp(1.2, 5.0));
        detail["formatter"] = json!(safe(&r.said[0]));
        detail["offsetCenter"] = json!([0, "-6%"]);
        let mut name = self.letters(false, &self.paint.second, 1.0);
        name["offsetCenter"] = json!([0, "22%"]);
        let below = c.goal.as_ref().map_or(r.name.clone(), |g| if r.name.is_empty() { g.1.clone() } else { format!("{}, {}", r.name, g.1.to_lowercase()) });
        let color = self.tone(&r.tint.clone().filter(|t| t != "aim"), 0);
        let color = if r.tint.is_none() { self.one() } else { color };
        Ok(json!({ "series": [{
            "type": "gauge", "center": [self.w / 2.0, radius + 2.0], "radius": radius, "startAngle": 200, "endAngle": -20, "min": 0, "max": most.max(v),
            "progress": { "show": true, "width": width, "roundCap": true, "itemStyle": { "color": color } }, "axisLine": { "roundCap": true, "lineStyle": { "width": width, "color": [[1, self.pale(0.16)]] } },
            "pointer": { "show": false }, "anchor": { "show": false }, "axisTick": { "show": false }, "splitLine": { "show": false }, "axisLabel": { "show": false }, "title": name, "detail": detail, "data": [{ "value": v, "name": below }],
        }] }))
    }
}
/// A round number at or above this one.
fn nice(v: f64) -> f64 {
    let ten = 10f64.powf(v.max(1e-9).log10().floor());
    [1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0].into_iter().map(|k| k * ten).find(|k| *k >= v * 0.9999).unwrap_or(v)
}

/// What is said later wins. Lists of things are laid over each other thing by thing, all other lists are replaced.
fn lay(over: &Value, under: &mut Value) {
    match (over, under) {
        (Value::Object(o), Value::Object(u)) => {
            for (k, v) in o {
                match u.get_mut(k) {
                    Some(there) => lay(v, there),
                    None => { u.insert(k.clone(), v.clone()); }
                }
            }
        }
        // One thing for a list with one is meant for that one: `"series": {...}`.
        (Value::Object(_), Value::Array(u)) if u.len() == 1 && u[0].is_object() => lay(over, &mut u[0]),
        (Value::Array(o), Value::Array(u)) if o.iter().chain(u.iter()).all(Value::is_object) && !o.is_empty() => {
            for (k, v) in o.iter().enumerate() {
                match u.get_mut(k) {
                    Some(there) => lay(v, there),
                    None => u.push(v.clone()),
                }
            }
        }
        (o, u) => *u = o.clone(),
    }
}
/// The parts of a label are as the label.
fn dye(v: &mut Value) {
    if let Value::Object(o) = v {
        if let (Some(color), Some(Value::Object(rich))) = (o.get("color").cloned(), o.get_mut("rich")) {
            rich.values_mut().filter_map(Value::as_object_mut).for_each(|r| { r.entry("color").or_insert(color.clone()); });
        }
    }
    match v {
        Value::Object(o) => o.values_mut().for_each(dye),
        Value::Array(a) => a.iter_mut().for_each(dye),
        _ => {}
    }
}
/// Nothing moves in a picture, and nothing comes from elsewhere.
fn clean(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.retain(|k, v| {
                let from = |v: &Value| v.as_str().is_some_and(|s| { let s = s.trim_start().to_lowercase(); s.starts_with("image:") || s.starts_with("http:") || s.starts_with("https:") || s.starts_with("//") || s.starts_with("file:") || s.starts_with("data:") });
                !(k.starts_with("animation") || k == "toolbox" || k == "image" || matches!(k.as_str(), "symbol" | "icon") && from(v))
            });
            o.values_mut().for_each(clean);
        }
        Value::Array(a) => a.iter_mut().for_each(clean),
        Value::String(s) if s.trim_start().to_lowercase().starts_with("image://") => *s = "circle".into(),
        _ => {}
    }
}
/// The kinds of ECharts that work here. Maps need a map, and `custom` a function.
const SERIES: &[&str] = &["line", "bar", "pie", "scatter", "effectScatter", "radar", "tree", "treemap", "sunburst", "boxplot", "candlestick", "heatmap", "parallel", "lines", "graph", "sankey", "funnel", "gauge", "pictorialBar", "themeRiver", "chord"];

/// All that ECharts is told about this chart, and how large it is to be.
fn description(item: &Item, paint: &Paint) -> Result<(Value, Value, f64, f64), String> {
    let top = crate::rich::height(&crate::plot::name_rows(item, &table::read(&item.text).0));
    let s = crate::plot::scale_of(item);
    // A little room below the name.
    let top = if top > 0.0 { top + 10.0 * s } else { 0.0 };
    let pen = Pen { item, paint, s: 13.5 * s, w: item.w, h: (item.h - top).max(24.0) };
    let mut all = pen.describe()?;
    if !item.with.is_empty() {
        let with: Value = serde_json::from_str(&item.with).map_err(|e| format!("what stands behind `with` is no JSON: {e}"))?;
        lay(&with, &mut all);
        if item.style == Style::Funnel {
            // Words that somebody took out of their steps are not white any more.
            for d in all["series"][0]["data"].as_array_mut().into_iter().flatten() {
                if d["label"]["color"] == pen.on(d["itemStyle"]["color"].as_str().unwrap_or("")) && !matches!(d["label"]["position"].as_str(), Some("inside" | "center" | "insideLeft" | "insideRight")) {
                    d["label"]["color"] = json!(paint.text);
                }
            }
        }
    }
    dye(&mut all);
    clean(&mut all);
    let series: Vec<&Value> = match &all["series"] { Value::Array(a) => a.iter().collect(), Value::Null => vec![], one => vec![one] };
    if series.is_empty() {
        return Err("it needs a `series`. Write the description of ECharts behind `with`, such as with {\"series\": [{\"type\": \"line\", \"data\": [3, 5, 4]}]}".into());
    }
    if let Some(t) = series.iter().map(|s| s["type"].as_str().unwrap_or("")).find(|t| !SERIES.contains(t)) {
        return Err(format!("\"{t}\" is no type of series that works here. These do: {}", SERIES.join(", ")));
    }
    all["animation"] = json!(false);
    // A net that finds its places while it moves would be drawn before it has found them.
    if let Some(all) = all["series"].as_array_mut() {
        all.iter_mut().filter(|s| s["type"] == "graph" && s["layout"] == "force").for_each(|s| lay(&json!({ "force": { "layoutAnimation": false } }), s));
    }
    Ok((all, pen.theme(), pen.w, pen.h))
}

// The engine

struct Job {
    options: String,
    theme: String,
    size: (f64, f64),
    back: mpsc::Sender<Result<String, String>>,
}
/// How long one chart may take, and how long the engine waits for the next before it goes.
const TIME: Duration = Duration::from_secs(2);
const REST: Duration = Duration::from_secs(60);
const MEMORY: usize = 128 << 20;
const LIBRARY: &[u8] = include_bytes!("../assets/echarts/echarts.min.js.z");
const BEGIN: &str = "globalThis.setTimeout = globalThis.setInterval = () => 0; globalThis.clearTimeout = globalThis.clearInterval = () => {}; globalThis.console = { log() {}, warn() {}, error() {} };";
/// The same things in give the same picture out, so chance begins anew each time.
const DRAW: &str = "echarts.setPlatformAPI({ measureText: (t, f) => ({ width: wide(String(t), String(f)) }) });
globalThis.draw = (o, theme, w, h) => {
  let n = 7;
  Math.random = () => (n = (n * 16807) % 2147483647) / 2147483647;
  const c = echarts.init(null, JSON.parse(theme), { renderer: 'svg', ssr: true, width: w, height: h });
  const all = JSON.parse(o);
  try {
    c.setOption(all);
    // Fields and parts of a ring know now how large they are. Words that have no room in theirs are left out.
    let small = 0;
    [].concat(all.series).forEach((s, k) => {
      if (s.type === 'sankey') {
        // The largest have their words first. Others that would lie on those have none.
        const there = [], nodes = c.getModel().getSeriesByIndex(k).getGraph().nodes.map((n) => [n, n.getLayout(), (s.data || []).find((d) => d.name === n.id)]);
        for (const [, l, d] of nodes.filter((n) => n[1] && n[2] && n[2].need).sort((a, b) => b[1].value - a[1].value)) {
          const x = l.x + l.dx + 6, y = l.y + l.dy / 2 - d.need[1] / 2, r = [x, y, x + d.need[0], y + d.need[1]];
          if (d.need[0] <= d.room + 1 && !there.some((o) => o[0] < r[2] && o[2] > r[0] && o[1] < r[3] && o[3] > r[1])) there.push(r);
          else small++, (d.label = { show: false });
        }
        return;
      }
      if (s.type !== 'treemap' && s.type !== 'sunburst') return;
      c.getModel().getSeriesByIndex(k).getData().tree.root.eachNode((n) => {
        const l = n.getLayout(), d = n.depth && n.getModel().option;
        if (!l || !d || !d.need) return;
        const room = s.type === 'treemap' ? [l.width, l.height] : [l.r - l.r0, l.angle * (l.r + l.r0) / 2];
        if (room[0] >= d.need[0] && room[1] >= d.need[1]) return;
        small++;
        const mine = find(s.data, n);
        if (mine) mine.label = { show: false };
      });
    });
    if (small) c.setOption(all, true);
    return c.renderToSVGString();
  } finally { c.dispose(); }
};
// The thing in the list that a node was made from. ECharts may have put them in another order.
const find = (list, n) => { const up = n.parentNode && n.parentNode.parentNode ? (find(list, n.parentNode) || {}).children : list; return (up || []).find((d) => d.name === n.name); };";

/// How wide words are in the letters that a font of CSS asks for: `600 13.5px White Glass`.
fn wide(text: &str, font: &str) -> f64 {
    let size = font.split_whitespace().find_map(|w| w.strip_suffix("px")?.parse::<f64>().ok()).unwrap_or(12.0);
    let bold = if font.contains("bold") { 700.0 } else { font.split_whitespace().find_map(|w| w.parse::<f64>().ok()).unwrap_or(400.0) };
    let name = font.split_once("White ").map_or("glass".to_string(), |(_, n)| n.split([',', '"', '\'']).next().unwrap_or("").trim().to_lowercase());
    let f = crate::look::nearest(&name, bold);
    text.chars().map(|c| f.letter(c)).sum::<f64>() * size
}

fn engine(jobs: &mpsc::Receiver<Job>) {
    use rquickjs::{CatchResultExt, CaughtError, Context, Function, Runtime};
    thread_local!(static UNTIL: RefCell<Option<Instant>> = const { RefCell::new(None) });
    let until = |t: Option<Duration>| UNTIL.with(|u| *u.borrow_mut() = t.map(|t| Instant::now() + t));
    let why = |e: CaughtError| match e {
        CaughtError::Exception(x) => x.message().unwrap_or_default().lines().next().unwrap_or("").chars().take(200).collect(),
        e => e.to_string().lines().next().unwrap_or("").chars().take(200).collect::<String>(),
    };
    let begin = || -> Result<(Runtime, Context), String> {
        let rt = Runtime::new().map_err(|e| e.to_string())?;
        rt.set_memory_limit(MEMORY);
        rt.set_max_stack_size(12 << 20);
        rt.set_interrupt_handler(Some(Box::new(|| UNTIL.with(|u| u.borrow().is_some_and(|t| Instant::now() > t)))));
        let cx = Context::full(&rt).map_err(|e| e.to_string())?;
        until(Some(Duration::from_secs(20)));
        let library = miniz_oxide::inflate::decompress_to_vec(LIBRARY).map_err(|e| e.to_string())?;
        cx.with(|c| -> Result<(), String> {
            c.globals().set("wide", Function::new(c.clone(), |t: String, f: String| wide(&t, &f))).catch(&c).map_err(&why)?;
            c.eval::<(), _>(BEGIN).catch(&c).map_err(&why)?;
            c.eval::<(), _>(library).catch(&c).map_err(&why)?;
            c.eval::<(), _>(DRAW).catch(&c).map_err(&why)
        })?;
        Ok((rt, cx))
    };
    let mut there = None;
    while let Ok(job) = jobs.recv_timeout(REST) {
        let made = (|| {
            if there.is_none() {
                there = Some(begin()?);
            }
            let (_, cx) = there.as_ref().unwrap();
            let began = Instant::now();
            until(Some(TIME));
            let made = cx.with(|c| c.globals().get::<_, Function>("draw").and_then(|f| f.call::<_, String>((job.options, job.theme, job.size.0, job.size.1))).catch(&c).map_err(&why));
            until(None);
            made.map_err(|e| {
                // After such a fault nobody knows what is left in the engine, so the next chart gets a new one.
                there = None;
                if began.elapsed() >= TIME {
                    "it took longer than two seconds to draw. Fewer numbers would help".into()
                } else if e.is_empty() || e.contains("out of memory") || e == "null" {
                    "it needs too much memory. Fewer numbers would help".into()
                } else if e.contains("DAG") {
                    "its flows go in a circle, and a sankey only goes one way".into()
                } else {
                    format!("ECharts says: {e}")
                }
            })
        })();
        let _ = job.back.send(made);
    }
}
fn ask(options: String, theme: String, size: (f64, f64)) -> Result<String, String> {
    static LINE: Mutex<Option<mpsc::Sender<Job>>> = Mutex::new(None);
    let (back, answer) = mpsc::channel();
    let mut job = Job { options, theme, size, back };
    let mut line = LINE.lock().unwrap_or_else(|e| e.into_inner());
    // It starts with the first chart, and goes when none has come for a while.
    for _ in 0..2 {
        if let Some(l) = line.as_ref() {
            match l.send(job) {
                Ok(()) => {
                    drop(line);
                    return answer.recv().unwrap_or_else(|_| Err("the engine for charts stopped".into()));
                }
                Err(mpsc::SendError(j)) => job = j,
            }
        }
        let (to, from) = mpsc::channel();
        std::thread::Builder::new().name("charts".into()).stack_size(16 << 20).spawn(move || engine(&from)).map_err(|e| e.to_string())?;
        *line = Some(to);
    }
    Err("the engine for charts does not start".into())
}

// The picture

/// What came out, as a part of a drawing of ours: without its own frame, styles and names that could meet others.
fn ours(svg: &str, own: &str) -> String {
    let body = svg.split_once('>').map_or("", |s| s.1).trim_end().trim_end_matches("</svg>");
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.find('>').map_or(rest.len(), |e| e + 1);
        let tag = &rest[..end];
        let name = tag[1..].split([' ', '>', '/', '\n']).next().unwrap_or("");
        if matches!(name, "style" | "script" | "foreignObject" | "image" | "a") {
            // Gone with all that is in it.
            let close = format!("</{name}>");
            rest = if tag.ends_with("/>") { &rest[end..] } else { rest.find(&close).map_or("", |c| &rest[c + close.len()..]) };
            continue;
        }
        let tag = bare(tag);
        out.push_str(&if name == "text" { letters(&tag) } else { tag });
        rest = &rest[end..];
    }
    out.push_str(rest);
    // `zr0-c1` would be there again in the next chart.
    let mut parts = out.split("zr");
    let mut named = parts.next().unwrap_or("").to_string();
    for p in parts {
        let digits = p.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && p[digits..].starts_with('-') {
            named.push_str(own);
            named.push_str(&p[digits..]);
        } else {
            named.push_str("zr");
            named.push_str(p);
        }
    }
    named
}
/// Without what is only meant for a page that ECharts runs in.
fn bare(tag: &str) -> String {
    let mut tag = tag.to_string();
    for name in [" ecmeta_", " class=\"", " pointer-events=\""] {
        while let Some(at) = tag.find(name) {
            let Some(end) = tag[at..].find('"').and_then(|a| tag[at + a + 1..].find('"').map(|b| at + a + b + 2)) else { break };
            tag.replace_range(at..end, "");
        }
    }
    tag
}
/// The letters of a text as we write them, so that a drawing knows which of its fonts are in it.
fn letters(tag: &str) -> String {
    let Some((before, rest)) = tag.split_once(" style=\"") else { return tag.into() };
    let Some((style, after)) = rest.split_once('"') else { return tag.into() };
    let (mut size, mut family, mut weight) = ("12", "White Glass", "400");
    let mut more = String::new();
    for (k, v) in style.split(';').filter_map(|p| p.split_once(':')) {
        match k.trim() {
            // `normal 400 13.5px White Glass`
            "font" => {
                size = v.split_whitespace().find_map(|w| w.strip_suffix("px")).unwrap_or(size);
                weight = v.split_whitespace().find(|w| w.parse::<f64>().is_ok()).unwrap_or(weight);
                family = v.split_once("px ").map_or(family, |f| f.1.trim());
            }
            "font-size" => size = v.trim().trim_end_matches("px"),
            "font-family" => family = v.trim().trim_matches(['\'', '"']),
            "font-weight" => weight = match v.trim() { "bold" => "700", "normal" => "400", w => w },
            _ => more.push_str(&format!("{};", format_args!("{k}:{v}"))),
        }
    }
    let f = crate::look::nearest(&family.trim_start_matches("White ").to_lowercase(), weight.parse().unwrap_or(400.0));
    let more = if more.is_empty() { String::new() } else { format!(" style=\"{more}\"") };
    format!("{before} font-size=\"{size}\" {}{more}{after}", crate::draw::family(f))
}

type Made = Arc<Result<String, String>>;
/// What was drawn before, by all that went in.
static DRAWN: LazyLock<Mutex<HashMap<String, Made>>> = LazyLock::new(Default::default);

/// The chart below its name, for the corner of the item. Or why there is none.
pub fn svg(item: &Item, paint: &Paint) -> Made {
    let (options, theme, w, h) = match description(item, paint) {
        Ok(d) => d,
        Err(e) => return Arc::new(Err(e)),
    };
    let key = format!("{options}\n{theme}\n{w}x{h}");
    if let Some(m) = DRAWN.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return m.clone();
    }
    let (o, t) = (options.to_string(), theme.to_string());
    let own = format!("e{:x}-", key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |a, b| (a ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)));
    let made: Made = Arc::new(ask(o, t, (w, h)).map(|svg| {
        let down = item.h - h;
        let body = ours(&svg, &own);
        if down > 0.0 { format!("<g transform=\"translate(0 {down:.1})\">{body}</g>") } else { body }
    }));
    let mut all = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
    if all.len() > 400 {
        all.clear();
    }
    all.insert(key, made.clone());
    made
}

/// A description somebody writes behind `with`. Kept short, as it is kept in the file.
pub fn read_with(v: &Value) -> Result<String, String> {
    let all: Value = match v {
        Value::Null => return Ok(String::new()),
        Value::String(s) if s.trim().is_empty() => return Ok(String::new()),
        Value::String(s) => serde_json::from_str(s).map_err(|e| format!("behind `with` stands JSON, and this is none: {e}"))?,
        v => v.clone(),
    };
    let Value::Object(o) = all else { return Err("behind `with` stands JSON in curly brackets, such as with {\"series\": [{\"label\": {\"show\": false}}]}".into()) };
    if o.is_empty() {
        return Ok(String::new());
    }
    let words = Value::Object(Map::from_iter(o)).to_string();
    if words.len() > LONGEST { Err(format!("`with` has {} letters, and {LONGEST} is the most", words.len())) } else { Ok(words) }
}
