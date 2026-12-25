//! Files beside a board that nobody needs any more. Deleting is for good, so in doubt a file stays: it is only offered if White
//! gave it its name, if that name is written nowhere (not on the board, in an earlier version, in a step that can be undone or
//! in work that was set aside), and if it has been there for a while.

use std::path::Path;
use std::time::{Duration, SystemTime};

/// What was brought in a moment ago may not be on the board yet.
const FRESH: Duration = Duration::from_secs(10 * 60);

/// Whether White makes names like this: `3f2a9c11d04be877.png`, `lease-3f2a9c11.pdf`, and the words of a PDF beside it.
fn is_ours(name: &str) -> bool {
    let name = name.strip_suffix(".txt").filter(|n| n.ends_with(".pdf")).unwrap_or(name);
    let Some((stem, end)) = name.rsplit_once('.') else { return false };
    let hash = |s: &str, long: usize| s.len() == long && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    let end = !end.is_empty() && end.len() <= 12 && end.bytes().all(|b| b.is_ascii_alphanumeric());
    end && (hash(stem, 16) || stem.rsplit_once('-').is_some_and(|(words, h)| !words.is_empty() && hash(h, 8)))
}

/// The files in this folder that none of these texts names, with their size. The words of a PDF go with the PDF.
pub fn spare(files: &Path, texts: &[String], now: SystemTime) -> Vec<(String, u64)> {
    let mut all: Vec<(String, u64)> = std::fs::read_dir(files)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            // Neither folders nor links.
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            let of = name.strip_suffix(".txt").filter(|n| n.ends_with(".pdf")).unwrap_or(&name);
            // The words of a PDF are as old as the PDF, or they would go while it stays.
            let since = std::fs::metadata(files.join(of)).unwrap_or(m.clone()).modified().ok()?;
            let old = now.duration_since(since).is_ok_and(|d| d > FRESH);
            (old && is_ours(&name) && !texts.iter().any(|t| t.contains(of))).then_some((name.clone(), m.len()))
        })
        .collect();
    all.sort();
    all
}

/// Every text in a folder and the folders in it. What cannot be read as text may still hold a name, so it is read loosely.
pub fn texts(folder: &Path) -> std::io::Result<Vec<String>> {
    let mut out = vec![];
    let entries = match std::fs::read_dir(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        other => other?,
    };
    for e in entries {
        let e = e?;
        let kind = e.file_type()?;
        if kind.is_dir() {
            out.extend(texts(&e.path())?);
        } else if kind.is_file() {
            out.push(String::from_utf8_lossy(&std::fs::read(e.path())?).into_owned());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_that_we_give_count_as_ours() {
        for n in ["3f2a9c11d04be877.png", "lease-3f2a9c11.pdf", "lease-3f2a9c11.pdf.txt", "Opening-hours-2026-0011aabb.xlsx", "file-0011aabb.bin"] {
            assert!(is_ours(n), "{n}");
        }
        for n in ["notes.txt", "logo.png", "3f2a9c11.png", "-3f2a9c11.pdf", "lease-3F2A9C11.pdf", "lease-3f2a9c1.pdf", ".lease-3f2a9c11.pdf.tmp-4", "README", "a-3f2a9c11", "a-3f2a9c11.", "photo-20261225.jpg.bak~", "holiday-12345678.p/ng"] {
            assert!(!is_ours(n), "{n}");
        }
    }

    #[test]
    fn a_file_that_is_named_anywhere_stays_and_so_does_a_new_one() {
        let d = std::env::temp_dir().join(format!("white-clean-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("versions")).unwrap();
        let files = d.join("a.files");
        std::fs::create_dir_all(files.join("folder-00000001.png")).unwrap();
        for n in ["shown-00000001.pdf", "shown-00000001.pdf.txt", "older-00000002.pdf", "older-00000002.pdf.txt", "gone-00000003.pdf", "gone-00000003.pdf.txt", "mine.pdf"] {
            std::fs::write(files.join(n), "12345").unwrap();
        }
        std::fs::write(d.join("versions/1-.board.json"), "{ \"src\": \"older-00000002.pdf#4\" ").unwrap();
        let mut known = texts(&d.join("versions")).unwrap();
        known.push("{\"src\":\"shown-00000001.pdf#2\"}".into());
        let later = SystemTime::now() + FRESH * 2;
        let names = |l: Vec<(String, u64)>| l.into_iter().map(|f| f.0).collect::<Vec<_>>();
        assert_eq!(names(spare(&files, &known, later)), ["gone-00000003.pdf", "gone-00000003.pdf.txt"]);
        assert_eq!(spare(&files, &known, SystemTime::now()), []);
        // Dropped again a moment ago: neither the PDF nor its words may go.
        let again = std::fs::File::options().append(true).open(files.join("gone-00000003.pdf")).unwrap();
        again.set_modified(later - FRESH / 2).unwrap();
        assert_eq!(spare(&files, &known, later), []);
        again.set_modified(SystemTime::now()).unwrap();
        // Not on Windows: making a link needs special rights there.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/hosts", files.join("link-00000004.pdf")).unwrap();
            assert_eq!(names(spare(&files, &known, later)).len(), 2);
        }
        assert_eq!(texts(&d.join("nothing")).unwrap(), Vec::<String>::new());
        std::fs::remove_dir_all(d).unwrap();
    }
}
