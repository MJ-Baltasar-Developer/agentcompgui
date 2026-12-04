use agentcompgui::core::claude::{list_sessions, read_session, scan_header};
use agentcompgui::core::model::{Agent, Warning};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude/session-a.jsonl")
}

#[test]
fn finds_three_prompts() {
    let log = read_session(&fixture());
    assert_eq!(log.agent, Agent::Claude);
    assert_eq!(log.session_id, "session-a");
    let texts: Vec<_> = log.prompts.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts, ["Write hello world", "Now add tests", "Third prompt"]);
    assert!(log.prompts[0].at.is_some());
    assert_eq!(log.context_window, None);
}

#[test]
fn dedupes_by_message_id() {
    let log = read_session(&fixture());
    let u = &log.prompts[0].usage;
    assert_eq!(u.output, Some(80)); // 50 once + 30
    assert_eq!(u.input, Some(105));
    assert_eq!(u.cache_write, Some(10));
    assert_eq!(u.cached_input, Some(3000));
}

#[test]
fn thinking_is_separate_and_not_added_to_output() {
    let log = read_session(&fixture());
    let u = &log.prompts[0].usage;
    assert_eq!(u.thinking, Some(20));
    assert_eq!(u.output, Some(80));
    assert_eq!(u.total(), 105 + 10 + 3000 + 80);
}

#[test]
fn subagent_tokens_attributed_by_prompt_id() {
    let log = read_session(&fixture());
    // inline sidechain (10, by time window) + subagent file (40+5+500+60, by promptId)
    assert_eq!(log.prompts[1].usage.subagent, 10 + 605);
    assert_eq!(log.prompts[0].usage.subagent, 0);
    assert_eq!(log.prompts[2].usage.subagent, 0);
    // subagent context never feeds the prompt's context
    assert_eq!(log.prompts[1].usage.context_used, Some(3200));
}

#[test]
fn subagent_falls_back_to_timestamp_when_prompt_id_unmatched() {
    let tmp = TempDir::new().unwrap();
    let src = fixture();
    fs::copy(&src, tmp.path().join("s.jsonl")).unwrap();
    fs::create_dir_all(tmp.path().join("s/subagents")).unwrap();
    let sub = fs::read_to_string(src.with_file_name("session-a/subagents/agent-x.jsonl"))
        .unwrap()
        .replace("\"p2\"", "\"nope\"");
    fs::write(tmp.path().join("s/subagents/agent-x.jsonl"), sub).unwrap();
    let log = read_session(&tmp.path().join("s.jsonl"));
    assert_eq!(log.prompts[1].usage.subagent, 615); // 10:01:20 falls in prompt 2's window
}

#[test]
fn context_used_is_max_per_reply() {
    let log = read_session(&fixture());
    assert_eq!(log.prompts[0].usage.context_used, Some(2005)); // not 1110 + 2005
}

#[test]
fn truncated_last_line_is_skipped() {
    let log = read_session(&fixture());
    assert!(log.warnings.contains(&Warning::BadLines { count: 1 }));
    assert_eq!(log.prompts.len(), 3);
}

#[test]
fn model_ids_exclude_synthetic() {
    let log = read_session(&fixture());
    assert!(!log.model_ids.iter().any(|m| m == "<synthetic>"));
    assert_eq!(log.model_ids, ["claude-opus-5-5"]); // subagent models excluded too
}

#[test]
fn effort_is_last_value_seen() {
    // The fixture switches to "high" for one reply and back: `effort` keeps the
    // last value for display, `efforts` keeps every distinct value.
    let log = read_session(&fixture());
    assert_eq!(log.effort.as_deref(), Some("medium"));
    assert_eq!(log.efforts, ["medium", "high"]);
}

fn assistant(id: &str, effort: &str) -> String {
    format!(
        r#"{{"type":"assistant","isSidechain":false,"effort":"{effort}","message":{{"id":"{id}","model":"claude-opus-5-5","usage":{{"input_tokens":1,"output_tokens":1}}}}}}"#
    )
}

#[test]
fn mixed_effort_is_not_reported_as_medium() {
    use agentcompgui::core::analysis::build_run;
    use agentcompgui::core::prompts::PromptSet;
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("t.jsonl");
    let lines = [
        r#"{"type":"user","turnOrigin":"human","message":{"content":"hi"}}"#.to_string(),
        assistant("m1", "medium"),
        assistant("m2", "high"),
        assistant("m3", "medium"),
    ];
    fs::write(&p, lines.join("\n")).unwrap();
    let log = read_session(&p);
    assert_eq!(log.effort.as_deref(), Some("medium")); // last value, for display
    assert_eq!(log.efforts, ["medium", "high"]);
    let set = PromptSet { id: "t".into(), name: "t".into(), intro: String::new(), prompts: vec![] };
    let run = build_run(&log, &set, &[]);
    let mm: Vec<_> = run.warnings.iter().filter(|w| matches!(w, Warning::EffortMismatch { .. })).collect();
    assert_eq!(mm, vec![&Warning::EffortMismatch { found: "high".into() }]);
}

#[test]
fn empty_model_usage_is_not_a_zero_total() {
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("t.jsonl");
    let lines = [
        r#"{"type":"user","turnOrigin":"human","message":{"content":"hi"}}"#,
        r#"{"type":"cost-state","modelUsage":{}}"#,
    ];
    fs::write(&p, lines.join("\n")).unwrap();
    assert_eq!(read_session(&p).reported_totals, None);
}

#[test]
fn reported_totals_sum_all_models_from_cost_state() {
    let t = read_session(&fixture()).reported_totals.expect("cost-state present");
    assert_eq!(t.input, Some(1010));
    assert_eq!(t.output, Some(205));
    assert_eq!(t.thinking, Some(31));
    assert_eq!(t.cached_input, Some(9000));
    assert_eq!(t.cache_write, Some(50));
}

#[test]
fn no_cost_state_means_none() {
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("t.jsonl");
    fs::write(&p, r#"{"type":"user","turnOrigin":"human","timestamp":"2026-01-01T10:00:00Z","message":{"content":"hi"}}"#).unwrap();
    let log = read_session(&p);
    assert!(log.reported_totals.is_none());
    assert_eq!(log.effort, None);
    assert_eq!(log.prompts.len(), 1);
}

#[test]
fn non_prompt_user_lines_are_ignored() {
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("t.jsonl");
    let lines = [
        r#"{"type":"user","message":{"content":"<task-notification>x"}}"#,
        r#"{"type":"user","message":{"content":"[Request interrupted by user]"}}"#,
        r#"{"type":"user","message":{"content":"<command-name>/x</command-name>"}}"#,
        r#"{"type":"user","turnOrigin":"agent","message":{"content":"from agent"}}"#,
        r#"{"type":"user","message":{"content":"real one"}}"#,
    ];
    fs::write(&p, lines.join("\n")).unwrap();
    let log = read_session(&p);
    assert_eq!(log.prompts.len(), 1);
    assert_eq!(log.prompts[0].text, "real one");
}

#[test]
fn missing_file_does_not_panic() {
    let log = read_session(Path::new("/nonexistent/x.jsonl"));
    assert!(log.prompts.is_empty());
    assert!(!log.warnings.is_empty());
}

fn make_session(root: &Path, proj: &str, id: &str, secs: u64) {
    let d = root.join(proj);
    fs::create_dir_all(&d).unwrap();
    let p = d.join(format!("{id}.jsonl"));
    fs::write(
        &p,
        format!(
            "{{\"type\":\"user\",\"turnOrigin\":\"human\",\"message\":{{\"content\":\"prompt {id}\"}}}}\n{{\"type\":\"assistant\",\"message\":{{\"id\":\"m\",\"model\":\"claude-opus-5-5\"}}}}\n{{\"type\":\"user\",\"message\":{{\"content\":\"second\"}}}}\n"
        ),
    )
    .unwrap();
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
    fs::File::options().write(true).open(&p).unwrap().set_modified(t).unwrap();
}

#[test]
fn list_sessions_newest_first() {
    let tmp = TempDir::new().unwrap();
    make_session(tmp.path(), "-proj-a", "old", 1_700_000_000);
    make_session(tmp.path(), "-proj-b", "new", 1_800_000_000);
    let s = list_sessions(tmp.path());
    let ids: Vec<_> = s.iter().map(|x| x.session_id.as_str()).collect();
    assert_eq!(ids, ["new", "old"]);
    assert_eq!(s[0].first_prompt, "prompt new");
    assert_eq!(s[0].prompt_count_estimate, 2);
    assert!(s[0].modified.is_some());
}

#[test]
fn list_sessions_on_missing_root_is_empty() {
    assert!(list_sessions(Path::new("/nonexistent/root")).is_empty());
}

#[test]
fn list_sessions_reads_only_headers() {
    let mut data = String::from(
        "{\"type\":\"user\",\"turnOrigin\":\"human\",\"message\":{\"content\":\"hello\"}}\n{\"type\":\"assistant\",\"message\":{\"id\":\"m\",\"model\":\"claude-opus-5-5\"}}\n",
    );
    for i in 0..50_000 {
        data.push_str(&format!("{{\"type\":\"user\",\"n\":{i},\"message\":{{\"content\":\"x\"}}}}\n"));
    }
    let (first, model, lines_read) = scan_header(Cursor::new(data));
    assert_eq!(first, "hello");
    assert_eq!(model.as_deref(), Some("claude-opus-5-5"));
    assert!(lines_read < 50, "read {lines_read} lines");
}
