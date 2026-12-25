//! A picture of a codebase in 10 to 20 boxes, without asking a model. This file walks the folder, counts, picks the arrows
//! that matter and writes it down. `scan` reads one file, `resolve` finds what it imports, `group` makes the parts.

mod group;
mod resolve;
mod scan;
#[cfg(test)]
mod tests;
mod tool;

use group::{Input, Part, group, human};
use ignore::{WalkBuilder, WalkState};
use resolve::{File, Links, Manifest, Service, join, last, parent, stem};
use scan::Lang;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;
use std::time::Instant;
pub use tool::tool;

pub struct Picture {
    /// The picture as Chalk, see LANGUAGE.md.
    pub chalk: String,
    /// What a model needs to explain it: folders, sizes, main files, strongest links.
    pub report: String,
    pub title: String,
    pub boxes: usize,
    pub files: usize,
    pub seconds: f64,
    /// What each part is called on the board, in the order of the parts.
    ids: Vec<String>,
}

/// Code that is there, but is not the program: counted, not drawn.
fn aside(path: &str) -> Option<&'static str> {
    let dir = parent(path).to_lowercase();
    for step in dir.split('/') {
        let kind = match step {
            "test" | "tests" | "__tests__" | "spec" | "specs" | "e2e" | "testdata" | "test-data" | "test_data" | "tests-data" | "fixtures"
            | "__fixtures__" | "__mocks__" | "mocks" | "snapshots" | "__snapshots__" | "golden" | "goldens" | "fuzz" => "tests",
            "assets" | "stubs" => "assets",
            "doc" | "docs" | "documentation" | "website" | "docs-website" | "pydoc" => "docs",
            "example" | "examples" | "demo" | "demos" | "sample" | "samples" | "playground" | "tutorials" | "experiments" => "examples",
            "bench" | "benches" | "benchmark" | "benchmarks" => "benchmarks",
            s if s.ends_with(".docc") => "docs",
            s if s.ends_with("_test") || s.ends_with("_tests") || s.ends_with("-tests") => "tests",
            _ => continue,
        };
        return Some(kind);
    }
    if path.ends_with(".zig") && dir.split('/').any(|d| d == "build") {
        return Some("build scripts");
    }
    let name = last(path);
    let (stem, ending) = name.rsplit_once('.').unwrap_or((name, ""));
    let low = stem.to_lowercase();
    let test = low.starts_with("test_")
        || ["_test", "_tests", ".test", ".spec", "_spec"].iter().any(|e| low.ends_with(e))
        || matches!(low.as_str(), "conftest" | "tests" | "test")
        || (matches!(ending, "java" | "kt" | "swift" | "php") && (stem.ends_with("Test") || stem.ends_with("Tests")));
    let bench = low.ends_with("_bench") || low.ends_with(".bench");
    if test { Some("tests") } else if bench { Some("benchmarks") } else { None }
}

/// Folders with other people's code, or code no person wrote.
fn foreign(name: &str) -> bool {
    matches!(
        name,
        "node_modules" | "vendor" | "vendored" | "third_party" | "third-party" | "thirdparty" | "Pods" | "Carthage" | "site-packages" | "bower_components"
            | "__pycache__" | "venv" | "dist" | "generated" | "__generated__" | "DerivedData"
    )
}

#[derive(Default)]
struct Found {
    files: Vec<File>,
    manifests: Vec<Manifest>,
    asides: BTreeMap<&'static str, usize>,
    made: usize,
    readmes: Vec<(String, String)>,
}

const LARGEST: u64 = 2_000_000;

fn walk(folder: &Path) -> Found {
    let all = Mutex::new(Found::default());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(12));
    let read = |with_asides: bool| {
        WalkBuilder::new(folder)
            .threads(threads)
            .require_git(false)
            .filter_entry(|e| e.depth() == 0 || !e.file_type().is_some_and(|t| t.is_dir()) || !e.file_name().to_str().is_some_and(foreign))
            .build_parallel()
            .run(|| {
                struct Mine<'a>(Found, &'a Mutex<Found>);
                impl Drop for Mine<'_> {
                    fn drop(&mut self) {
                        let mut all = self.1.lock().unwrap();
                        all.files.append(&mut self.0.files);
                        all.manifests.append(&mut self.0.manifests);
                        all.readmes.append(&mut self.0.readmes);
                        all.made += self.0.made;
                        for (k, n) in &self.0.asides {
                            *all.asides.entry(k).or_default() += n;
                        }
                    }
                }
                let mut mine = Mine(Found::default(), &all);
                Box::new(move |entry| {
                    let Ok(entry) = entry else { return WalkState::Continue };
                    if entry.file_type().is_some_and(|t| t.is_file()) {
                        look_at(folder, entry.path(), with_asides, &mut mine.0);
                    }
                    WalkState::Continue
                })
            });
    };
    read(false);
    let little = {
        let all = all.lock().unwrap();
        all.files.len() < 3 && all.asides.values().sum::<usize>() > all.files.len()
    };
    if little {
        // A folder of examples or tests is what somebody asked to see, then.
        *all.lock().unwrap() = Found::default();
        read(true);
    }
    let mut found = all.into_inner().unwrap();
    found.files.sort_by(|a, b| a.path.cmp(&b.path));
    found.manifests.sort_by(|a, b| (&a.dir, &a.file).cmp(&(&b.dir, &b.file)));
    found.readmes.sort();
    found
}

fn look_at(folder: &Path, full: &Path, with_asides: bool, mine: &mut Found) {
    let Some(path) = full.strip_prefix(folder).ok().and_then(Path::to_str) else { return };
    let path = path.replace('\\', "/");
    let name = last(&path);
    let kind = Lang::of(name.rsplit_once('.').map_or("", |e| e.1));
    let side = if with_asides { None } else { aside(&path) };
    let says = is_manifest(name) || name.eq_ignore_ascii_case("readme.md");
    if kind.is_none() && !says {
        return;
    }
    if let (Some(side), Some(_)) = (side, kind) {
        *mine.asides.entry(side).or_default() += 1;
    }
    if side.is_some() || full.metadata().map_or(true, |m| m.len() > LARGEST) {
        return;
    }
    let Ok(bytes) = std::fs::read(full) else { return };
    if bytes[..bytes.len().min(1000)].contains(&0) {
        return;
    }
    let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    if says {
        if let Some(m) = manifest(&path, &text) {
            mine.manifests.push(m);
        } else if name.eq_ignore_ascii_case("readme.md") {
            mine.readmes.push((parent(&path).into(), first_words(&text)));
        }
    }
    let Some((lang, tongue)) = kind else { return };
    if scan::is_made(&text) || name.ends_with(".d.ts") {
        mine.made += 1;
        return;
    }
    let scan = scan::scan(lang, &text);
    mine.files.push(File { path, lang, tongue, scan });
}

/// `[words](address)` as its words.
fn without_links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("](") {
        let Some((_, on)) = after.split_once(')') else { break };
        out += &before.replacen('[', "", 1);
        rest = on;
    }
    (out + rest).replace("**", "")
}

/// What the README of a project says, for somebody who will explain it: how it begins, its headings and its first table with
/// numbers. Empty if there is none.
pub fn own_words(folder: &Path) -> String {
    let is = |n: &str| ["readme.md", "readme", "readme.txt", "readme.rst"].contains(&n.to_lowercase().as_str());
    let file = std::fs::read_dir(folder).ok().and_then(|d| d.flatten().find(|e| e.file_name().to_str().is_some_and(is)));
    let Some(text) = file.filter(|f| f.metadata().is_ok_and(|m| m.len() < LARGEST)).and_then(|f| std::fs::read_to_string(f.path()).ok()) else { return String::new() };
    let (mut begins, mut heads, mut table, mut fence) = (String::new(), vec![], vec![], false);
    let mut rows: Vec<&str> = vec![];
    for line in text.lines().chain([""]) {
        let t = line.trim();
        fence ^= t.starts_with("```");
        if t.starts_with('|') && !fence {
            rows.push(t);
            continue;
        }
        // The first one that measures something.
        let numbers = |r: &&&str| r.split('|').filter(|c| c.trim().trim_matches(['*', '%', '+', '-', '~', '<', '>']).parse::<f64>().is_ok()).count() > 0;
        if table.is_empty() && rows.iter().filter(numbers).count() > 1 {
            table = rows.iter().take(10).map(|r| cut(r, 160)).collect();
        }
        rows.clear();
        if let Some(h) = t.strip_prefix("##").filter(|_| !fence) {
            heads.push(cut(h.trim_start_matches('#').trim(), 40));
        } else if !fence && begins.len() < 700 && !t.starts_with(['#', '<', '!', '[', '`', '=', '>']) && !t.starts_with("* ") && !t.starts_with("- ") && t.len() > 15 {
            begins += &format!(" {}", without_links(&scan::plain(t)));
        }
    }
    heads.truncate(14);
    let mut out = vec![];
    if !begins.is_empty() {
        out.push(format!("Its readme begins: \"{}\"", cut(begins.trim(), 700)));
    }
    if !heads.is_empty() {
        out.push(format!("Its headings: {}", heads.join("; ")));
    }
    if !table.is_empty() {
        out.push(format!("Its first table with numbers:\n{}", table.join("\n")));
    }
    out.join("\n")
}

/// The first real sentence of a README.
fn first_words(text: &str) -> String {
    let mut fence = false;
    for block in text.lines().take(80) {
        let t = block.trim();
        if t.starts_with("```") {
            fence = !fence;
        }
        if fence || t.is_empty() || t.starts_with(['#', '<', '!', '[', '|', '-', '`', '=', '>']) {
            continue;
        }
        let words = scan::tidy(t);
        if words.len() > 15 {
            return words;
        }
    }
    String::new()
}

fn is_manifest(name: &str) -> bool {
    matches!(
        name,
        "Cargo.toml" | "package.json" | "go.mod" | "pyproject.toml" | "setup.py" | "Package.swift" | "composer.json" | "pom.xml" | "build.gradle"
            | "build.gradle.kts" | "build.zig" | "tsconfig.json" | "jsconfig.json" | "tsconfig.app.json" | "docker-compose.yml"
            | "docker-compose.yaml" | "compose.yml" | "compose.yaml"
    )
}

/// The lines of a TOML file as (section, key, value), which is all that is needed here.
fn toml(text: &str) -> Vec<(String, String, String)> {
    let mut section = String::new();
    let mut out = vec![];
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            section = t.trim_matches(['[', ']', ' ']).into();
        } else if let Some((k, v)) = t.split_once('=') {
            let v = v.trim();
            let v = v.strip_prefix(['"', '\'']).and_then(|v| v.split(['"', '\'']).next()).unwrap_or(v);
            out.push((section.clone(), k.trim().trim_matches('"').into(), v.into()));
        }
    }
    out
}

fn between<'a>(text: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let rest = &text[text.find(a)? + a.len()..];
    Some(&rest[..rest.find(b)?])
}

fn manifest(path: &str, text: &str) -> Option<Manifest> {
    if !is_manifest(last(path)) {
        return None;
    }
    let (dir, file) = (parent(path).to_string(), last(path).to_string());
    let folder = last(&dir).to_string();
    let mut m = Manifest { dir, file, ..Manifest::default() };
    match m.file.as_str() {
        "Cargo.toml" => {
            let mut bin = String::new();
            for (section, key, v) in toml(text) {
                match (section.as_str(), key.as_str()) {
                    ("package", "name") => m.name = v,
                    ("package", "description") => m.about = v,
                    ("bin", "name") => bin = v,
                    ("bin", "path") => m.bins.push((std::mem::take(&mut bin), v)),
                    _ => {}
                }
            }
        }
        "pyproject.toml" => {
            for (section, key, v) in toml(text) {
                match (section.as_str(), key.as_str()) {
                    ("project" | "tool.poetry", "name") => m.name = v,
                    ("project" | "tool.poetry", "description") => m.about = v,
                    ("project.scripts" | "tool.poetry.scripts", _) => m.bins.push((key, v.split(':').next().unwrap_or("").replace('.', "/"))),
                    _ => {}
                }
            }
        }
        "package.json" | "composer.json" => {
            let v: Value = serde_json::from_str(text).ok()?;
            let word = |k: &str| v[k].as_str().unwrap_or("").to_string();
            (m.name, m.about) = (word("name"), word("description"));
            match &v["bin"] {
                Value::String(p) => m.bins.push((last(&m.name).into(), p.clone())),
                Value::Object(o) => m.bins.extend(o.iter().filter_map(|(k, p)| Some((k.clone(), p.as_str()?.to_string())))),
                _ => {}
            }
        }
        "go.mod" => m.name = text.lines().find_map(|l| l.strip_prefix("module "))?.trim().into(),
        "setup.py" => m.name = between(text, "name=\"", "\"").or(between(text, "name='", "'")).unwrap_or(&folder).into(),
        "Package.swift" => m.name = between(text, "name: \"", "\"").unwrap_or(&folder).into(),
        "pom.xml" | "build.gradle" | "build.gradle.kts" | "build.zig" => m.name = folder,
        "tsconfig.json" | "jsconfig.json" | "tsconfig.app.json" => {
            let plain: Vec<&str> = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
            let mut plain = plain.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
            for (a, b) in [(", }", "}"), (",}", "}"), (", ]", "]"), (",]", "]")] {
                plain = plain.replace(a, b);
            }
            let v: Value = serde_json::from_str(&plain).ok()?;
            let options = &v["compilerOptions"];
            let base = options["baseUrl"].as_str().unwrap_or(".");
            for (short, to) in options["paths"].as_object()? {
                m.paths.extend(to[0].as_str().map(|t| (short.clone(), join(base, t))));
            }
        }
        _ => {
            for l in text.lines() {
                if let Some(image) = l.trim().strip_prefix("image:") {
                    let image = image.trim().trim_matches(['"', '\'']);
                    m.needs.push(last(image).split(':').next().unwrap_or("").into());
                }
            }
        }
    }
    Some(m)
}

/// Where programs start: 3 for one a manifest names, 2 for a main file, 1 for a script that can also be run.
fn starts(files: &[File], manifests: &[Manifest]) -> (HashMap<usize, u32>, HashMap<usize, String>) {
    let at: HashMap<&str, usize> = files.iter().enumerate().map(|(i, f)| (f.path.as_str(), i)).collect();
    let (mut rank, mut names) = (HashMap::new(), HashMap::new());
    let mut start = |i: usize, name: &str| {
        rank.insert(i, 3);
        names.entry(i).or_insert_with(|| name.to_string());
    };
    // Tools for building the project itself are not where a newcomer starts.
    let helper = |path: &str| path.split('/').any(|d| matches!(d, "scripts" | "script" | "tools" | "ci" | "build" | "hack" | "packaging" | "release" | "utils" | "xtask"));
    for m in manifests.iter().filter(|m| !helper(&m.dir)) {
        if m.file == "Cargo.toml" && !m.name.is_empty() {
            if let Some(i) = at.get(join(&m.dir, "src/main.rs").as_str()) {
                start(*i, &m.name);
            }
            let bins = join(&m.dir, "src/bin");
            for (i, f) in files.iter().enumerate().filter(|(_, f)| parent(&f.path) == bins) {
                start(i, stem(&f.path));
            }
        }
        for (name, path) in &m.bins {
            let path = join(&m.dir, path);
            let bare = path.rsplit_once('.').map_or(path.as_str(), |p| p.0).to_string();
            let source = ["dist/", "build/", "lib/", "out/"].iter().find_map(|d| bare.contains(d).then(|| bare.replacen(d, "src/", 1)));
            let tries = [Some(path.clone()), Some(bare.clone()), source, Some(join("src", &bare))].into_iter().flatten();
            let ends = ["", ".ts", ".js", ".mjs", ".tsx", ".py", "/__init__.py", "/index.ts"];
            let found = tries.flat_map(|p| ends.map(|e| format!("{p}{e}"))).find_map(|p| at.get(p.as_str()));
            if let Some(i) = found {
                start(*i, name);
            }
        }
    }
    for (i, f) in files.iter().enumerate().filter(|(_, f)| f.scan.starts) {
        let main = matches!(stem(&f.path).to_lowercase().as_str(), "main" | "__main__" | "index" | "app" | "server" | "cli" | "program" | "application")
            || matches!(f.lang, Lang::Go | Lang::Jvm | Lang::Swift | Lang::C | Lang::Zig);
        rank.entry(i).or_insert(if main && !helper(parent(&f.path)) { 2 } else { 1 });
    }
    (rank, names)
}

struct Arrow {
    from: usize,
    to: usize,
    weight: usize,
    back: usize,
    /// Only web calls join them.
    web: bool,
    /// The weakest link of a loop.
    closes: bool,
}

type Weights = HashMap<(usize, usize), usize>;

/// Few enough to read: for every part what it needs most and who needs it most, then the strongest of the rest.
/// Parts from `own` on are neighbours. Gives the arrows, the parts nearly everybody uses, and how many links are not drawn.
fn choose(n: usize, own: usize, w: &Weights, web: &HashSet<(usize, usize)>, rest_of: &[bool], sizes: &[usize], first: &[usize]) -> (Vec<Arrow>, Vec<usize>, usize) {
    let mut into: Vec<Vec<usize>> = vec![vec![]; n];
    let mut outof: Vec<Vec<usize>> = vec![vec![]; n];
    let weight = |a: usize, b: usize| w.get(&(a, b)).copied().unwrap_or(0);
    for (a, b) in w.keys() {
        into[*b].push(*a);
        outof[*a].push(*b);
    }
    for (x, from) in into.iter_mut().enumerate() {
        from.sort_by_key(|a| (std::cmp::Reverse(weight(*a, x)), *a));
    }
    for (x, to) in outof.iter_mut().enumerate() {
        to.sort_by_key(|b| (std::cmp::Reverse(weight(x, *b)), *b));
    }
    /// The stronger of the two directions between a pair.
    fn leads(w: &Weights, a: usize, b: usize) -> bool {
        let (there, back) = (w.get(&(a, b)).copied().unwrap_or(0), w.get(&(b, a)).copied().unwrap_or(0));
        there > back || (there == back && a < b)
    }
    // What nearly everybody uses would draw a star of arrows that says nothing. It gets two, and a word in the report.
    let hubs: Vec<usize> = (0..n).filter(|b| into[*b].iter().filter(|a| leads(w, **a, *b)).count() >= 6.max(n * 6 / 10)).collect();
    let mut kept: HashSet<(usize, usize)> = HashSet::new();
    // What is left of a folder is a mixed bag. Its arrows are true but say little, so they come last.
    let plain = |a: usize, b: usize| !rest_of[a] && !rest_of[b];
    // One file of twenty is a detail, not how two parts belong together.
    let real = |a: usize, b: usize| plain(a, b) && (weight(a, b) > 1 || sizes[a] <= 8);
    for (a, to) in outof.iter().enumerate() {
        let own: Vec<usize> = to.iter().copied().filter(|b| leads(w, a, *b) && !hubs.contains(b)).collect();
        kept.extend(own.iter().find(|b| real(a, **b)).map(|b| (a, *b)));
    }
    for (b, from) in into.iter().enumerate() {
        let most = if hubs.contains(&b) { 2 } else { 1 };
        kept.extend(from.iter().filter(|a| leads(w, **a, b) && real(**a, b)).take(most).map(|a| (*a, b)));
    }
    kept.extend(web.iter().filter(|(a, b)| weight(*a, *b) > 0));
    let sent: Vec<f64> = (0..n).map(|a| outof[a].iter().map(|b| weight(a, *b)).sum::<usize>().max(1) as f64).collect();
    let got: Vec<f64> = (0..n).map(|b| into[b].iter().map(|a| weight(*a, b)).sum::<usize>().max(1) as f64).collect();
    let mut rest: Vec<(f64, usize, usize)> = w
        .iter()
        .filter(|((a, b), _)| *a < own && *b < own && leads(w, *a, *b) && !kept.contains(&(*a, *b)) && !hubs.contains(b))
        .map(|((a, b), c)| (*c as f64 * (*c as f64 / sent[*a] + *c as f64 / got[*b]) * if plain(*a, *b) { 1.0 } else { 0.3 }, *a, *b))
        .collect();
    rest.sort_by(|x, y| y.0.total_cmp(&x.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    let most = (own * 13 / 10).clamp(6, 22);
    for (score, a, b) in rest {
        if kept.len() >= most || score < 1.0 {
            break;
        }
        // The way over a third part already tells it.
        let around = (0..n).any(|m| kept.contains(&(a, m)) && kept.contains(&(m, b)));
        let detail = weight(a, b) == 1 && sizes[a] > 8;
        if !detail && (!around || score > 8.0) {
            kept.insert((a, b));
        }
    }
    // Nobody stands alone who is not alone.
    for x in 0..n {
        if !kept.iter().any(|(a, b)| *a == x || *b == x) {
            let to = outof[x].first().map(|b| (x, *b));
            let from = into[x].first().map(|a| (*a, x));
            kept.extend(to.into_iter().chain(from).max_by_key(|p| weight(p.0, p.1)));
        }
    }
    let mut arrows: Vec<Arrow> = kept
        .iter()
        .map(|&(a, b)| {
            let back = weight(b, a);
            let both = back >= 2 && back * 5 >= weight(a, b);
            Arrow { from: a, to: b, weight: weight(a, b), back: if both { back } else { 0 }, web: web.contains(&(a, b)), closes: false }
        })
        .collect();
    arrows.sort_by_key(|a| (std::cmp::Reverse(a.weight), a.from, a.to));
    // Going from strong to weak, one that leads back to where it came from is the weakest of its loop. Where the program
    // starts is never the end of one, and a loop through a neighbour is not this part's own.
    arrows.sort_by_key(|a| (a.from.max(a.to) >= own, !first.contains(&a.from), std::cmp::Reverse(a.weight), a.from, a.to));
    let count = arrows.iter().filter(|a| a.from.max(a.to) < own).count();
    close_loops(n, &mut arrows[..count]);
    let pairs = w.keys().filter(|(a, b)| leads(w, *a, *b)).count();
    let hidden = pairs.saturating_sub(arrows.len());
    (arrows, hubs, hidden)
}

/// Marks every arrow that leads back to where it came from over the ones before it.
fn close_loops(n: usize, arrows: &mut [Arrow]) {
    let mut next: Vec<Vec<usize>> = vec![vec![]; n];
    for a in arrows.iter_mut() {
        let (mut seen, mut stack) = (vec![false; n], vec![a.to]);
        while let Some(x) = stack.pop() {
            if !std::mem::replace(&mut seen[x], true) {
                stack.extend(&next[x]);
            }
        }
        if seen[a.from] { a.closes = true } else { next[a.from].push(a.to) }
    }
}

/// An outside service with a box: its name, whether it stores things, and which parts use it in how many files.
type Outside = (String, bool, Vec<(usize, usize)>);

fn services(outside: &[(usize, &'static Service)], home: &HashMap<usize, usize>) -> Vec<Outside> {
    let mut by: BTreeMap<&str, (bool, BTreeMap<usize, usize>)> = BTreeMap::new();
    for (f, s) in outside {
        if let Some(p) = home.get(f) {
            *by.entry(s.name).or_insert((s.stores, BTreeMap::new())).1.entry(*p).or_default() += 1;
        }
    }
    let mut all: Vec<Outside> = by
        .into_iter()
        .map(|(name, (stores, users))| {
            let mut users: Vec<(usize, usize)> = users.into_iter().collect();
            users.sort_by_key(|u| (std::cmp::Reverse(u.1), u.0));
            (name.to_string(), stores, users)
        })
        .collect();
    all.sort_by_key(|s| (std::cmp::Reverse(s.2.iter().map(|u| u.1).sum::<usize>()), !s.1));
    // One part that can talk to a dozen services is one box, not a dozen.
    let mut single: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (k, s) in all.iter().enumerate().filter(|(_, s)| s.2.len() == 1) {
        single.entry(s.2[0].0).or_default().push(k);
    }
    if let Some((part, many)) = single.into_iter().filter(|(_, m)| m.len() > 3).max_by_key(|(_, m)| m.len()) {
        let names: Vec<&str> = many.iter().take(3).map(|k| all[*k].0.as_str()).collect();
        let stores = many.iter().filter(|k| all[**k].1).count() * 2 > many.len();
        let one = (format!("{} and {} more", names.join(", "), many.len() - names.len()), stores, vec![(part, many.len())]);
        let mut kept: Vec<Outside> = all.iter().enumerate().filter(|(k, _)| !many.contains(k)).map(|(_, s)| s.clone()).collect();
        kept.insert(0, one);
        all = kept;
    }
    all.truncate(4);
    all
}

fn thousands(n: u64) -> String {
    match n {
        0..1000 => n.to_string(),
        1000..100_000 => format!("{:.1}k", n as f64 / 1000.0).replace(".0k", "k"),
        _ => format!("{}k", n / 1000),
    }
}

fn quote(words: &str) -> String {
    let special = ["->", "=>", "--", "..>", ":", "[", "]", "\"", "\n", "#", "//"].iter().any(|s| words.contains(s));
    if special || words.starts_with(['!', '?', '=', '*', '-']) { format!("\"{}\"", words.replace('"', "\\\"").replace('\n', "\\n")) } else { words.into() }
}

fn slug(name: &str) -> String {
    let flat: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    flat.split('-').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")
}

struct Whole {
    found: Found,
    links: Links,
    starts: HashMap<usize, u32>,
    programs: HashMap<usize, String>,
    project: String,
}

/// Draws the folder, or one part of it. Reads only. The same folder and part always give the same picture, so a box can
/// stand for `map(folder, Some(its name))`.
#[cfg(test)]
pub fn map(folder: &Path, deeper: Option<&str>) -> Result<Picture, String> {
    levels(folder, deeper, 1, None)
}
/// The same with what is inside the parts, in their boxes: `level` 2 opens every part once. With `within`, the id of the box
/// of that one part, all of it goes in there.
pub fn levels(folder: &Path, deeper: Option<&str>, level: usize, within: Option<&str>) -> Result<Picture, String> {
    let began = Instant::now();
    let folder = folder.canonicalize().map_err(|_| format!("There is no folder {}", folder.display()))?;
    if !folder.is_dir() {
        return Err(format!("{} is a file. Give the folder of a project.", folder.display()));
    }
    let found = walk(&folder);
    if found.files.is_empty() {
        return Err(format!("No code in {} in a language I can read.", folder.display()));
    }
    let links = resolve::links(&found.files, &found.manifests);
    let (mut starts, mut programs) = starts(&found.files, &found.manifests);
    // A front door of a few lines that hands over to main.py: the program is main.py.
    for (door, _) in starts.clone().into_iter().filter(|(f, rank)| *rank == 3 && found.files[*f].scan.lines < 100) {
        let named = |f: &usize| matches!(stem(&found.files[*f].path).to_lowercase().as_str(), "main" | "cli" | "app" | "run" | "__main__" | "index");
        if let Some((_, to)) = links.uses.iter().find(|(a, b)| *a == door && named(b) && found.files[*b].scan.lines > 100) {
            starts.extend([(door, 2), (*to, 3)]);
            if let Some(name) = programs.remove(&door) {
                programs.insert(*to, name);
            }
        }
    }
    let folder_name = folder.file_name().map_or("project".into(), |n| n.to_string_lossy().into_owned());
    let named = found.manifests.iter().find(|m| m.dir.is_empty() && !m.name.is_empty()).map(|m| last(&m.name).to_string());
    // haystack is what people call it, haystack-ai is what the package had to be called.
    let says = |n: &String| !n.to_lowercase().starts_with(&folder_name.to_lowercase()) && !matches!(n.as_str(), "root" | "monorepo" | "workspace" | "app" | "project");
    let project = named.filter(says).unwrap_or(folder_name.clone());
    let whole = Whole { found, links, starts, programs, project };
    let all: Vec<usize> = (0..whole.found.files.len()).collect();
    let parts_of = |which: &[usize], project: &str| {
        group(&Input { files: &whole.found.files, which, manifests: &whole.found.manifests, uses: &whole.links.uses, project, starts: &whole.starts })
    };
    let grouped = parts_of(&all, &whole.project);
    // Each part again as a picture of its own, without what is around it: that stands around its box already.
    fn inside(whole: &Whole, parts: &[Part], ids: &[String], level: usize, depth: usize, parts_of: &dyn Fn(&[usize], &str) -> group::Grouped) -> Vec<String> {
        let mut out = vec![];
        for (p, id) in parts.iter().zip(ids).filter(|_| level > 1) {
            let grouped = parts_of(&p.files, &p.name);
            if p.files.len() < 4 || grouped.parts.len() < 2 {
                continue;
            }
            let inner = grouped.parts.clone();
            let picture = write_down(whole, grouped, Some((&p.name, &[], &p.files)), Some(id));
            let indent = "  ".repeat(depth);
            out.push(format!("{indent}inside {id}:"));
            out.extend(picture.chalk.lines().map(|l| format!("{indent}  {l}")));
            out.extend(inside(whole, &inner, &picture.ids, level - 1, depth + 1, parts_of));
        }
        out
    }
    let (parts, mut picture) = match deeper {
        None => (grouped.parts.clone(), write_down(&whole, grouped, None, None)),
        Some(name) => {
            let (title, files) = part_named(&whole, &grouped.parts, name)?;
            let own = parts_of(&files, &title);
            // What is around a part stands around its box already.
            let around: &[Part] = if within.is_some() { &[] } else { &grouped.parts };
            (own.parts.clone(), write_down(&whole, own, Some((&title, around, &files)), within))
        }
    };
    if let Some(id) = within {
        let lines = picture.chalk.lines().map(|l| format!("  {l}"));
        picture.chalk = [format!("inside {id}:")].into_iter().chain(lines).collect::<Vec<_>>().join("\n");
    }
    let deep = inside(&whole, &parts, &picture.ids, level, usize::from(within.is_some()), &parts_of);
    if !deep.is_empty() {
        picture.chalk = format!("{}\n{}", picture.chalk, deep.join("\n"));
    }
    picture.seconds = began.elapsed().as_secs_f64();
    picture.report = format!("Read {} files in {:.2} s. {}", picture.files, picture.seconds, picture.report);
    Ok(picture)
}

/// `map <folder> [--deeper <part>] [--level 2]`: the picture on stdout, and what a model needs to explain it on stderr.
/// None when something else was asked. A board that is called map can still be opened as ./map.
pub fn command() -> Option<ExitCode> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("map") {
        return None;
    }
    let (mut folder, mut deeper, mut level) = (None, None, 1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--deeper" => deeper = args.next(),
            "--level" => level = args.next().and_then(|n| n.parse().ok()).unwrap_or(2),
            _ if a.starts_with("--") => {
                eprintln!("There is no option {a}. Use: {} map <folder> [--deeper <part>] [--level 2]", crate::name::PROGRAM);
                return Some(ExitCode::FAILURE);
            }
            _ => folder = Some(a),
        }
    }
    Some(match levels(Path::new(folder.as_deref().unwrap_or(".")), deeper.as_deref(), level, None) {
        Ok(p) => {
            println!("{}", p.chalk);
            eprintln!("\n{}", p.report);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    })
}

/// Finds a part by its name in the picture, by its folder, or by the name of any folder.
fn part_named(whole: &Whole, parts: &[Part], name: &str) -> Result<(String, Vec<usize>), String> {
    let wanted = name.trim().trim_matches(['"', '/']).trim_start_matches("./");
    let files = &whole.found.files;
    let below = |dir: &str| -> Vec<usize> {
        let start = format!("{dir}/");
        (0..files.len()).filter(|f| files[*f].path.starts_with(&start)).collect()
    };
    let same = |p: &&Part| p.name.eq_ignore_ascii_case(wanted) || slug(&p.name) == slug(wanted);
    let exact = || parts.iter().find(same).map(|p| (p.name.clone(), p.files.clone()));
    let folder = || Some((last(wanted).to_string(), below(wanted))).filter(|f| !f.1.is_empty());
    let section = || {
        let s = parts.iter().find_map(|p| p.section.clone().filter(|s| s.eq_ignore_ascii_case(wanted)))?;
        let inside = parts.iter().filter(|p| p.section.as_ref() == Some(&s)).flat_map(|p| p.files.clone()).collect();
        Some((s, inside))
    };
    let any = || {
        let mut dirs: HashSet<&str> = HashSet::new();
        for f in files {
            let mut d = parent(&f.path);
            while !d.is_empty() && dirs.insert(d) {
                d = parent(d);
            }
        }
        let fits = |d: &&str| last(d).eq_ignore_ascii_case(wanted) || human(last(d), &whole.project).eq_ignore_ascii_case(wanted);
        let d = dirs.into_iter().filter(fits).min_by_key(|d| (d.matches('/').count(), *d))?;
        Some((human(last(d), &whole.project), below(d)))
    };
    match exact().or_else(folder).or_else(section).or_else(any) {
        Some((title, inside)) if inside.len() == 1 => Err(format!("{title} is one file, {}. Read it instead.", files[inside[0]].path)),
        Some(f) => Ok(f),
        None => {
            let names: Vec<&str> = parts.iter().map(|p| p.name.as_str()).collect();
            Err(format!("There is no part \"{name}\". Give a folder, or one of: {}", names.join(", ")))
        }
    }
}

struct Drawn {
    id: String,
    name: String,
    /// The name with the folder under it.
    words: String,
    shape: Option<&'static str>,
    dashed: bool,
    section: Option<String>,
}
struct Line {
    from: usize,
    to: usize,
    sign: &'static str,
    label: Option<&'static str>,
}

/// `within` is the box that all of it goes into.
fn write_down(whole: &Whole, grouped: group::Grouped, inside: Option<(&str, &[Part], &[usize])>, within: Option<&str>) -> Picture {
    let parts = grouped.parts;
    let homes = |parts: &[Part]| -> HashMap<usize, usize> { parts.iter().enumerate().flat_map(|(k, p)| p.files.iter().map(move |f| (*f, k))).collect() };
    let mut home = homes(&parts);
    let own_home = home.clone();
    // When one part is opened, its strongest neighbours stand around it.
    let mut around: Vec<String> = vec![];
    if let Some((_, outer, own)) = inside {
        let own: HashSet<usize> = own.iter().copied().collect();
        let out_home = homes(outer);
        let mut count: BTreeMap<usize, usize> = BTreeMap::new();
        for (a, b) in &whole.links.uses {
            let other = match (own.contains(a), own.contains(b)) {
                (true, false) => b,
                (false, true) => a,
                _ => continue,
            };
            if let Some(o) = out_home.get(other) {
                *count.entry(*o).or_default() += 1;
            }
        }
        let mut top: Vec<(usize, usize)> = count.into_iter().collect();
        top.sort_by_key(|t| (std::cmp::Reverse(t.1), t.0));
        for (o, _) in top.into_iter().take(4) {
            let k = parts.len() + around.len();
            home.extend(outer[o].files.iter().filter(|f| !own.contains(f)).map(|f| (*f, k)));
            around.push(outer[o].name.clone());
        }
    }
    let n = parts.len() + around.len();

    // How many files of one part use another part.
    let pair = |a: &usize, b: &usize| {
        let (x, y) = (*home.get(a)?, *home.get(b)?);
        (x != y && (x < parts.len() || y < parts.len())).then_some((x, y))
    };
    let mut users: HashMap<(usize, usize), HashSet<usize>> = HashMap::new();
    let mut asked: HashMap<usize, usize> = HashMap::new();
    for (a, b) in &whole.links.uses {
        *asked.entry(*b).or_default() += 1;
        if let Some(p) = pair(a, b) {
            users.entry(p).or_default().insert(*a);
        }
    }
    let mut web: HashSet<(usize, usize)> = HashSet::new();
    for (a, b) in &whole.links.calls {
        if let Some(p) = pair(a, b) {
            if !users.contains_key(&p) || web.contains(&p) {
                web.insert(p);
                users.entry(p).or_default().insert(*a);
            }
        }
    }
    let w: Weights = users.iter().map(|(k, v)| (*k, v.len())).collect();
    // Up to three places where it starts.
    let best = parts.iter().map(|p| p.start).max().unwrap_or(0);
    let mut first: Vec<usize> = (0..parts.len()).filter(|k| parts[*k].start == best && best >= 2).collect();
    first.sort_by_key(|k| std::cmp::Reverse(parts[*k].lines));
    first.truncate(3);
    // Neighbours are a mixed bag too: one arrow each, to show where they join on.
    let rest_of: Vec<bool> = (0..n).map(|k| parts.get(k).is_none_or(|p| p.rest)).collect();
    let sizes: Vec<usize> = (0..n).map(|k| parts.get(k).map_or(0, |p| p.files.len())).collect();
    let (arrows, hubs, hidden) = choose(n, parts.len(), &w, &web, &rest_of, &sizes, &first);

    let mut taken: HashSet<String> = parts.iter().filter_map(|p| p.section.as_deref()).map(slug).collect();
    let mut id = |name: &str| {
        let base = within.map_or(String::new(), |w| format!("{}-", w.chars().take(26).collect::<String>())) + &slug(name).chars().take(30).collect::<String>();
        let mut id = base.clone();
        let mut k = 2;
        while !taken.insert(id.clone()) {
            id = format!("{base}-{k}");
            k += 1;
        }
        id
    };
    // What one opened part has in front of all its paths goes without saying.
    let common = if inside.is_some() { group::shared_folder(&whole.found.files, &own_home.keys().copied().collect()) } else { String::new() };
    let mut drawn: Vec<Drawn> = vec![];
    for (k, p) in parts.iter().enumerate() {
        // Where it is, under the name, so the files are easy to find. A section already says its folder. For a mixed bag,
        // what is in it says more.
        let known = p.section.as_deref().unwrap_or(&common);
        let within = p.path.strip_prefix(known).map_or(p.path.as_str(), |r| r.trim_start_matches('/'));
        let told = p.holds.first().is_some_and(|h| p.name.to_lowercase().starts_with(&human(h, &whole.project).to_lowercase()));
        let under = match (&p.holds[..], p.rest && !told) {
            ([a, b, c, _, ..], true) => format!("{a}, {b}, {c}..."),
            (some, true) if !some.is_empty() => some.join(", "),
            _ => within.into(),
        };
        let bare = under.rsplit_once('.').map_or(under.as_str(), |u| u.0).trim_end_matches('*');
        let words = if bare.is_empty() || slug(bare) == slug(&p.name) { p.name.clone() } else { format!("{}\n{under}", p.name) };
        drawn.push(Drawn { id: id(&p.name), name: p.name.clone(), words, shape: first.contains(&k).then_some("pill"), dashed: false, section: p.section.clone() });
    }
    for name in &around {
        drawn.push(Drawn { id: id(name), name: name.clone(), words: name.clone(), shape: None, dashed: true, section: None });
    }
    let mut lines: Vec<Line> = arrows
        .iter()
        .map(|a| Line {
            from: a.from,
            to: a.to,
            sign: if a.closes { "..>" } else if a.back > 0 { "<->" } else { "->" },
            label: if a.web { Some("HTTP") } else if a.closes { Some("loop") } else { None },
        })
        .collect();
    for (name, stores, by) in services(&whole.links.outside, &own_home).into_iter().filter(|_| within.is_none()) {
        let to = drawn.len();
        let second = |u: &(usize, usize)| u.1 * 2 >= by[0].1;
        lines.extend(by.iter().take(2).filter(|u| second(u)).map(|u| Line { from: u.0, to, sign: "->", label: None }));
        drawn.push(Drawn { id: id(&name), words: name.clone(), name, shape: Some(if stores { "cylinder" } else { "ellipse" }), dashed: false, section: None });
    }
    let title = inside.map_or(whole.project.clone(), |i| format!("{}: {}", whole.project, i.0));
    let order = reading_order(drawn.len(), &lines, &first);
    let links = Counted { weights: &w, hubs: &hubs, hidden, arrows: &arrows, asked: &asked };
    Picture {
        chalk: chalk(within.is_none().then_some(&title), &drawn, &order, &lines),
        ids: drawn.iter().take(parts.len()).map(|d| d.id.clone()).collect(),
        report: report(whole, &parts, &drawn, &links, &grouped.left, inside.is_some()),
        boxes: drawn.len(),
        files: parts.iter().map(|p| p.files.len()).sum::<usize>() + grouped.left.len(),
        title,
        seconds: 0.0,
    }
}

/// Along the arrows from where the program starts, so the board can lay it out from left to right.
fn reading_order(n: usize, lines: &[Line], first: &[usize]) -> Vec<usize> {
    let mut asked = vec![0; n];
    lines.iter().for_each(|l| asked[l.to] += 1);
    let mut roots: Vec<usize> = first.to_vec();
    let mut rest: Vec<usize> = (0..n).filter(|k| !first.contains(k)).collect();
    rest.sort_by_key(|k| (asked[*k], *k));
    roots.extend(rest);
    let (mut out, mut seen) = (vec![], vec![false; n]);
    let mut queue: std::collections::VecDeque<usize> = Default::default();
    for r in roots {
        queue.push_back(r);
        while let Some(k) = queue.pop_front() {
            if !std::mem::replace(&mut seen[k], true) {
                out.push(k);
                queue.extend(lines.iter().filter(|l| l.from == k).map(|l| l.to));
            }
        }
    }
    out
}

fn sections<'a>(drawn: &'a [Drawn], order: &[usize]) -> Vec<(Option<&'a String>, Vec<usize>)> {
    let mut out: Vec<(Option<&String>, Vec<usize>)> = vec![];
    for k in order {
        let s = drawn[*k].section.as_ref();
        match out.iter_mut().find(|o| o.0 == s) {
            Some(o) => o.1.push(*k),
            None => out.push((s, vec![*k])),
        }
    }
    out
}

fn legend(drawn: &[Drawn]) -> &'static str {
    if drawn.iter().any(|d| d.shape == Some("pill")) {
        "Arrows point to what a part uses. A pill is a start."
    } else {
        "Arrows point to what a part uses."
    }
}

fn chalk(title: Option<&String>, drawn: &[Drawn], order: &[usize], lines: &[Line]) -> String {
    let mut out: Vec<String> = title.iter().map(|t| format!("# {t}")).collect();
    // An item with a folder under its name goes by its id, everything else by its words.
    let call = |k: usize| if drawn[k].words == drawn[k].name { quote(&drawn[k].name) } else { drawn[k].id.clone() };
    for (section, own) in sections(drawn, order) {
        out.extend(section.map(|s| format!("{}:", quote(s))));
        for k in own {
            let d = &drawn[k];
            let mut how: Vec<String> = vec![];
            how.extend((d.words != d.name).then(|| format!("id={}", d.id)));
            how.extend(d.shape.map(|s| if s == "cylinder" { "db".into() } else { s.to_string() }));
            how.extend(d.dashed.then(|| "dashed".to_string()));
            let how = if how.is_empty() { String::new() } else { format!(" [{}]", how.join(", ")) };
            out.push(format!("{}{}{how}", if section.is_some() { "  " } else { "" }, quote(&d.words)));
        }
    }
    for l in lines {
        out.push(format!("{} {} {}{}", call(l.from), l.sign, call(l.to), l.label.map_or(String::new(), |l| format!(": {l}"))));
    }
    out.extend(title.map(|_| format!("{} [text, small]", legend(drawn))));
    out.join("\n")
}

struct Counted<'a> {
    weights: &'a Weights,
    hubs: &'a [usize],
    hidden: usize,
    arrows: &'a [Arrow],
    /// How many files use a file.
    asked: &'a HashMap<usize, usize>,
}

fn report(whole: &Whole, parts: &[Part], drawn: &[Drawn], links: &Counted, left: &[usize], opened: bool) -> String {
    let files = &whole.found.files;
    let mut out: Vec<String> = vec![];
    let mut tongues: BTreeMap<&str, u64> = BTreeMap::new();
    for f in parts.iter().flat_map(|p| &p.files).chain(left) {
        *tongues.entry(files[*f].tongue).or_default() += files[*f].scan.lines as u64;
    }
    let total: u64 = tongues.values().sum();
    let mut tongues: Vec<(&str, u64)> = tongues.into_iter().filter(|t| t.1 * 50 >= total).collect();
    tongues.sort_by_key(|t| std::cmp::Reverse(t.1));
    let spoken: Vec<String> = tongues.iter().take(5).map(|(t, n)| format!("{t} {}", thousands(*n))).collect();
    out.push(format!("{} lines: {}.", thousands(total), spoken.join(", ")));
    if !opened {
        let about = whole.found.manifests.iter().find(|m| m.dir.is_empty() && !m.about.is_empty()).map(|m| m.about.clone());
        let about = about.or_else(|| whole.found.readmes.iter().find(|r| r.0.is_empty()).map(|r| r.1.clone())).unwrap_or_default();
        if !about.is_empty() {
            out.push(format!("It says of itself: \"{}\"", cut(&about, 140)));
        }
    }
    let mut starts: Vec<usize> = parts.iter().flat_map(|p| &p.files).copied().filter(|f| whole.starts.get(f).is_some_and(|r| *r >= 2)).collect();
    starts.sort_by_key(|f| (std::cmp::Reverse(whole.starts[f]), files[*f].path.matches('/').count(), std::cmp::Reverse(files[*f].scan.lines)));
    if !starts.is_empty() {
        let name = |f: &usize| whole.programs.get(f).map_or(files[*f].path.clone(), |n| format!("{} ({n})", files[*f].path));
        let list: Vec<String> = starts.iter().take(4).map(name).collect();
        let more = if starts.len() > 4 { format!(" and {} more", starts.len() - 4) } else { String::new() };
        out.push(format!("Starts at: {}{more}", list.join(", ")));
    }
    out.push("Parts: name | folder | files, lines | main files | uses, in how many files | its own words".into());
    // The whole answer stays under 1,500 tokens, so many parts means fewer words for each.
    let (most, open) = if parts.len() > 12 { (50, 2) } else { (90, 3) };
    for (k, p) in parts.iter().enumerate() {
        let mut to: Vec<(usize, usize)> = links.weights.iter().filter(|((a, _), _)| *a == k).map(|((_, b), c)| (*c, *b)).collect();
        to.sort_by_key(|l| (std::cmp::Reverse(l.0), l.1));
        let to: Vec<String> = to.iter().take(3).map(|(c, b)| format!("{} {c}", drawn[*b].name)).collect();
        let about = about(whole, p);
        let mut cells = vec![
            p.name.clone(),
            if p.path.is_empty() { ".".into() } else { p.path.clone() },
            format!("{}, {}", p.files.len(), thousands(p.lines)),
            main_files(files, p, links.asked, &whole.starts, open).join(", "),
            to.join(", "),
        ];
        cells.extend((!about.is_empty()).then(|| format!("\"{}\"", cut(&about, most))));
        out.push(cells.join(" | "));
    }
    let mut routes: Vec<(usize, usize)> = parts.iter().flat_map(|p| &p.files).map(|f| (files[*f].scan.routes.len(), *f)).filter(|r| r.0 > 1).collect();
    routes.sort_by_key(|r| (std::cmp::Reverse(r.0), r.1));
    let mut say = |start: &str, list: Vec<String>, by: &str| {
        if !list.is_empty() {
            out.push(format!("{start}: {}", list.join(by)));
        }
    };
    let name = |k: usize| drawn[k].name.as_str();
    say("Web addresses are answered in", routes.iter().take(3).map(|(n, f)| format!("{} ({n})", files[*f].path)).collect(), ", ");
    say("Used by most parts, so not every arrow is drawn", links.hubs.iter().map(|h| name(*h).to_string()).collect(), ", ");
    let both = links.arrows.iter().filter(|a| a.back > 0).take(5);
    say("Use each other", both.map(|a| format!("{} and {} ({}, {})", name(a.from), name(a.to), a.weight, a.back)).collect(), "; ");
    let loops = links.arrows.iter().filter(|a| a.closes).take(4);
    say("Closes a loop, dashed", loops.map(|a| format!("{} to {}", name(a.from), name(a.to))).collect(), "; ");
    let mut not: Vec<String> = vec![];
    not.extend((links.hidden > 0).then(|| format!("{} weaker links", links.hidden)));
    if !opened {
        let needs: std::collections::BTreeSet<&String> = whole.found.manifests.iter().flat_map(|m| &m.needs).collect();
        say("Its compose file starts", needs.into_iter().take(5).cloned().collect(), ", ");
        not.extend(whole.found.asides.iter().map(|(k, n)| format!("{n} files of {k}")));
        not.extend((whole.found.made > 0).then(|| format!("{} generated files", whole.found.made)));
    }
    if !left.is_empty() {
        let mut names: Vec<&str> = left.iter().map(|f| files[*f].path.as_str()).collect();
        names.sort_by_key(|n| (n.len(), *n));
        names.truncate(2);
        not.push(format!("{} small files ({}{})", left.len(), names.join(", "), if left.len() > 2 { ", ..." } else { "" }));
    }
    say("Not drawn", not, ", ");
    out.join("\n")
}

fn cut(text: &str, most: usize) -> String {
    let text = text.replace('"', "'");
    if text.chars().count() <= most {
        return text;
    }
    let short: String = text.chars().take(most).collect();
    format!("{}...", short.rsplit_once(' ').map_or(short.as_str(), |s| s.0))
}

/// The files to open first: used by many, long, or where it starts.
fn main_files(files: &[File], p: &Part, asked: &HashMap<usize, usize>, starts: &HashMap<usize, u32>, most_files: usize) -> Vec<String> {
    if p.files.len() == 1 {
        return vec![];
    }
    let count = |f: &usize| asked.get(f).copied().unwrap_or(0) as f64;
    // The names of chat_* files are in their folder, not in one called chat_*.
    let at = if p.path.ends_with('*') { parent(&p.path) } else { &p.path };
    let (most, long) = p.files.iter().fold((1.0f64, 1.0f64), |m, f| (m.0.max(count(f)), m.1.max(files[*f].scan.lines as f64)));
    let score = |f: &usize| {
        let plain = matches!(stem(&files[*f].path), "mod" | "__init__" | "index" | "lib");
        let start = if starts.get(f).is_some_and(|r| *r > 1) { 0.8 } else { 0.0 };
        let s = (count(f) / most).sqrt() + (files[*f].scan.lines as f64 / long).sqrt() + start;
        if plain { s * 0.4 } else { s }
    };
    let mut best: Vec<(f64, usize)> = p.files.iter().map(|f| (score(f), *f)).collect();
    best.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let short = |f: usize| {
        let path = &files[f].path;
        let rest = path.strip_prefix(at).and_then(|r| r.strip_prefix('/')).unwrap_or(if at.is_empty() { path } else { last(path) });
        rest.strip_prefix("src/").unwrap_or(rest).to_string()
    };
    best.into_iter().take(most_files).map(|(_, f)| short(f)).collect()
}

/// What a part says about itself: its manifest, the first line of its main file, or its README.
fn about(whole: &Whole, p: &Part) -> String {
    let files = &whole.found.files;
    if let [one] = p.files[..] {
        return files[one].scan.about.clone();
    }
    if p.path.is_empty() || p.rest {
        return String::new();
    }
    // One sentence that every package of a project repeats says nothing about this one.
    let same = |about: &str| whole.found.manifests.iter().filter(|m| m.about == about).count() > 1;
    let manifest = whole.found.manifests.iter().find(|m| m.dir == p.path && !m.about.is_empty() && !same(&m.about)).map(|m| m.about.clone());
    let src = join(&p.path, "src");
    let says = |f: &&usize| !files[**f].scan.about.is_empty();
    let heads = ["lib.rs", "mod.rs", "main.rs", "__init__.py", "root.zig", "main.zig", "doc.go"];
    let head = |f: &&usize| {
        let (dir, name) = (parent(&files[**f].path), last(&files[**f].path));
        (dir == p.path || dir == src) && (heads.contains(&name) || files[**f].lang == Lang::Go || stem(name) == last(&p.path))
    };
    manifest
        .or_else(|| p.files.iter().filter(head).find(says).map(|f| files[*f].scan.about.clone()))
        .or_else(|| whole.found.readmes.iter().find(|r| r.0 == p.path).map(|r| r.1.clone()))
        .unwrap_or_default()
}
