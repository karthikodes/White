//! What the page asks besides changes: which folders hold code and a picture of one of them. It also says how the board looks.

use crate::hub::Hub;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// How many projects are offered. Any other one can be typed.
const MOST: usize = 5;
/// Where people keep code. Folders the system asks about first, such as Documents, are left alone.
const USUAL: [&str; 9] = ["Projects", "Projects/Github", "projects", "code", "Code", "src", "dev", "Developer", "repos"];

fn projects_in(folder: &Path) -> Vec<(SystemTime, PathBuf)> {
    let inside = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    // The index changes with every commit and checkout, so it says when somebody last worked there.
    let last = |p: &Path| ["index", "HEAD", ""].iter().find_map(|f| p.join(".git").join(f).metadata().ok()?.modified().ok());
    inside.filter_map(|p| Some((last(&p)?, p))).collect()
}

/// The project this board or program is in, then others next to it, the latest first.
fn folders(board: &Path, here: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let project = |p: &Path| p.ancestors().find(|a| a.join(".git").exists()).map(Path::to_path_buf);
    let own: Vec<PathBuf> = [project(board), project(here)].into_iter().flatten().collect();
    let mut around: Vec<_> = own.iter().filter_map(|p| p.parent()).chain([here]).flat_map(projects_in).collect();
    if around.len() < 2 {
        around.extend(home.into_iter().flat_map(|h| USUAL.iter().flat_map(move |u| projects_in(&h.join(u)))));
    }
    around.sort_by(|a, b| b.cmp(a));
    let mut list: Vec<PathBuf> = vec![];
    for p in own.into_iter().chain(around.into_iter().map(|(_, p)| p)) {
        if !list.contains(&p) {
            list.push(p);
        }
    }
    list.truncate(MOST);
    list
}

/// Answers these questions beside everything else. `false` means it was something else.
pub fn hear(hub: &Arc<Hub>, conn: u64, v: &Value) -> bool {
    let (n, asked) = (v["n"].as_u64().unwrap_or(0), v["t"].as_str().unwrap_or(""));
    let hub = hub.clone();
    match asked {
        "look" => {
            *hub.look.lock().unwrap_or_else(|e| e.into_inner()) = v["look"].as_str().unwrap_or("").into();
            return true;
        }
        "folders" => tokio::task::spawn_blocking(move || {
            let here = std::env::current_dir().unwrap_or_default();
            let home = std::env::home_dir();
            let name = |p: &PathBuf| p.file_name().map_or("".into(), |n| n.to_string_lossy().into_owned());
            let list: Vec<Value> = folders(Path::new(&hub.file()), &here, home.as_deref()).iter().map(|p| json!([name(p), p])).collect();
            hub.tell(Some(conn), json!({ "t": "answer", "n": n, "list": list }));
        }),
        "map" => {
            let folder = v["folder"].as_str().unwrap_or("").trim().to_string();
            tokio::task::spawn_blocking(move || {
                let folder = match (folder.strip_prefix("~/"), std::env::home_dir()) {
                    (Some(rest), Some(home)) => home.join(rest),
                    _ => PathBuf::from(folder),
                };
                match crate::map::levels(&folder, None, 1, None) {
                    Ok(p) => hub.person_paste(conn, n, &p.chalk, None),
                    Err(e) => hub.tell(Some(conn), json!({ "t": "answer", "n": n, "wrong": e })),
                }
            })
        }
        _ => return false,
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_own_project_comes_first_then_the_latest_ones_next_to_it() {
        let root = std::env::temp_dir().join(format!("white-start-{}", std::process::id()));
        for (k, name) in ["old", "own", "new"].iter().enumerate() {
            let git = root.join(name).join(".git");
            std::fs::create_dir_all(&git).unwrap();
            let f = std::fs::File::create(git.join("index")).unwrap();
            f.set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000 + k as u64)).unwrap();
        }
        std::fs::create_dir_all(root.join("no code")).unwrap();
        let names = |l: Vec<PathBuf>| l.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(names(folders(&root.join("own/docs/plan.board.json"), &root, None)), ["own", "new", "old"]);
        assert_eq!(names(folders(Path::new("/nowhere/plan.board.json"), &root, None)), ["new", "own", "old"]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
