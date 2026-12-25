//! Puts files into 10 to 20 parts a person can hold in their head. It starts with one part, the whole project, and keeps
//! pulling the most important folder out of the biggest part that is left, until the picture is full.

use super::resolve::{File, Manifest, join, last, parent, stem, within};
use super::scan::Lang;
use std::collections::{HashMap, HashSet};

/// How many parts to aim for, and how many are enough when nothing big is hidden any more.
pub const FULL: usize = 16;
const ENOUGH: usize = 10;

struct Node {
    path: String,
    dirs: Vec<usize>,
    files: Vec<usize>,
    /// All files below.
    all: Vec<usize>,
    lines: u64,
    package: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Unit {
    Dir(usize),
    File(usize),
}

struct Pile {
    /// The folder as it is named, and the one whose contents can be pulled out.
    node: usize,
    open: usize,
    units: Vec<Unit>,
    files: HashSet<usize>,
    /// Something was pulled out of it.
    opened: bool,
    /// The file, when it is only one.
    file: Option<usize>,
    depth: u32,
    up: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Part {
    pub name: String,
    pub path: String,
    pub files: Vec<usize>,
    pub lines: u64,
    pub section: Option<String>,
    /// Rank as the place where the program starts: 0 is no start.
    pub start: u32,
    /// What is left of a folder after its big parts got boxes of their own, and the biggest things in it.
    pub rest: bool,
    pub holds: Vec<String>,
}

pub struct Grouped {
    pub parts: Vec<Part>,
    /// Files too small and unconnected to draw.
    pub left: Vec<usize>,
}

const PLAIN: &[&str] = &["src", "lib", "libs", "source", "sources", "app", "apps", "packages", "crates", "main", "java", "kotlin", "pkg", "internal", "python", "modules", "cmd", "code"];
fn is_plain(name: &str) -> bool {
    PLAIN.contains(&name.to_lowercase().as_str())
}

/// "document_stores" is "Document stores", and "ast-grep-core" in ast-grep is "Core".
pub fn human(name: &str, project: &str) -> String {
    let flat = |s: &str| s.to_lowercase().replace(['-', '.', ' '], "_");
    let (low, own) = (flat(name), flat(project));
    let own = if low.starts_with("src_") { "src".into() } else { own };
    let short = low.strip_prefix(&own).map(|r| r.trim_start_matches('_')).filter(|r| r.len() > 1 && !own.is_empty());
    let name = short.map_or(name, |r| &name[name.len() - r.len()..]).trim_end_matches('*');
    let mut words: Vec<String> = vec![String::new()];
    let mut before = ' ';
    for c in name.chars() {
        if "-_. ".contains(c) {
            words.push(String::new());
        } else {
            if c.is_uppercase() && before.is_lowercase() {
                words.push(String::new());
            }
            words.last_mut().unwrap().push(c);
        }
        before = c;
    }
    const SHORT: &[&str] = &[
        "api", "cli", "lsp", "ui", "db", "http", "io", "sdk", "mcp", "napi", "ast", "hir", "llm", "gpu", "cpu", "sql", "css", "html", "json", "yaml",
        "ai", "id", "url", "tui", "rpc", "tls", "ssh", "aws", "s3", "tf", "mlx", "cuda", "hip", "jwt", "oauth", "pdf", "csv", "xml", "vm", "os", "php", "ir", "gui",
        "web3", "tp", "amps", "wasm", "ocr", "tts", "npu", "fs", "tcp", "udp", "dns", "asr", "rag", "qa", "ssd", "ane",
    ];
    let mut out: Vec<String> = vec![];
    for (n, w) in words.iter().filter(|w| !w.is_empty()).enumerate() {
        let low = w.to_lowercase();
        out.push(if SHORT.contains(&low.as_str()) && low != "amps" {
            low.to_uppercase()
        } else if n == 0 {
            low.chars().take(1).flat_map(char::to_uppercase).chain(low.chars().skip(1)).collect()
        } else {
            low
        });
    }
    if out.is_empty() { name.to_string() } else { out.join(" ").chars().take(32).collect() }
}

pub struct Input<'a> {
    pub files: &'a [File],
    /// Which files to group: all, or those of one part.
    pub which: &'a [usize],
    pub manifests: &'a [Manifest],
    pub uses: &'a [(usize, usize)],
    pub project: &'a str,
    pub starts: &'a HashMap<usize, u32>,
}

pub fn group(input: &Input) -> Grouped {
    let files = input.files;
    let nodes = tree(input);
    let whole: u64 = nodes[0].lines.max(1);
    let share = |lines: u64| lines as f64 / whole as f64;
    let packages = nodes.iter().filter(|n| n.package).count();
    let mut asked: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut uses: HashMap<usize, Vec<usize>> = HashMap::new();
    let which: HashSet<usize> = input.which.iter().copied().collect();
    for (a, b) in input.uses.iter().filter(|(a, b)| which.contains(a) && which.contains(b)) {
        asked.entry(*b).or_default().push(*a);
        uses.entry(*a).or_default().push(*b);
    }
    let unit_files = |u: Unit| match u {
        Unit::Dir(n) => nodes[n].all.clone(),
        Unit::File(f) => vec![f],
    };
    let unit_lines = |u: Unit| match u {
        Unit::Dir(n) => nodes[n].lines,
        Unit::File(f) => files[f].scan.lines as u64,
    };
    // How many files outside a unit use something in it.
    let mut wanted: HashMap<Unit, usize> = HashMap::new();
    let mut wanted_by = |u: Unit| {
        *wanted.entry(u).or_insert_with(|| {
            let own = unit_files(u);
            let set: HashSet<usize> = own.iter().copied().collect();
            own.iter().flat_map(|f| asked.get(f).into_iter().flatten()).filter(|a| !set.contains(a)).collect::<HashSet<_>>().len()
        })
    };
    let open = |node: usize| {
        let mut n = node;
        // Straight through a folder when nearly everything is in one folder inside it.
        while let Some(d) = nodes[n].dirs.iter().find(|d| nodes[**d].lines * 100 >= nodes[n].lines * 95) {
            n = *d;
        }
        n
    };
    let pile = |node: usize, up: Option<usize>, depth: u32| {
        let o = open(node);
        let units = nodes[o].dirs.iter().map(|d| Unit::Dir(*d)).chain(nodes[o].files.iter().map(|f| Unit::File(*f))).collect();
        Pile { node, open: o, units, files: nodes[node].all.iter().copied().collect(), opened: false, file: None, depth, up }
    };
    // Many small things of the same kind, such as plugins or languages, say more as one box.
    // When such a folder is itself what somebody opened, its members are what they want to see.
    let top = open(0);
    let alike: HashSet<usize> = (0..nodes.len()).filter(|n| *n != top && is_family(&nodes, *n, files, &uses)).collect();

    let mut piles = vec![pile(0, None, 0)];
    let standing = |piles: &[Pile]| piles.iter().filter(|p| share(p.files.iter().map(|f| files[*f].scan.lines as u64).sum()) >= 0.004).count();
    // Folders that gave only one file. Those say more in one piece.
    let mut whole_again: HashSet<usize> = HashSet::new();
    loop {
        let count = standing(&piles);
        if count >= FULL && !mend(&mut piles, &mut whole_again, files, input.starts) {
            break;
        }
        let mut best: Option<(f64, usize, Unit)> = None;
        for (k, p) in piles.iter().enumerate() {
            if p.units.len() < 2 && !(p.units.len() == 1 && p.opened) || alike.contains(&p.open) || whole_again.contains(&p.open) || p.file.is_some() {
                continue;
            }
            let rest: u64 = p.units.iter().map(|u| unit_lines(*u)).sum();
            let inside = p.depth > 0 && nodes[p.open].package || nodes[..].iter().any(|n| n.package && !n.path.is_empty() && within(&nodes[p.open].path, &n.path));
            let fair = match (inside, packages) {
                (true, 8..) => 0.15,
                (true, 5..) => 0.5,
                _ => 1.0,
            } * 0.8f64.powi(p.depth as i32);
            let packs = p.units.iter().any(|u| matches!(u, Unit::Dir(n) if nodes[*n].package));
            let mut weight = share(rest).sqrt() * fair;
            if count >= ENOUGH && weight < 0.25 && !packs {
                continue;
            }
            let most = p.units.iter().map(|u| unit_lines(*u)).max().unwrap_or(1).max(1) as f64;
            let mut pick: Option<(f64, Unit)> = None;
            for u in &p.units {
                let (lines, used) = (unit_lines(*u), wanted_by(*u));
                let own = unit_files(*u);
                let start = own.iter().map(|f| input.starts.get(f).copied().unwrap_or(0)).max().unwrap_or(0);
                let known = used as f64 / which.len().max(1) as f64;
                // Where the program starts is worth a box, but not a file of three lines.
                let door = share(lines) > 0.01 && (start >= 3 || matches!(u, Unit::File(f) if files[*f].scan.routes.len() > 2));
                let floor = match u {
                    Unit::Dir(n) if nodes[*n].package => 0.005,
                    Unit::Dir(_) => 0.01,
                    Unit::File(_) => 0.015,
                };
                if share(lines) < floor && (known < 0.08 || share(lines) < 0.008) && !door {
                    continue;
                }
                let score = (lines as f64 / most).sqrt() + known.sqrt() + if door { 2.0 } else { 0.0 };
                let score = if matches!(u, Unit::File(_)) { score * 0.8 } else { score };
                if door {
                    weight += 1.0;
                }
                if pick.is_none_or(|b| score > b.0) {
                    pick = Some((score, *u));
                }
            }
            if let Some((_, u)) = pick {
                if best.is_none_or(|b| weight > b.0) {
                    best = Some((weight, k, u));
                }
            }
        }
        let Some((_, k, u)) = best else {
            if mend(&mut piles, &mut whole_again, files, input.starts) {
                continue;
            }
            break;
        };
        let depth = piles[k].depth + 1;
        let mut new = match u {
            Unit::Dir(n) => pile(n, Some(k), depth),
            Unit::File(f) => Pile { node: piles[k].open, open: piles[k].open, units: vec![], files: HashSet::from([f]), opened: false, file: Some(f), depth, up: Some(k) },
        };
        new.up = Some(k);
        let from = &mut piles[k];
        from.units.retain(|x| *x != u);
        from.opened = true;
        for f in &new.files {
            from.files.remove(f);
        }
        piles.push(new);
    }
    finish(input, &nodes, piles, whole, &asked)
}

/// Puts a file back into its folder when it is the only thing that came out of it, unless it is a way in.
fn mend(piles: &mut Vec<Pile>, whole_again: &mut HashSet<usize>, files: &[File], starts: &HashMap<usize, u32>) -> bool {
    for k in 1..piles.len() {
        let out: Vec<usize> = (0..piles.len()).filter(|c| piles[*c].up == Some(k)).collect();
        let [one] = out[..] else { continue };
        let Some(f) = piles[one].file else { continue };
        let rest: u64 = piles[k].files.iter().map(|f| files[*f].scan.lines as u64).sum();
        if starts.get(&f) == Some(&3) || (files[f].scan.lines as u64) > rest * 3 {
            continue;
        }
        whole_again.insert(piles[k].open);
        piles[k].files.insert(f);
        piles[k].units.push(Unit::File(f));
        piles[k].opened = false;
        piles.remove(one);
        for p in piles.iter_mut() {
            p.up = p.up.map(|u| if u > one { u - 1 } else { u });
        }
        return true;
    }
    false
}

fn tree(input: &Input) -> Vec<Node> {
    let new = |path: &str| Node { path: path.into(), dirs: vec![], files: vec![], all: vec![], lines: 0, package: false };
    let mut nodes = vec![new("")];
    let mut at: HashMap<String, usize> = HashMap::from([(String::new(), 0)]);
    let folders: HashSet<&str> = input.which.iter().map(|f| parent(&input.files[*f].path)).collect();
    for &f in input.which {
        let file = &input.files[f];
        let mut n = 0;
        // map.rs next to a folder map/ is the front of that folder.
        let bare = file.path.rsplit_once('.').map_or(file.path.as_str(), |p| p.0);
        let dir = if folders.contains(bare) { bare } else { parent(&file.path) };
        let mut path = String::new();
        for step in dir.split('/').filter(|s| !s.is_empty()) {
            nodes[n].all.push(f);
            nodes[n].lines += file.scan.lines as u64;
            path = join(&path, step);
            n = match at.get(&path) {
                Some(k) => *k,
                None => {
                    nodes.push(new(&path));
                    let k = nodes.len() - 1;
                    nodes[n].dirs.push(k);
                    at.insert(path.clone(), k);
                    k
                }
            };
        }
        nodes[n].all.push(f);
        nodes[n].lines += file.scan.lines as u64;
        nodes[n].files.push(f);
    }
    for m in input.manifests.iter().filter(|m| !m.name.is_empty() && !m.dir.is_empty()) {
        if let Some(k) = at.get(&m.dir) {
            nodes[*k].package = true;
        }
    }
    for n in 0..nodes.len() {
        by_first_word(&mut nodes, n, input.files);
    }
    nodes
}

/// In a folder with very many files the names do the work of folders: chat_cli, chat_media and chat_rows belong together.
fn by_first_word(nodes: &mut Vec<Node>, n: usize, files: &[File]) {
    if nodes[n].files.len() < 25 {
        return;
    }
    let mut words: std::collections::BTreeMap<String, Vec<usize>> = Default::default();
    for f in &nodes[n].files {
        let word = stem(&files[*f].path).split(['_', '-']).next().unwrap_or("").to_string();
        words.entry(word).or_default().push(*f);
    }
    for (word, own) in words {
        if own.len() < 4 || word.len() < 2 || own.len() * 2 > nodes[n].files.len() {
            continue;
        }
        nodes[n].files.retain(|f| !own.contains(f));
        let path = join(&nodes[n].path, &format!("{word}*"));
        let lines = own.iter().map(|f| files[*f].scan.lines as u64).sum();
        nodes.push(Node { path, dirs: vec![], all: own.clone(), files: own, lines, package: false });
        let k = nodes.len() - 1;
        nodes[n].dirs.push(k);
    }
}

fn is_family(nodes: &[Node], n: usize, files: &[File], uses: &HashMap<usize, Vec<usize>>) -> bool {
    let node = &nodes[n];
    let mut units: Vec<Vec<usize>> = node.dirs.iter().map(|d| nodes[*d].all.clone()).collect();
    units.extend(node.files.iter().filter(|f| !matches!(stem(&files[**f].path), "mod" | "lib" | "index" | "__init__" | "main")).map(|f| vec![*f]));
    if units.len() < 9 {
        return false;
    }
    let mut counts: Vec<usize> = units.iter().map(Vec::len).collect();
    counts.sort_unstable();
    // The same file names in most of them, such as model.py and view.py in every plugin.
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for u in &units {
        for name in u.iter().map(|f| last(&files[*f].path)).filter(|n| *n != "__init__.py" && *n != "mod.rs").collect::<HashSet<_>>() {
            *seen.entry(name).or_default() += 1;
        }
    }
    let twins = seen.values().any(|n| *n * 2 > units.len());
    if counts[counts.len() / 2] > if twins { 8 } else { 2 } {
        return false;
    }
    let mut lines: Vec<u64> = units.iter().map(|u| u.iter().map(|f| files[*f].scan.lines as u64).sum()).collect();
    lines.sort_unstable();
    if lines[lines.len() - 1] * 100 > node.lines * 34 {
        return false;
    }
    let home: HashMap<usize, usize> = units.iter().enumerate().flat_map(|(k, u)| u.iter().map(move |f| (*f, k))).collect();
    let mut into: HashMap<usize, HashSet<usize>> = HashMap::new();
    for (k, u) in units.iter().enumerate() {
        for to in u.iter().flat_map(|f| uses.get(f).into_iter().flatten()).filter_map(|t| home.get(t)).filter(|t| **t != k) {
            into.entry(*to).or_default().insert(k);
        }
    }
    // What nearly all of them build on is their common ground, not a link between two of them.
    let links: usize = into.values().map(HashSet::len).filter(|n| *n * 3 < units.len()).sum();
    links * 2 < units.len()
}

fn finish(input: &Input, nodes: &[Node], piles: Vec<Pile>, whole: u64, asked: &HashMap<usize, Vec<usize>>) -> Grouped {
    let files = input.files;
    let lines = |set: &HashSet<usize>| set.iter().map(|f| files[*f].scan.lines as u64).sum::<u64>();
    let mut left: Vec<usize> = vec![];
    let mut keep: Vec<bool> = vec![];
    for p in &piles {
        let used = p.files.iter().flat_map(|f| asked.get(f).into_iter().flatten()).filter(|a| !p.files.contains(a)).collect::<HashSet<_>>().len();
        let start = p.files.iter().filter_map(|f| input.starts.get(f)).max().copied().unwrap_or(0);
        let own = lines(&p.files);
        let big = own * 250 >= whole || used * 20 >= input.which.len() || (start >= 3 && !p.opened);
        // A few scripts on the side that nothing needs.
        let alone = used == 0 && start < 2 && own * 33 < whole && !input.uses.iter().any(|(a, b)| p.files.contains(a) && !p.files.contains(b));
        let draw = !p.files.is_empty() && (big || !p.opened) && !(alone && piles.len() > 3);
        if !draw {
            left.extend(&p.files);
        }
        keep.push(draw);
    }
    // A section is a folder that gave at least two boxes, unless it would hold nearly everything.
    let drawn = keep.iter().filter(|k| **k).count();
    let chain = |mut k: usize| {
        let mut out = vec![];
        while let Some(up) = piles[k].up {
            out.push(up);
            k = up;
        }
        out
    };
    let mut holds: HashMap<usize, usize> = HashMap::new();
    for k in (0..piles.len()).filter(|k| keep[*k]) {
        for up in chain(k).into_iter().chain(piles[k].opened.then_some(k)) {
            *holds.entry(up).or_default() += 1;
        }
    }
    let is_section = |k: usize| k != 0 && holds.get(&k).is_some_and(|n| *n >= 2 && *n * 4 <= drawn * 3);
    // What a folder is called when a box needs words for it.
    let title = |k: usize| {
        let (node, open) = (&nodes[piles[k].node].path, &nodes[piles[k].open].path);
        let own = node.split('/').rev().chain(open.split('/')).find(|s| !s.is_empty() && !is_plain(s));
        own.map_or(input.project.to_string(), |s| human(s, input.project))
    };
    // A section is a folder and says so, which also tells where to find what is in it.
    let folder = |k: usize| nodes[piles[k].open].path.clone();
    // The words are the name on the board, so a box and a section cannot share them.
    let mut taken: HashSet<String> = (0..piles.len()).filter(|k| is_section(*k)).map(|k| folder(k).to_lowercase()).collect();
    let mut parts: Vec<Part> = vec![];
    for (k, p) in piles.iter().enumerate().filter(|(k, _)| keep[*k]) {
        let above: Vec<usize> = p.opened.then_some(k).into_iter().chain(chain(k)).collect();
        let section = above.iter().copied().find(|s| is_section(*s)).map(folder);
        let path = match p.file {
            Some(f) => files[f].path.clone(),
            None if p.opened && p.units.is_empty() => shared_folder(files, &p.files),
            None if p.opened && p.units.len() == 1 => match p.units[0] {
                Unit::Dir(d) => nodes[d].path.clone(),
                Unit::File(f) => files[f].path.clone(),
            },
            None => nodes[if p.opened { p.open } else { p.node }].path.clone(),
        };
        let own = |path: &str| {
            let name = last(path);
            let named = human(if p.file.is_some() { stem(name) } else { name }, input.project);
            let up = parent(path);
            let of_folder = matches!(stem(name), "mod" | "index" | "__init__" | "lib") && p.file.is_some();
            let script = p.files.iter().filter(|f| files[**f].lang == Lang::Script).count() * 2 > p.files.len();
            if p.file.is_none() && script && matches!(name, "static" | "js" | "public" | "www" | "frontend" | "ui" | "webui") {
                "Web UI".into()
            } else if !(of_folder || p.file.is_none() && is_plain(name)) {
                named
            } else if up.is_empty() {
                if of_folder || name == "src" || name.is_empty() { input.project.to_string() } else { named }
            } else {
                // index.ts in packages/ui/src speaks for ui.
                let own = up.split('/').rev().find(|s| !is_plain(s)).map_or(input.project.to_string(), |s| human(s, input.project));
                if name == "src" { format!("{own} source") } else { own }
            }
        };
        let mut name = if !p.opened || p.units.is_empty() && !path.is_empty() { own(&path) } else { rest_name(input, nodes, p, &title(k), k == 0) };
        if taken.contains(&name.to_lowercase()) {
            let up = [parent(&path), parent(parent(&path))].into_iter().map(last).find(|u| !u.is_empty() && !is_plain(u) && !name.to_lowercase().contains(&u.to_lowercase()));
            let first = p.files.iter().min().copied();
            let which = up.map(|u| human(u, input.project)).unwrap_or_else(|| if p.opened { last(&path).to_string() } else { first.map_or("", |f| files[f].tongue).to_string() });
            let base = name.clone();
            name = format!("{base} ({which})");
            let mut n = 2;
            while taken.contains(&name.to_lowercase()) {
                name = format!("{base} {n}");
                n += 1;
            }
        }
        taken.insert(name.to_lowercase());
        let mut own_files: Vec<usize> = p.files.iter().copied().collect();
        own_files.sort_unstable();
        let start = own_files.iter().filter_map(|f| input.starts.get(f)).max().copied().unwrap_or(0);
        parts.push(Part { name, path, lines: lines(&p.files), files: own_files, section, start, rest: p.opened, holds: if p.opened { biggest(input, nodes, p) } else { vec![] } });
    }
    left.sort_unstable();
    Grouped { parts, left }
}

/// What is left of a folder after its big parts were pulled out.
fn rest_name(input: &Input, nodes: &[Node], p: &Pile, title: &str, top: bool) -> String {
    let size = |u: &Unit| match u {
        Unit::Dir(d) => nodes[*d].lines,
        Unit::File(f) => input.files[*f].scan.lines as u64,
    };
    let mut units: Vec<Unit> = p.units.clone();
    units.sort_by_key(|u| std::cmp::Reverse(size(u)));
    let all: u64 = units.iter().map(size).sum();
    let name = |u: &Unit| match u {
        Unit::Dir(d) => human(last(&nodes[*d].path), input.project),
        Unit::File(f) => human(stem(&input.files[*f].path), input.project),
    };
    let folder = last(&nodes[p.open].path);
    let named = if title == input.project { title.to_string() } else { lower(title) };
    let part = |from: usize| units.iter().skip(from).map(size).sum::<u64>();
    match &units[..] {
        [] => {
            // Bits next to the one folder that holds nearly everything.
            let mut tops: HashMap<&str, u64> = HashMap::new();
            for f in &p.files {
                let path = input.files[*f].path.strip_prefix(nodes[p.node].path.as_str()).unwrap_or("").trim_start_matches('/');
                *tops.entry(path.split_once('/').map_or(stem(path), |t| t.0)).or_default() += input.files[*f].scan.lines as u64;
            }
            let mut tops: Vec<(&str, u64)> = tops.into_iter().collect();
            tops.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
            match &tops[..] {
                [a] => human(a.0, input.project),
                [a, b] => format!("{}, {}", human(a.0, input.project), lower(&human(b.0, input.project))),
                _ => "Other files".into(),
            }
        }
        [Unit::Dir(d), ..] if part(1) * 5 < all && last(&nodes[*d].path) == "src" => format!("{title} source"),
        [one, ..] if part(1) * 10 < all => name(one),
        [a, b, ..] if part(2) * 5 < all && name(a).len() + name(b).len() < 24 => format!("{}, {}", name(a), lower(&name(b))),
        _ if matches!(folder, "crates" | "packages" | "apps" | "libs" | "modules" | "cmd" | "internal" | "pkg") => format!("Other {folder}"),
        _ if folder == "src" && !parent(&nodes[p.open].path).is_empty() => format!("Other {named} source"),
        _ if top && folder.is_empty() => "Other parts".into(),
        _ => format!("Other {named}"),
    }
}

/// The deepest folder that holds all of these.
pub fn shared_folder(files: &[File], which: &HashSet<usize>) -> String {
    let mut all = which.iter().map(|f| parent(&files[*f].path));
    let first = all.next().unwrap_or("").to_string();
    all.fold(first, |a, b| a.split('/').zip(b.split('/')).take_while(|(a, b)| a == b).map(|(a, _)| a).collect::<Vec<_>>().join("/"))
}

/// The biggest things in what is left, by name.
fn biggest(input: &Input, nodes: &[Node], p: &Pile) -> Vec<String> {
    let mut all: Vec<(u64, String)> = p
        .units
        .iter()
        .map(|u| match u {
            Unit::Dir(d) => (nodes[*d].lines, last(&nodes[*d].path).to_string()),
            Unit::File(f) => (input.files[*f].scan.lines as u64, stem(&input.files[*f].path).to_string()),
        })
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    all.into_iter().map(|u| u.1).collect()
}

/// "Web server" inside a list is "web server", but "API" stays "API".
fn lower(name: &str) -> String {
    if name.chars().nth(1).is_some_and(char::is_uppercase) { name.into() } else { name.to_lowercase() }
}
