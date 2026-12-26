//! The small icons that come with White, from Lucide. Page and program read the same file.

use crate::change::distance;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct File {
    paths: BTreeMap<String, String>,
    /// Other words for them.
    words: BTreeMap<String, String>,
}
fn file() -> &'static File {
    static FILE: OnceLock<File> = OnceLock::new();
    FILE.get_or_init(|| serde_json::from_str(include_str!("../shared/icons.json")).expect("shared/icons.json"))
}
#[cfg(test)]
pub fn names() -> impl Iterator<Item = &'static str> {
    file().paths.keys().map(String::as_str)
}
/// Our name for an icon somebody calls by this or another word.
pub fn find(word: &str) -> Option<&'static str> {
    let w = word.trim().to_lowercase();
    let f = file();
    f.paths.get_key_value(&w).map(|(k, _)| k.as_str()).or_else(|| f.words.get(&w).map(String::as_str))
}
/// The drawing, on a square of 24.
pub fn path(name: &str) -> &'static str {
    file().paths.get(name).map_or("", String::as_str)
}
/// Its place in the list, for icons between words.
pub fn number(name: &str) -> Option<u32> {
    file().paths.keys().position(|k| k == name).map(|n| n as u32)
}
pub fn by_number(n: u32) -> &'static str {
    file().paths.values().nth(n as usize).map_or("", String::as_str)
}
/// What to say when there is none by that name.
pub fn hint(word: &str) -> String {
    let w = word.to_lowercase();
    let near = file().paths.keys().chain(file().words.keys()).map(|k| (distance(&w, k), k)).min().filter(|(d, _)| *d <= 2);
    match near {
        Some((_, k)) => format!("there is no icon \"{word}\". Did you mean \"{k}\"?"),
        None => format!("there is no icon \"{word}\". There are {}", file().paths.keys().cloned().collect::<Vec<_>>().join(" ")),
    }
}
