//! What FRAMEWORKS.md promises, each with a test.

use super::*;
use crate::chalk::Reader;
use crate::hub::{Draw, Hub, Mood, Who};
use crate::store;
use crate::tests::hub;
use std::time::Instant;

fn agent(hub: &Hub) -> Who {
    let who = Who { key: "pipe:1".into(), name: "Claude".into(), agent: true };
    hub.agent(&who, Mood::Working, "");
    who
}
fn draw(hub: &Hub, who: &Who, lines: &str) {
    let mut reader = Reader::default();
    let lines = reader.number(lines);
    let drawn = hub.draw(who, &mut reader, lines, Draw::default());
    assert_eq!(drawn.problems, vec![]);
}
fn ours() -> Library {
    Library::of(None, None)
}

/// What people say, without knowing the name of the form, and what they need.
const SAID: &[(&str, &str)] = &[
    ("contract for a small client project", "statement-of-work"),
    ("sow", "statement-of-work"),
    ("a friend wants me to build her bakery a web shop, help me write down what we agree", "statement-of-work"),
    ("scope of work for a freelance designer", "statement-of-work"),
    ("statment of work", "statement-of-work"),
    ("who is responsible for what in my team", "raci"),
    ("RACI matrix", "raci"),
    ("who does what in the move to the new office", "raci"),
    ("get my project approved by the sponsor", "project-charter"),
    ("project charter", "project-charter"),
    ("product roadmap for next year", "roadmap"),
    ("what should our priorities be this quarter", "roadmap"),
    ("list of risks and issues for the steering meeting", "raid-log"),
    ("risk register for the migration project", "raid-log"),
    ("ADR for choosing Postgres", "decision-record"),
    ("write down why we decided to use Kafka", "decision-record"),
    ("architecture decision record", "decision-record"),
    ("compare three CRM tools", "options-compared"),
    ("pros and cons of buying or building", "options-compared"),
    ("should we take Snowflake or Databricks, compare them", "options-compared"),
    ("swot analysis of our company", "swot"),
    ("strengths and weaknesses of my shop", "swot"),
    ("one page product brief for a habit app", "product-brief"),
    ("prd", "product-brief"),
    ("requirements for a new feature", "product-brief"),
    ("customer journey of buying a sofa", "user-journey"),
    ("how patients go through the clinic, where it hurts", "user-journey"),
    ("user story map for the mvp", "story-map"),
    ("lean canvas", "business-idea"),
    ("I have a startup idea and want to check it", "business-idea"),
    ("business plan for a coffee cart", "business-idea"),
    ("project map", "project-map"),
    ("map my frame interpolation project on the whiteboard", "project-map"),
    ("explain this project to new people", "project-map"),
    ("show what this repo does", "project-map"),
    ("c4 context diagram", "c4-context"),
    ("which systems does our crm talk to, big picture", "c4-context"),
    ("software architecture of a web app with backend and database", "c4-container"),
    ("c4 container diagram", "c4-container"),
    ("system design for a url shortener", "c4-container"),
    ("where does it run, aws infrastructure", "deployment-view"),
    ("deployment diagram kubernetes", "deployment-view"),
    ("how a neural network is built", "processing-steps"),
    ("draw the architecture of our model, layer by layer", "processing-steps"),
    ("a pipeline that turns speech into text", "processing-steps"),
    ("transformer architecture", "processing-steps"),
    ("the convolutional network that sharpens our pictures", "processing-steps"),
    ("the steps of our image pipeline and how long each takes", "processing-steps"),
    ("how the video gets processed step by step", "processing-steps"),
    ("what happens in one llm inference", "processing-steps"),
    ("stages of a compiler", "processing-steps"),
    ("etl from the shop to the reports", "data-platform"),
    ("how would you set up our data platform on Databricks, for people who are new", "data-platform"),
    ("lakehouse architecture", "data-platform"),
    ("data pipeline from sap to power bi", "data-platform"),
    ("database schema for a library", "data-model"),
    ("entity relationship diagram", "data-model"),
    ("data contract between orders team and analytics", "data-contract"),
    ("who owns our data and how do we keep its quality", "data-governance"),
    ("data governance", "data-governance"),
    ("we want to use AI to answer customer mails, what could go wrong and who decides", "ai-risk"),
    ("ai governance for a chatbot", "ai-risk"),
    ("nist ai rmf", "ai-risk"),
    ("model card for our churn model", "ai-system-card"),
    ("dpia for an employee survey", "privacy-impact"),
    ("gdpr privacy check of a loyalty card", "privacy-impact"),
    ("threat model for the login", "threat-model"),
    ("how could a hacker attack our api", "threat-model"),
    ("nist csf", "cybersecurity"),
    ("are we safe against ransomware", "cybersecurity"),
    ("why does the same bug keep happening, root cause", "five-whys"),
    ("5 whys", "five-whys"),
    ("fishbone diagram", "fishbone"),
    ("all possible causes for late deliveries", "fishbone"),
    ("sprint retro", "retrospective"),
    ("lessons learned after the project", "retrospective"),
    ("how an invoice gets approved step by step", "swimlanes"),
    ("process map of hiring", "swimlanes"),
    ("runbook for restarting the queue", "runbook"),
    ("instructions for on-call when the disk is full", "runbook"),
    ("postmortem of yesterday's outage", "incident-review"),
    ("our shop was down for two hours, what happened when", "incident-review"),
    ("retrospektive", "retrospective"),
    ("roadmpa for the app", "roadmap"),
];

#[test]
fn plain_words_find_the_right_form() {
    let library = ours();
    let mut wrong = vec![];
    for (said, want) in SAID {
        let found: Vec<String> = find(&library.forms, said).iter().take(3).map(|f| f.key.clone()).collect();
        assert!(found.iter().any(|f| f == want), "{said}: {found:?}, not {want}");
        if found[0] != *want {
            wrong.push(format!("{said}: {found:?}, not {want}"));
        }
    }
    assert!(wrong.len() * 20 <= SAID.len(), "{} of {} wrong:\n{}", wrong.len(), SAID.len(), wrong.join("\n"));
}

/// 240 requests that two language models made up for people who do not know the names. The words of the forms were
/// improved with the first half, and never with the second.
#[test]
fn requests_nobody_tuned_for_find_it_too() {
    let library = ours();
    let share = |text: &str| {
        let asks: Vec<serde_json::Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        assert_eq!(asks.len(), 120);
        let place = |a: &serde_json::Value| find(&library.forms, a["ask"].as_str().unwrap()).iter().position(|f| f.key == a["key"].as_str().unwrap());
        let places: Vec<Option<usize>> = asks.iter().map(place).collect();
        let within = |n: usize| places.iter().filter(|p| p.is_some_and(|p| p < n)).count();
        (within(1), within(3))
    };
    let (seen, new) = (share(include_str!("../../bench/frames/asks-seen.jsonl")), share(include_str!("../../bench/frames/asks-new.jsonl")));
    assert!(seen.0 >= 110 && seen.1 >= 118, "{seen:?}");
    assert!(new.0 >= 100 && new.1 >= 112, "{new:?}");
}

#[test]
fn nothing_that_fits_gives_nothing() {
    let library = ours();
    for ask in ["", "   ", "hello", "banana", "make it nicer", "xqzt"] {
        assert!(find(&library.forms, ask).is_empty(), "{ask}");
    }
}

#[test]
fn finding_takes_less_than_a_millisecond() {
    let library = ours();
    find(&library.forms, "warm up");
    let start = Instant::now();
    for (said, _) in SAID {
        std::hint::black_box(find(&library.forms, said));
    }
    let each = start.elapsed().as_secs_f64() * 1000.0 / SAID.len() as f64;
    println!("{each:.3} ms");
    // It takes a tenth of a millisecond here, and ten times that in a debug build. The limit is for a mistake that makes it
    // much slower, not for a slow or a busy computer.
    assert!(each < if cfg!(debug_assertions) { 50.0 } else { 5.0 }, "{each} ms");
}

#[test]
fn every_built_in_form_is_right_and_short() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("frameworks");
    let files: HashSet<String> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    let listed: HashSet<String> = BUILT_IN.iter().map(|(k, _)| format!("{k}.md")).collect();
    assert_eq!(files, listed, "BUILT_IN in frame.rs and the folder must agree");
    for (key, text) in BUILT_IN {
        let form = read(key, text).unwrap();
        assert_eq!(advice(&form, text), Vec::<String>::new(), "{key}");
        assert!(!text.contains(['\u{2013}', '\u{2014}']), "{key} has a long dash");
        for p in &form.parts {
            // A longer one does not fit over a single narrow note.
            assert!(p.name.chars().count() <= 22, "{key}: \"{}\" is long for a heading", p.name);
            assert!(!p.question().is_empty());
        }
        // Whatever an agent copies out of the form is Chalk, and no gap is cut in two by a colon or an arrow.
        for l in form.body().lines() {
            let whole = |t: &str| t.matches('<').count() == t.matches('>').count();
            match read_line(l).unwrap_or_else(|e| panic!("{key}: {l}: {e}")).map(|r| r.line) {
                Some(Line::Items(items, links)) => assert!(items.iter().all(|m| whole(&m.words)) && links.iter().all(|a| a.label.as_deref().is_none_or(whole)), "{key}: {l}"),
                Some(Line::Reword(..) | Line::Remove(_) | Line::RemoveArrows(_)) => panic!("{key}: {l}"),
                _ => {}
            }
        }
    }
}

const FORM: &str = "---\nname: Party\nkind: plan\nuse: Plan a party\n---\n# Party: <whose>\nGuests (2 to 3):\n  // Who comes?\nFood (1):\nPlan (2+, joined) [blue]:\n  <first> -> <then>\nLater (optional):\n";

#[test]
fn a_file_is_read_as_it_is_written() {
    let f = read("party", FORM).unwrap();
    assert_eq!((f.name.as_str(), f.kind.as_str(), f.about.as_str(), f.title.as_str()), ("Party", "plan", "Plan a party", "Party: <whose>"));
    let short: Vec<(&str, usize, Option<usize>, bool, bool)> = f.parts.iter().map(|p| (p.name.as_str(), p.least, p.most, p.joined, p.optional)).collect();
    assert_eq!(short, [("Guests", 2, Some(3), false, false), ("Food", 1, None, false, false), ("Plan", 2, None, true, false), ("Later", 1, None, false, true)]);
    assert_eq!(f.parts[2].look, "blue");
    // Windows line ends and a mark at the start change nothing.
    assert_eq!(read("party", &format!("\u{feff}{}", FORM.replace('\n', "\r\n"))).unwrap(), f);
}

#[test]
fn a_broken_file_says_what_and_where() {
    let wrong = |text: &str| read("x", text).unwrap_err().iter().map(|(n, m)| format!("{n}: {m}")).collect::<Vec<_>>().join("\n");
    assert!(wrong("# Party").contains("must start with a line ---"));
    assert!(wrong("---\nname: A\nkind: b\nuse: c\nA:\n").contains("no second line ---"));
    assert!(wrong("---\nname: A\n---\nA:\n").contains("no kind"));
    assert!(wrong(&FORM.replace("use:", "ues:")).contains("4: I do not know \"ues\". Did you mean use?"));
    assert!(wrong(&FORM.replace("(2 to 3)", "(a few)")).contains("7: I do not understand \"(a few)\""));
    assert!(wrong(&FORM.replace("(2 to 3)", "(3 to 2)")).contains("7: (3 to 2) ends with less"));
    assert!(wrong(&FORM.replace("Food (1):", "guests:")).contains("9: there are two parts \"guests\""));
    assert!(wrong(&FORM.replace("Food (1):", "Food")).contains("9: \"Food\" is neither a part"));
    assert!(wrong(&FORM.replace("[blue]", "[bleu cheese]")).contains("[bleu cheese]"));
    assert!(wrong("---\nname: A\nkind: b\nuse: c\n---\n").contains("there is no part"));
}

#[test]
fn a_file_nearer_to_the_project_wins_and_a_broken_one_harms_nobody() {
    let base = std::env::temp_dir().join(format!("board-frames-{}", std::process::id()));
    let (mine, project) = (base.join("home"), base.join("repo/.white/frameworks"));
    std::fs::create_dir_all(&mine).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(base.join("repo/deep/er")).unwrap();
    std::fs::write(mine.join("party.md"), FORM).unwrap();
    std::fs::write(mine.join("swot.md"), FORM.replace("Party", "Our SWOT")).unwrap();
    std::fs::write(mine.join("README.md"), "Hello").unwrap();
    std::fs::write(project.join("party.md"), FORM.replace("name: Party", "name: Office party")).unwrap();
    std::fs::write(project.join("bad.md"), "nothing").unwrap();
    assert_eq!(project_folder(&base.join("repo/deep/er")), Some(project.clone()));
    // Not on Windows: making a link needs special rights there.
    #[cfg(unix)]
    {
        // Somebody else's repository must not lead White to other files. In the person's own folder links are fine.
        std::fs::write(base.join("secret.md"), "password 1234").unwrap();
        std::os::unix::fs::symlink(base.join("secret.md"), project.join("link.md")).unwrap();
        std::fs::write(base.join("shared.md"), FORM.replace("Party", "Linked")).unwrap();
        std::os::unix::fs::symlink(base.join("shared.md"), mine.join("linked.md")).unwrap();
        assert_eq!(files(&project, true).len(), 2);
        std::fs::create_dir_all(base.join("other/.white")).unwrap();
        std::os::unix::fs::symlink(&mine, base.join("other/.white/frameworks")).unwrap();
        assert_eq!(files(&base.join("other/.white/frameworks"), true).len(), 0);
        std::fs::remove_file(mine.join("linked.md")).unwrap();
    }
    let l = Library::of(Some(&mine), Some(&project));
    assert_eq!(l.forms.len(), BUILT_IN.len() + 1);
    assert_eq!(l.get("party").unwrap().name, "Office party");
    assert!(Path::new(&l.get("party").unwrap().from).ends_with("repo/.white/frameworks/party.md"));
    assert_eq!(l.get("swot").unwrap().name, "Our SWOT");
    assert!(l.broken.len() == 1 && l.broken[0].contains("bad.md: line 1:"), "{:?}", l.broken);
    std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn the_board_says_what_is_still_open() {
    let h = hub("frame-open");
    let c = agent(&h);
    let given = look(&h, &c, "contract for a small client project");
    assert!(given.starts_with("Statement of work: Agree what gets built"), "{given}");
    assert!(given.contains("\nDeliverables:\n  // ") && given.contains("(3 to 7 items)") && given.contains("--- Close to it: "));
    // Asking alone changes nothing on the board.
    assert_eq!(h.state().board.form, "");
    draw(&h, &c, "# Statement of work: shop\nGoal:\n  Orders without calls\nDeliverables:\n  Shop\nPrice and payment:\n  ? What may it cost?\nTimeline:\n  Design\n  Live");
    let said = left(&h, &c).unwrap();
    assert_eq!(h.state().board.form, "statement-of-work");
    assert!(said.starts_with("Statement of work: 1 of 8 parts. Empty: Not included, Who does what, Changes and ownership, Accepted when."), "{said}");
    assert!(said.contains("Needs more: Deliverables (1 of 3), Timeline (no arrows)."), "{said}");
    assert!(said.contains("Waits for an answer: Price and payment."), "{said}");
    draw(&h, &c, "Design -> Live\nIn Deliverables:\nDeliverables:\n  Manual\n  Training\nNot included:\n  Photos\n  Texts\nwho does what:\n  Ana builds\n  Ben decides\nChanges and ownership (two things):\n  Changes cost extra\n  Ben owns all of it\n4. Accepted when:\n  Three orders came through\nWhat may it cost? => 900 for all of it [box, step]");
    assert_eq!(left(&h, &c).unwrap(), "Statement of work: all 8 parts are there.");
    // The board remembers it in its file, and tells the next agent.
    let text = store::write("", "T", &h.state().board, &[]);
    assert!(text.contains("\n  \"framework\": \"statement-of-work\",\n"));
    assert_eq!(store::read(&text).unwrap().board.form, "statement-of-work");
    assert!(words(&h.state(), &h).unwrap().starts_with("Statement of work: all 8"));
}

#[test]
fn an_agent_that_never_asked_hears_nothing() {
    let h = hub("frame-quiet");
    let c = agent(&h);
    draw(&h, &c, "# Shop\nCustomer -> Shop\nGoal:\n  Sell bread");
    assert_eq!(left(&h, &c), None);
    assert_eq!(h.state().board.form, "");
}

#[test]
fn of_two_forms_the_one_that_is_drawn_counts() {
    let h = hub("frame-two");
    let c = agent(&h);
    look(&h, &c, "swot");
    look(&h, &c, "raci");
    draw(&h, &c, "Strengths:\n  Fresh every day\n  Known in town\nThreats:\n  Rent");
    assert!(left(&h, &c).unwrap().starts_with("SWOT: 1 of 6 parts."));
}

#[test]
fn open_names_take_what_is_left() {
    let h = hub("frame-lanes");
    let c = agent(&h);
    look(&h, &c, "swimlanes");
    draw(&h, &c, "# Process: <from what to what>\nStarts and ends with:\n  Order comes\n  Order is paid\nCustomer:\n  Orders\n  Pays\nShop:\n  Packs\nOrders -> Packs -> Pays\nWhere it waits:\n  ! Two days for the label\nMake it better:\n  * Print labels at once");
    let said = left(&h, &c).unwrap();
    assert_eq!(said, "Process with lanes: all 4 parts are there. Still to replace: <from what to what>.");
}

#[test]
fn a_good_board_becomes_a_framework() {
    let h = hub("frame-save");
    let c = agent(&h);
    draw(&h, &c, "Guests (all):\n  Ana\n  Ben\n  Cem\nPlan:\n  Eat -> Dance\nLoose thing");
    let text = from_board(&h.state().board, "Party", "Our party", None).unwrap();
    let form = read("our-party", &text).unwrap();
    assert_eq!(form.name, "Our party");
    assert_eq!(form.parts.iter().map(|p| (p.name.as_str(), p.least, p.joined)).collect::<Vec<_>>(), [("Guests, all", 2, false), ("Plan", 2, true)]);
    assert_eq!(form.parts[0].ask, ["Ana", "Ben"]);
    // One that was made with a form keeps the questions of that form.
    let h = hub("frame-save-2");
    look(&h, &c, "swot");
    draw(&h, &agent(&h), "Strengths:\n  Secret number 42");
    let text = from_board(&h.state().board, "x", "x", ours().get("swot").map(|f| &**f)).unwrap();
    assert!(!text.contains("42") && text.contains("what we do better"), "{text}");
    // Never over an old one.
    let folder = std::env::temp_dir().join(format!("board-save-{}", std::process::id()));
    let path = save(&folder, "Our big party", &text).unwrap();
    assert!(path.ends_with("our-big-party.md"));
    assert!(save(&folder, "Our big party", &text).unwrap_err().contains("already"));
    std::fs::remove_dir_all(folder).unwrap();
    assert!(from_board(&Board::default(), "x", "x", None).is_err());
}

#[test]
fn empty_parts_for_a_person_are_all_there() {
    for f in ours().forms.iter() {
        let h = hub(&format!("frame-start-{}", f.key));
        let me = Who { key: "person:k".into(), name: "Ana".into(), agent: false };
        draw(&h, &me, &f.start());
        let s = h.state();
        let stand = standing(f, &s.board, &s.title);
        let named = f.parts.iter().filter(|p| !has_gap(&p.name)).count();
        assert_eq!(stand.parts.iter().filter(|p| !p.sections.is_empty()).count(), named, "{}", f.key);
        crate::tests::no_overlaps(&s.board);
    }
}
