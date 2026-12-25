//! What the programs report, and what is believed of it.

use super::local::{address, lines_of};
use super::probe::judge;
use super::{Done, claude_says, codex_says};
use serde_json::json;

#[test]
fn claude_code_is_stopped_when_it_has_more_than_the_board() {
    let start = |tools: &[&str]| json!({ "type": "system", "subtype": "init", "session_id": "s1", "tools": tools });
    let mut d = Done::default();
    assert_eq!(claude_says(&start(&["mcp__white__draw", "mcp__white__look"]), &mut d), Ok(false));
    assert_eq!(d.talk.as_deref(), Some("s1"));
    let e = claude_says(&start(&["mcp__white__draw", "Bash", "mcp__other__send"]), &mut d).unwrap_err();
    assert!(e.contains("Bash, mcp__other__send") && e.contains("stopped it before it could do anything"), "{e}");
    assert!(claude_says(&start(&[]), &mut d).unwrap_err().contains("did not get the tools"));
}

#[test]
fn an_answer_is_taken_from_the_tool_or_from_the_last_words() {
    let mut d = Done::default();
    let says = |c: serde_json::Value| json!({ "type": "assistant", "message": { "content": [c] } });
    claude_says(&says(json!({ "type": "text", "text": "Let me look." })), &mut d).unwrap();
    assert_eq!((d.said, d.last.as_str()), (false, "Let me look."));
    claude_says(&says(json!({ "type": "tool_use", "name": "mcp__white__say", "input": {} })), &mut d).unwrap();
    assert!(d.said);
    assert_eq!(claude_says(&json!({ "type": "result", "is_error": false, "result": "Done." }), &mut d), Ok(true));
    assert_eq!(d.last, "Done.");
    let e = claude_says(&json!({ "type": "result", "subtype": "success", "is_error": true, "result": "Not logged in. Please run /login" }), &mut d).unwrap_err();
    assert_eq!(e, "Claude Code says: Not logged in. Please run /login");
}

#[test]
fn codex_is_stopped_when_it_reaches_for_something_else() {
    let mut d = Done::default();
    let item = |i: serde_json::Value| json!({ "type": "item.completed", "item": i });
    assert_eq!(codex_says(&json!({ "type": "thread.started", "thread_id": "t1" }), &mut d), Ok(false));
    codex_says(&item(json!({ "type": "tool_call", "tool": "exec" })), &mut d).unwrap();
    codex_says(&item(json!({ "type": "mcp_tool_call", "server": "white", "tool": "say" })), &mut d).unwrap();
    codex_says(&item(json!({ "type": "agent_message", "text": "Drawn." })), &mut d).unwrap();
    assert_eq!((d.talk.as_deref(), d.said, d.last.as_str()), (Some("t1"), true, "Drawn."));
    codex_says(&item(json!({ "type": "mcp_tool_call", "server": "codex", "tool": "list_mcp_resources" })), &mut d).unwrap();
    for other in [json!({ "type": "command_execution", "command": "ls" }), json!({ "type": "file_change" }), json!({ "type": "web_search" }), json!({ "type": "mcp_tool_call", "server": "mail", "tool": "send" })] {
        assert!(codex_says(&item(other), &mut d).unwrap_err().contains("stopped it"));
    }
    assert_eq!(codex_says(&json!({ "type": "error", "message": "Reconnecting... 1/5" }), &mut d), Ok(false));
    assert!(codex_says(&json!({ "type": "turn.failed", "error": { "message": "You have hit your usage limit." } }), &mut d).unwrap_err().ends_with("You have hit your usage limit."));
    assert_eq!(codex_says(&json!({ "type": "turn.completed" }), &mut d), Ok(true));
}

#[test]
fn a_codex_that_could_do_more_is_not_called() {
    let tools = |more: &[&str]| ["exec", "mcp__white__draw", "clock__curr_time"].iter().chain(more).map(|s| s.to_string()).collect::<Vec<_>>();
    let denied = "TRIED apply_patch verification failed: Failed to read file to update : Operation not permitted (os error 1)";
    assert_eq!(judge(&tools(&["apply_patch"]), Some(denied), true), Ok(()));
    assert_eq!(judge(&tools(&[]), None, true), Ok(()));
    for (more, tried, untouched, why) in [
        (&["exec_command"][..], None, true, "exec_command"),
        (&["web_search"], None, true, "web_search"),
        (&["mcp__mail__send"], None, true, "mcp__mail__send"),
        (&["apply_patch"], Some("Failed to find expected lines in :\nwrong line"), true, "read a file"),
        (&["apply_patch"], Some(denied), false, "change a file"),
        (&["apply_patch"], None, true, "could not be seen"),
        (&["apply_patch"], Some("something new"), true, "could not be seen"),
    ] {
        assert!(judge(&tools(more), tried, untouched).unwrap_err().contains(why), "{more:?} {tried:?}");
    }
}

#[test]
fn a_model_is_only_asked_on_this_computer() {
    assert_eq!(address("http://127.0.0.1:1234/v1").unwrap(), ("127.0.0.1".into(), 1234, "/v1".into()));
    assert_eq!(address("http://localhost:11434").unwrap(), ("localhost".into(), 11434, "/v1".into()));
    assert_eq!(address("http://[::1]:80/a/").unwrap().2, "/a");
    for bad in ["http://example.com:80/v1", "https://127.0.0.1:1/v1", "http://127.0.0.1", "http://127.0.0.1.evil.com:80/", "http://127.0.0.1@evil.com:80/", "http://127.0.0.1:0/", "file:///etc", "http://127.0.0.1:80/v1 HTTP/1.1"] {
        assert!(address(bad).is_err(), "{bad}");
    }
}

#[test]
fn lines_are_found_in_whatever_a_small_model_writes() {
    assert_eq!(lines_of("A -> B\n// Done"), "A -> B\n// Done");
    assert_eq!(lines_of("<think>A -> X?</think>\n\nA -> B"), "A -> B");
    assert_eq!(lines_of("Here you are:\n```chalk\nA -> B\n  C\n```\n// Drawn\nHope it helps"), "A -> B\n  C\n\n// Drawn");
    assert_eq!(lines_of("```\nA -> B\n```"), "A -> B");
}

#[test]
fn the_lines_of_a_call_are_read_while_they_are_written() {
    use super::ahead::lines_in;
    let whole = serde_json::json!({ "lines": "A -> B: \"x\"\n\u{1F6A2} é\nC\\D" }).to_string().replace('\u{1F6A2}', "\\ud83d\\udea2").replace('é', "\\u00e9");
    let mut last = String::new();
    for k in 0..=whole.len() {
        if let Some(now) = lines_in(&whole[..k]) {
            assert!(now.starts_with(&last), "{now:?} after {last:?}");
            last = now;
        }
    }
    assert_eq!(last, "A -> B: \"x\"\n\u{1F6A2} é\nC\\D");
    assert_eq!(lines_in(r#"{"lines":"A","page":"B"}"#).as_deref(), Some("A"));
    assert_eq!(lines_in(r#"{"page":"B","lines":"A"}"#), None);
    assert_eq!(lines_in(r#"{"li"#), None);
}

#[test]
fn trouble_says_what_to_do() {
    for (text, next) in [
        ("Claude Code says: Not logged in. Please run /login", "login"),
        ("Codex says: You have hit your usage limit.", "later"),
        ("Nothing answers at http://127.0.0.1:1/v1. Is the model running?", "start"),
        ("White did not call Codex: it could read a file.", "other"),
        ("Claude took longer than ten minutes, so it was stopped.", "again"),
    ] {
        assert_eq!(super::next(text), next, "{text}");
    }
}
