//! Finds a form by what somebody says they need. Only words: no AI, no network, well under a millisecond.

use super::Form;
use crate::change::distance;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

/// Words that say nothing about what is wanted.
const EMPTY: &str = " a about all also an and any are as at be because been but by can come could do does doing for from get give go going good \
has have help her here him his how i if in into is it its just know let like long make me my need needs new no not of off on one or our out \
over please put same she should small so some someone something start than that the their them then there these they thing things this those \
through to too up us use using very want wants was we were what when where which who will with without would write you your standard \
template form framework frameworks document doc sheet page board draw diagram picture simple quick list show lay each every step ";

/// Words that mean the same here. What only one form needs belongs into its own `words`.
const SAME: &[&[&str]] = &[
    &["contract", "agreement", "agree", "deal", "terms"],
    &["client", "customer", "buyer"],
    &["architecture", "design", "structure", "setup", "landscape"],
    &["risk", "danger", "threat", "wrong"],
    &["decide", "decision", "choose", "choice", "pick"],
    &["outage", "incident", "crash", "broke", "failure"],
    &["cause", "reason", "why"],
    &["steps", "procedure", "instruction", "process", "workflow"],
    &["privacy", "personal", "gdpr"],
    &["security", "secure", "attack", "hacker", "cyber"],
    &["plan", "planning", "timeline", "schedule"],
    &["ai", "llm", "chatbot", "model", "ml"],
    &["startup", "business", "company", "venture"],
    &["app", "application", "software", "system", "service"],
    &["owner", "responsible", "responsibility", "accountable"],
    &["review", "retro", "retrospective", "lookback"],
];

/// The part of a word that stays: "decisions", "deciding" and "decided" meet.
fn stem(word: &str) -> String {
    let mut w = word;
    if w.is_ascii() && w.len() > 4 {
        for end in ["ations", "ation", "ions", "ings", "ing", "ies", "ion", "ers", "ed", "es", "er", "s", "e", "y"] {
            if let Some(short) = w.strip_suffix(end).filter(|s| s.len() >= 3) {
                // "address" and "process" keep their end.
                if end == "s" && short.ends_with('s') {
                    break;
                }
                w = short;
                break;
            }
        }
    } else if w.is_ascii() && w.len() == 4 && w.ends_with('s') && !w.ends_with("ss") {
        w = &w[..3];
    }
    w.to_string()
}

fn split(text: &str) -> Vec<String> {
    let low = text.to_lowercase();
    let words = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !EMPTY.contains(&format!(" {w} ")));
    words.map(stem).collect()
}

static STEMS: LazyLock<Vec<Vec<String>>> = LazyLock::new(|| SAME.iter().map(|g| g.iter().map(|w| stem(w)).collect()).collect());

/// The words of one form, with how much each says.
pub fn weigh(form: &Form) -> HashMap<String, f64> {
    let mut out: HashMap<String, f64> = HashMap::new();
    let mut put = |text: &str, weight: f64| {
        for w in split(text) {
            let old = out.entry(w).or_default();
            *old = old.max(weight);
        }
    };
    put(&form.name, 4.0);
    form.words.iter().for_each(|w| put(w, 3.0));
    put(&form.kind, 1.5);
    put(&form.about, 1.5);
    for p in &form.parts {
        put(&p.name, 0.7);
        p.ask.iter().chain(&p.lines).for_each(|a| put(a, 0.4));
    }
    out
}

/// The forms that fit, best first. Empty when nothing really does.
pub fn find(forms: &[Arc<Form>], ask: &str) -> Vec<Arc<Form>> {
    let said = ask.trim().to_lowercase();
    let asked = split(ask);
    let all: Vec<&HashMap<String, f64>> = forms.iter().map(|f| &f.weights).collect();
    let mut known: HashMap<&str, usize> = HashMap::new();
    all.iter().flat_map(|w| w.keys()).for_each(|w| *known.entry(w).or_default() += 1);
    // A word that few forms have says more than one that many have.
    let rare = |w: &str| (1.0 + forms.len() as f64 / known.get(w).copied().unwrap_or(1) as f64).ln();
    // Each word with what it may stand for, and how sure that is.
    let mut wanted: Vec<Vec<(String, f64)>> = vec![];
    let mut seen: Vec<&String> = vec![];
    for w in &asked {
        if seen.contains(&w) {
            continue;
        }
        seen.push(w);
        let mut may = vec![(w.clone(), 1.0)];
        for stems in STEMS.iter().filter(|g| g.contains(w)) {
            may.extend(stems.iter().filter(|s| *s != w).map(|s| (s.clone(), 0.5)));
        }
        if may.len() == 1 && !known.contains_key(w.as_str()) && w.chars().count() >= 4 {
            let far = if w.chars().count() >= 7 { 2 } else { 1 };
            let near = known.keys().filter(|k| k.len() >= 4 && k.len().abs_diff(w.len()) <= far && k.chars().next() == w.chars().next());
            let near = near.map(|k| (distance(k, w), *k)).filter(|(d, _)| *d <= far).min();
            may.extend(near.map(|(_, k)| (k.to_string(), 0.7)));
        }
        wanted.push(may);
    }
    let score = |n: usize| {
        let (form, words) = (&forms[n], all[n]);
        if said == form.name.to_lowercase() || said == form.key || said.replace(' ', "-") == form.key {
            return 1000.0;
        }
        let mut sum: f64 = wanted
            .iter()
            .map(|may| may.iter().filter_map(|(w, sure)| Some(words.get(w)? * rare(w) * sure)).fold(0.0, f64::max))
            .sum();
        // Words that belong together, such as "statement of work" or "who does what".
        for phrase in form.words.iter().chain([&form.name]) {
            let whole = said.match_indices(phrase.to_lowercase().as_str()).any(|(at, p)| {
                let free = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
                free(said[..at].chars().last()) && free(said[at + p.len()..].chars().next())
            });
            if whole {
                sum += 4.0 + 3.0 * (phrase.split(' ').count() - 1) as f64;
            }
        }
        sum
    };
    let mut best: Vec<(f64, usize)> = (0..forms.len()).map(|n| (score(n), n)).collect();
    best.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    // One word in passing is not enough.
    let top = best.first().map_or(0.0, |b| b.0);
    best.into_iter().filter(|(s, _)| top >= 5.0 && *s > 1.0).map(|(_, n)| forms[n].clone()).collect()
}
