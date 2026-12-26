//! Somebody else writes a file at the very moment in which White replaces it.

use crate::store::{self, Keeper, Saving};
use crate::swap::{BEFORE, ONLY_LOOK};
#[cfg(unix)]
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

fn place(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("white-swap-{}-{name}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
/// `act` runs once, right before the next swap in this thread.
fn before_the_swap(act: impl FnOnce(&Path) + 'static) {
    BEFORE.set(Some(Box::new(act)));
}
fn board(words: &str) -> String {
    format!("{{\n  \"format\": \"board 1\",\n  \"title\": \"T\",\n  \"items\": [\n    {{\"id\": \"a\", \"kind\": \"box\", \"x\": 0, \"y\": 0, \"w\": 100, \"h\": 48, \"text\": \"{words}\"}}\n  ],\n  \"chat\": []\n}}\n")
}
/// Both ways: with the swap of this system, and as on a disk that has none.
fn both(test: impl Fn(&Path)) {
    for only_look in [false, true] {
        ONLY_LOOK.set(only_look);
        let d = place(if only_look { "look" } else { "swap" });
        test(&d);
        let left: Vec<String> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains(".tmp-")).collect();
        assert_eq!(left, Vec::<String>::new(), "nothing half made is left");
        std::fs::remove_dir_all(&d).unwrap();
    }
    ONLY_LOOK.set(false);
}
fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

#[test]
fn what_is_written_in_that_moment_is_never_written_over() {
    // By an editor that writes into the file, by git that puts a new one in its place, and with half of it there so far.
    type Writer = fn(&Path);
    let ways: [(&str, Writer, String); 3] = [
        ("in place", |p| std::fs::write(p, board("theirs")).unwrap(), board("theirs")),
        ("another file", |p| { let t = p.with_extension("new"); std::fs::write(&t, board("theirs")).unwrap(); std::fs::rename(t, p).unwrap() }, board("theirs")),
        ("half", |p| std::fs::write(p, "").unwrap(), String::new()),
    ];
    for (name, write, theirs) in ways {
        both(|d| {
            let file = d.join("plan.board.json");
            std::fs::write(&file, board("old")).unwrap();
            let (mut k, _) = Keeper::open(&file).unwrap();
            before_the_swap(write);
            let Ok(Saving::Outside(there)) = k.save(&board("ours")) else { panic!("{name}: it was written over") };
            assert_eq!((there.as_str(), read(&file).as_str()), (theirs.as_str(), theirs.as_str()), "{name}");
            // After it was taken in, the next save goes through.
            k.agree(there.clone(), there);
            assert!(matches!(k.save(&board("both")), Ok(Saving::Done)));
            assert_eq!((read(&file), k.outside().unwrap()), (board("both"), None));
        });
    }
}

#[test]
fn a_new_file_never_takes_the_place_of_one_that_came_in_that_moment() {
    both(|d| {
        let file = d.join("plan.board.json");
        let (mut k, _) = Keeper::open(&file).unwrap();
        before_the_swap(|p| std::fs::write(p, board("theirs")).unwrap());
        assert!(matches!(k.save(&board("ours")), Ok(Saving::Outside(t)) if t == board("theirs")));
        assert_eq!(read(&file), board("theirs"));
    });
}

// Windows is not asked which file it is.
#[cfg(unix)]
#[test]
fn a_file_that_gets_another_name_in_that_moment_is_followed() {
    both(|d| {
        let file = d.join("plan.board.json");
        std::fs::write(&file, board("old")).unwrap();
        let (mut k, _) = Keeper::open(&file).unwrap();
        before_the_swap(|p| std::fs::rename(p, p.with_file_name("renamed.board.json")).unwrap());
        assert!(matches!(k.save(&board("ours")), Ok(Saving::Done)));
        assert_eq!((k.path.clone(), file.exists(), read(&d.join("renamed.board.json"))), (d.join("renamed.board.json"), false, board("ours")));
        // One that was thrown away is written again.
        before_the_swap(|p| std::fs::remove_file(p).unwrap());
        assert!(matches!(k.save(&board("more")), Ok(Saving::Done)));
        assert_eq!(read(&k.path), board("more"));
    });
}

#[cfg(unix)]
#[test]
fn who_has_the_old_file_open_still_reaches_the_board() {
    both(|d| {
        let file = d.join("plan.board.json");
        std::fs::write(&file, board("old")).unwrap();
        let (mut k, _) = Keeper::open(&file).unwrap();
        // Opened before the swap, written after it: into a file that has no name any more.
        let mut slow = std::fs::OpenOptions::new().write(true).open(&file).unwrap();
        assert!(matches!(k.save(&board("ours")), Ok(Saving::Done)));
        assert_eq!(k.late(), vec![]);
        slow.seek(SeekFrom::Start(0)).unwrap();
        slow.set_len(0).unwrap();
        slow.write_all(b"{ \"format\": ").unwrap();
        assert_eq!(k.late(), vec![], "half of it says nothing yet");
        slow.seek(SeekFrom::Start(0)).unwrap();
        slow.write_all(board("theirs").as_bytes()).unwrap();
        assert_eq!(k.late(), vec![(board("old"), board("theirs"))]);
        assert_eq!((k.late(), read(&file)), (vec![], board("ours")));
    });
}

#[test]
fn many_writers_at_once_and_every_word_is_somewhere() {
    // Eight others write one after the other, as fast as they can, each its own words. White saves all the time.
    let d = place("many");
    let file = d.join("plan.board.json");
    std::fs::write(&file, board("start")).unwrap();
    let (mut k, _) = Keeper::open(&file).unwrap();
    let others = {
        let file = file.clone();
        std::thread::spawn(move || {
            for n in 0..200 {
                let t = file.with_extension(format!("other{n}"));
                std::fs::write(&t, board(&format!("other {n}"))).unwrap();
                std::fs::rename(&t, &file).unwrap();
                std::thread::sleep(std::time::Duration::from_micros(700));
            }
        })
    };
    let (mut seen, mut n) = (std::collections::BTreeSet::new(), 0);
    while !others.is_finished() || k.outside().unwrap().is_some() {
        n += 1;
        if let Saving::Outside(there) = k.save(&board(&format!("ours {n}"))).unwrap() {
            assert!(there.contains("other "), "{there}");
            seen.insert(there.clone());
            k.agree(there.clone(), there);
        }
    }
    others.join().unwrap();
    // The last one of them was never written over unseen: either it is in the file, or White was told.
    let last = board("other 199");
    assert!(seen.contains(&last) || read(&file) == last, "{}", read(&file));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_board_joins_what_came_in_that_moment_and_nobodys_words_are_missing() {
    use crate::tests::{hub, person};
    use serde_json::json;
    let h = hub("swap-moment");
    let file = h.file();
    let texts = |h: &crate::hub::Hub| h.state().board.items.values().map(|i| i.text.clone()).collect::<std::collections::BTreeSet<_>>();
    let box_ = |id: &str, y: i32, text: &str| json!([{ "add": { "id": id, "kind": "box", "x": 0, "y": y, "w": 120, "h": 48, "text": text } }]);
    person(&h, box_("one", 0, "One"));
    h.save();
    let with = |more: &str, y: i32| {
        let mut v: serde_json::Value = serde_json::from_str(&read(&file)).unwrap();
        let mut new = v["items"][0].clone();
        (new["id"], new["text"], new["y"]) = (json!(more.to_lowercase().replace(' ', "-")), json!(more), json!(y));
        v["items"].as_array_mut().unwrap().push(new);
        v.to_string()
    };
    // While White saves "Two", git puts "From git" into the file.
    person(&h, box_("two", 100, "Two"));
    let theirs = with("From git", 300);
    before_the_swap(move |p| std::fs::write(p, theirs).unwrap());
    h.save();
    let all: std::collections::BTreeSet<String> = ["From git", "One", "Two"].map(String::from).into();
    assert_eq!(texts(&h), all);
    let there = store::read(&read(&file)).unwrap();
    assert_eq!(there.board.items.values().map(|i| i.text.clone()).collect::<std::collections::BTreeSet<_>>(), all);
    // And an editor that opened the file before the swap and writes after it.
    #[cfg(unix)]
    {
        let theirs = with("From an editor", 500);
        let mut slow = std::fs::OpenOptions::new().write(true).open(&file).unwrap();
        person(&h, box_("three", 200, "Three"));
        h.save();
        slow.set_len(0).unwrap();
        slow.write_all(theirs.as_bytes()).unwrap();
        h.look_at_file();
        h.save();
        assert_eq!(texts(&h).len(), 5, "{:?}", texts(&h));
        assert!(read(&file).contains("From an editor") && read(&file).contains("Three"));
    }
}

// Copies, links and what a crash leaves

/// A house of its own, with the folder of a project in it.
fn house(name: &str) -> (std::sync::Arc<crate::house::House>, PathBuf, PathBuf) {
    let d = crate::home::true_name(&place(name)).unwrap();
    let boards = d.join("project/.white");
    std::fs::create_dir_all(&boards).unwrap();
    (crate::house::House::new(crate::home::Home { boards: d.join("boards"), data: d.join("data") }, "k".into()), d, boards)
}
fn a_box(h: &crate::hub::Hub, id: &str, text: &str) {
    crate::tests::person(h, serde_json::json!([{ "add": { "id": id, "kind": "box", "x": 0, "y": 200, "w": 120, "h": 48, "text": text } }]));
}

#[test]
fn a_copy_that_says_the_same_is_never_written_into() {
    // Made before the board was removed, or after it, when some disks give the new file the number of the old one.
    for after in [false, true] {
        both(|d| {
            let (file, copy) = (d.join("plan.board.json"), d.join("plan backup.board.json"));
            std::fs::write(&file, board("old")).unwrap();
            let (mut k, _) = Keeper::open(&file).unwrap();
            assert!(matches!(k.save(&board("saved")), Ok(Saving::Done)));
            if !after {
                std::fs::copy(&file, &copy).unwrap();
            }
            std::fs::remove_file(&file).unwrap();
            if after {
                std::fs::write(&copy, board("saved")).unwrap();
            }
            assert!(matches!(k.save(&board("ours")), Ok(Saving::Done)));
            assert_eq!((read(&copy), read(&file)), (board("saved"), board("ours")), "copied after: {after}");
        });
    }
}

#[test]
fn a_removed_board_does_not_go_on_in_its_copy() {
    // Once with the copy only lying there, once with the copy open as a board of its own.
    for open in [false, true] {
        let (house, d, boards) = house("copy");
        let (file, copy) = (boards.join("plan.board.json"), boards.join("plan backup.board.json"));
        std::fs::write(&file, board("old")).unwrap();
        let h = house.open_file(&file).unwrap();
        let _here = h.join(1, "k", "Sam", serde_json::json!([]));
        a_box(&h, "b", "Before");
        h.save();
        assert!(read(&file).contains("Before"));
        std::fs::copy(&file, &copy).unwrap();
        let own = open.then(|| house.open_file(&copy).unwrap());
        let there = read(&copy);
        std::fs::remove_file(&file).unwrap();
        house.tend();
        a_box(&h, "c", "Later");
        h.save();
        house.tend();
        assert_eq!((h.file(), read(&copy)), (file.clone(), there), "open: {open}");
        assert!(read(&file).contains("Later"));
        assert!(own.is_none_or(|o| o.id != h.id && o.file() == copy));
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn a_link_stays_a_link_and_the_real_file_is_written() {
    use std::os::unix::fs::symlink;
    both(|d| {
        std::fs::create_dir(d.join("synced")).unwrap();
        let (real, link) = (d.join("synced/plan.board.json"), d.join("plan.board.json"));
        let is_link = || link.symlink_metadata().unwrap().is_symlink();
        // To a file, by a short way as well.
        std::fs::write(&real, board("old")).unwrap();
        symlink("synced/plan.board.json", &link).unwrap();
        let (mut k, _) = Keeper::open(&link).unwrap();
        assert!(matches!(k.save(&board("ours")), Ok(Saving::Done)));
        assert_eq!((is_link(), read(&real)), (true, board("ours")));
        // One that leads nowhere is refused, and nothing is made where it points.
        std::fs::remove_file(&real).unwrap();
        assert!(Keeper::open(&link).is_err_and(|e| e.contains("a link to a file that is not there")));
        assert!(is_link() && !real.exists());
        std::fs::write(&real, board("first")).unwrap();
        // A file that becomes a link while the board is open, as programs for such folders do.
        std::fs::remove_file(&link).unwrap();
        std::fs::rename(&real, &link).unwrap();
        let (mut k, _) = Keeper::open(&link).unwrap();
        std::fs::rename(&link, &real).unwrap();
        symlink(&real, &link).unwrap();
        assert!(matches!(k.save(&board("more")), Ok(Saving::Done)));
        assert_eq!((is_link(), read(&real), k.outside().unwrap()), (true, board("more"), None));
        // Two links that lead to each other end somewhere.
        let (a, b) = (d.join("a.board.json"), d.join("b.board.json"));
        symlink(&a, &b).unwrap();
        symlink(&b, &a).unwrap();
        assert!(Keeper::open(&a).is_err());
    });
}

#[cfg(unix)]
#[test]
fn what_a_crash_left_beside_a_board_is_kept_and_said() {
    let (house, d, boards) = house("left");
    let file = boards.join("plan.board.json");
    std::fs::write(&file, board("ours")).unwrap();
    // Of a program that has ended, and of one that runs.
    let mut p = std::process::Command::new("true").spawn().unwrap();
    p.wait().unwrap();
    let left = |what: String| boards.join(format!(".plan.board.json.tmp-{what}"));
    let (theirs, same, half) = (left(format!("{}-1", p.id())), left(format!("{}", p.id())), left(format!("{}-3", p.id())));
    let (busy, others) = (left(format!("{}-1", std::os::unix::process::parent_id())), boards.join(format!(".other.board.json.tmp-{}-1", p.id())));
    std::fs::write(&theirs, board("theirs")).unwrap();
    std::fs::write(&same, board("ours")).unwrap();
    std::fs::write(&half, &board("half")[..40]).unwrap();
    std::fs::write(&busy, board("busy")).unwrap();
    std::fs::write(&others, board("other")).unwrap();
    let h = house.open_file(&file).unwrap();
    assert_eq!([&theirs, &same, &half, &busy, &others].map(|p| p.exists()), [false, false, true, true, true]);
    let kept = |h: &crate::hub::Hub| {
        let page = house.home.page(&h.id);
        crate::home::versions(&page).iter().map(|v| crate::home::version(&page, v.at).unwrap()).collect::<Vec<_>>()
    };
    assert_eq!((kept(&h), read(&file)), (vec![board("theirs")], board("ours")));
    // The first person who comes hears of it, and nobody twice.
    let first = h.join(1, "k", "Sam", serde_json::json!([]));
    let heard = |mut r: tokio::sync::broadcast::Receiver<crate::hub::Out>, conn| std::iter::from_fn(|| r.try_recv().ok()).filter(|o| o.only == Some(conn) && o.text.contains("Earlier versions")).count();
    let second = h.join(2, "k2", "Ann", serde_json::json!([]));
    assert_eq!((heard(first, 1), heard(second, 2)), (1, 0));
    // Where it cannot be kept it stays.
    std::fs::write(&theirs, board("newer")).unwrap();
    let page = house.home.page(&h.id);
    std::fs::remove_dir_all(page.join("versions")).unwrap();
    std::fs::write(page.join("versions"), "in the way").unwrap();
    drop(h);
    let again = crate::house::House::new(crate::home::Home { boards: d.join("boards"), data: d.join("data") }, "k".into());
    again.open_file(&file).unwrap();
    assert!(theirs.exists());
    std::fs::remove_dir_all(d).unwrap();
}
