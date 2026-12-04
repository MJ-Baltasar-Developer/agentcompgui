mod common;

use agentcompgui::core::antigravity::{list_sessions, read_session};
use agentcompgui::core::model::Warning;
use common::pb::{enc_bytes, enc_varint};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const SCHEMA: &str = "
CREATE TABLE `steps` (`idx` integer,`step_type` integer NOT NULL DEFAULT 0,`step_payload` blob,PRIMARY KEY (`idx`));
CREATE TABLE `gen_metadata` (`idx` integer,`data` blob,`size` integer NOT NULL DEFAULT 0,PRIMARY KEY (`idx`));";

#[derive(Clone)]
struct Gen {
    last_step: u64,
    input: Option<u64>,
    cached: Option<u64>,
    output: Option<u64>,
    thinking: Option<u64>,
    visible: Option<u64>,
    ctx: u64,
    window: u64,
    model: &'static str,
    label: &'static str,
}

fn gen(last_step: u64, input: u64, cached: u64, thinking: u64, visible: u64, ctx: u64) -> Gen {
    Gen {
        last_step,
        input: Some(input),
        cached: Some(cached),
        output: Some(thinking + visible),
        thinking: Some(thinking),
        visible: Some(visible),
        ctx,
        window: 512000,
        model: "gemini-4-neon",
        label: "Gemini 4 Neon (Medium)",
    }
}

fn entry(k: &str, v: &str) -> Vec<u8> {
    enc_bytes(20, &[enc_bytes(1, k.as_bytes()), enc_bytes(2, v.as_bytes())].concat())
}

fn encode_gen(g: &Gen) -> Vec<u8> {
    let mut usage = vec![];
    if let Some(v) = g.input { usage.extend(enc_varint(2, v)) }
    if let Some(v) = g.output { usage.extend(enc_varint(3, v)) }
    if let Some(v) = g.cached { usage.extend(enc_varint(5, v)) }
    if let Some(v) = g.thinking { usage.extend(enc_varint(9, v)) }
    if let Some(v) = g.visible { usage.extend(enc_varint(10, v)) }
    let ctx = enc_bytes(10, &[enc_varint(1, g.ctx), enc_varint(4, g.window)].concat());
    let inner = [
        enc_bytes(4, &usage),
        enc_bytes(9, &ctx),
        enc_bytes(19, g.model.as_bytes()),
        entry("last_step_index", &g.last_step.to_string()),
        enc_bytes(21, g.label.as_bytes()),
    ]
    .concat();
    enc_bytes(1, &inner)
}

fn user_payload(text: &str) -> Vec<u8> {
    enc_bytes(19, &enc_bytes(2, text.as_bytes()))
}

fn insert(conn: &Connection, steps: &[(i64, i64, &str)], gens: &[Gen]) {
    for (idx, ty, text) in steps {
        let payload = if *ty == 14 { user_payload(text) } else { vec![] };
        conn.execute("insert into steps (idx, step_type, step_payload) values (?1,?2,?3)", params![idx, ty, payload]).unwrap();
    }
    for (i, g) in gens.iter().enumerate() {
        conn.execute("insert into gen_metadata (idx, data) values (?1,?2)", params![i as i64, encode_gen(g)]).unwrap();
    }
}

fn make_db(dir: &Path, id: &str, steps: &[(i64, i64, &str)], gens: &[Gen]) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(format!("{id}.db"));
    let conn = Connection::open(&p).unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    insert(&conn, steps, gens);
    p
}

const STEPS: &[(i64, i64, &str)] = &[(0, 14, "first"), (1, 15, ""), (2, 132, ""), (3, 15, ""), (4, 14, "second"), (5, 15, "")];

fn two_prompt_db(tmp: &TempDir) -> PathBuf {
    let gens = [gen(0, 100, 10, 5, 5, 1000), gen(2, 200, 20, 6, 4, 3000), gen(4, 50, 0, 2, 8, 2000)];
    make_db(&tmp.path().join("conversations"), "abc", STEPS, &gens)
}

#[test]
fn two_prompts_sum_generations() {
    let tmp = TempDir::new().unwrap();
    let log = read_session(&two_prompt_db(&tmp));
    assert_eq!(log.session_id, "abc");
    assert_eq!(log.prompts.len(), 2);
    assert_eq!(log.prompts[0].text, "first");
    assert_eq!(log.prompts[1].text, "second");
    let u = &log.prompts[0].usage;
    assert_eq!((u.input, u.cached_input, u.output, u.thinking), (Some(300), Some(30), Some(20), Some(11)));
    assert_eq!(u.context_used, Some(3000));
    let u = &log.prompts[1].usage;
    assert_eq!((u.input, u.cached_input, u.output, u.thinking, u.context_used), (Some(50), Some(0), Some(10), Some(2), Some(2000)));
    assert!(log.warnings.is_empty(), "{:?}", log.warnings);
}

#[test]
fn model_and_window_read() {
    let tmp = TempDir::new().unwrap();
    let log = read_session(&two_prompt_db(&tmp));
    assert_eq!(log.model_ids, vec!["gemini-4-neon"]);
    assert_eq!(log.context_window, Some(512000));
    assert_eq!(log.effort.as_deref(), Some("Gemini 4 Neon (Medium)"));
}

#[test]
fn model_switch_keeps_both_ids_in_order() {
    let tmp = TempDir::new().unwrap();
    let mut carbon = gen(0, 1, 1, 1, 1, 10);
    carbon.model = "gemini-4-carbon";
    carbon.label = "Gemini 4 Carbon (Medium)";
    let neon = gen(4, 1, 1, 1, 1, 10);
    let p = make_db(&tmp.path().join("conversations"), "m", STEPS, &[carbon, neon]);
    let log = read_session(&p);
    assert_eq!(log.model_ids, vec!["gemini-4-carbon", "gemini-4-neon"]);
    assert_eq!(log.effort.as_deref(), Some("Gemini 4 Neon (Medium)"));
    assert_eq!(log.efforts, vec!["Gemini 4 Carbon (Medium)", "Gemini 4 Neon (Medium)"]);
}

#[test]
fn mixed_effort_labels_are_all_kept() {
    let tmp = TempDir::new().unwrap();
    let mut high = gen(0, 1, 1, 1, 1, 10);
    high.label = "Gemini 4 Neon (High)";
    let p = make_db(&tmp.path().join("conversations"), "e", STEPS, &[high, gen(4, 1, 1, 1, 1, 10)]);
    let log = read_session(&p);
    assert_eq!(log.effort.as_deref(), Some("Gemini 4 Neon (Medium)"));
    assert_eq!(log.efforts, vec!["Gemini 4 Neon (High)", "Gemini 4 Neon (Medium)"]);
}

#[test]
fn output_mismatch_warns() {
    let tmp = TempDir::new().unwrap();
    let mut g = gen(0, 1, 1, 5, 5, 10);
    g.output = Some(99);
    let p = make_db(&tmp.path().join("conversations"), "o", STEPS, &[g]);
    assert!(read_session(&p).warnings.contains(&Warning::OutputMismatch { gen: 0 }));
}

#[test]
fn absent_cached_is_zero_but_absent_input_warns() {
    let tmp = TempDir::new().unwrap();
    let mut g = gen(0, 7, 0, 1, 1, 10);
    g.cached = None;
    let p = make_db(&tmp.path().join("conversations"), "c", STEPS, &[g]);
    let log = read_session(&p);
    assert_eq!(log.prompts[0].usage.cached_input, Some(0));
    assert!(log.warnings.is_empty(), "{:?}", log.warnings);

    let mut g = gen(0, 7, 0, 1, 1, 10);
    g.input = None;
    let p = make_db(&tmp.path().join("conversations"), "d", STEPS, &[g]);
    let log = read_session(&p);
    assert!(log.warnings.iter().any(|w| matches!(w, Warning::MissingFields { .. })));
    assert_eq!(log.prompts[0].usage.input, None);
}

#[test]
fn no_prompts_and_context_range_warn() {
    let tmp = TempDir::new().unwrap();
    let p = make_db(&tmp.path().join("conversations"), "e", &[], &[]);
    assert!(read_session(&p).warnings.contains(&Warning::NoPrompts));

    let over = gen(0, 1, 1, 1, 1, 600000);
    let p = make_db(&tmp.path().join("conversations"), "f", STEPS, &[over]);
    assert!(read_session(&p).warnings.contains(&Warning::ContextOutOfRange));
    let zero = gen(0, 1, 1, 1, 1, 0);
    let p = make_db(&tmp.path().join("conversations"), "g", STEPS, &[zero]);
    assert!(read_session(&p).warnings.contains(&Warning::ContextOutOfRange));
}

#[test]
fn generation_before_first_prompt_is_dropped_with_warning() {
    let tmp = TempDir::new().unwrap();
    let steps = [(0, 15, ""), (1, 14, "p"), (2, 15, "")];
    let p = make_db(&tmp.path().join("conversations"), "h", &steps, &[gen(0, 9, 0, 1, 1, 10), gen(1, 5, 0, 1, 1, 10)]);
    let log = read_session(&p);
    assert_eq!(log.prompts[0].usage.input, Some(5));
    assert!(log.warnings.contains(&Warning::GenerationsDropped { count: 1 }));
}

#[test]
fn missing_root_lists_nothing() {
    let tmp = TempDir::new().unwrap();
    assert!(list_sessions(&[tmp.path().join("nope")]).is_empty());
}

fn make_summaries(root: &Path, rows: &[(&str, &str, &str, &str)]) {
    let conn = Connection::open(root.join("conversation_summaries.db")).unwrap();
    conn.execute_batch(
        "CREATE TABLE `conversation_summaries` (`conversation_id` text,`title` text NOT NULL DEFAULT \"\",`preview` text NOT NULL DEFAULT \"\",`step_count` integer NOT NULL DEFAULT 0,`last_modified_time` datetime NOT NULL,`parent_conversation_id` text NOT NULL DEFAULT \"\",PRIMARY KEY (`conversation_id`))",
    )
    .unwrap();
    for (id, title, time, parent) in rows {
        conn.execute(
            "insert into conversation_summaries (conversation_id,title,preview,last_modified_time,parent_conversation_id) values (?1,?2,'prev',?3,?4)",
            params![id, title, time, parent],
        )
        .unwrap();
    }
}

#[test]
fn list_sessions_reads_titles() {
    let tmp = TempDir::new().unwrap();
    make_summaries(
        tmp.path(),
        &[("abc", "My chat", "2026-12-02 01:59:34.92949454+00:00", ""), ("old", "Zero time", "0001-01-01 00:00:00+00:00", "")],
    );
    let list = list_sessions(&[tmp.path().to_path_buf()]);
    assert_eq!(list.len(), 2);
    let s = list.iter().find(|s| s.session_id == "abc").unwrap();
    assert_eq!(s.title, "My chat");
    assert_eq!(s.first_prompt, "prev");
    assert_eq!(s.path, tmp.path().join("conversations").join("abc.db"));
    let m = s.modified.unwrap();
    assert_eq!(m.format("%Y-%m-%d %H:%M:%S").to_string(), "2026-12-02 01:59:34");
    assert!(list.iter().find(|s| s.session_id == "old").unwrap().modified.is_none());
}

#[test]
fn read_session_uses_summary_title() {
    let tmp = TempDir::new().unwrap();
    make_summaries(tmp.path(), &[("abc", "My chat", "2026-12-02 01:59:34+00:00", "")]);
    let log = read_session(&two_prompt_db(&tmp));
    assert_eq!(log.title, "My chat");
}

#[test]
fn child_conversation_tokens_go_to_subagent() {
    let tmp = TempDir::new().unwrap();
    make_summaries(
        tmp.path(),
        &[("abc", "P", "2026-12-02 01:59:34+00:00", ""), ("kid", "K", "2026-12-02 02:00:00+00:00", "abc")],
    );
    let parent = two_prompt_db(&tmp);
    let kid_steps = [(0, 14, "task"), (1, 15, "")];
    make_db(&tmp.path().join("conversations"), "kid", &kid_steps, &[gen(0, 40, 10, 3, 2, 100)]);
    let log = read_session(&parent);
    assert_eq!(log.prompts[0].usage.subagent, 0);
    assert_eq!(log.prompts[1].usage.subagent, 40 + 10 + 5);
    assert!(log.warnings.iter().any(|w| matches!(w, Warning::FormatUnverified { what } if what.contains("last prompt"))));
}

#[test]
fn child_with_no_prompts_warns_parent() {
    let tmp = TempDir::new().unwrap();
    make_summaries(tmp.path(), &[("abc", "P", "2026-12-02 01:59:34+00:00", ""), ("kid", "K", "2026-12-02 02:00:00+00:00", "abc")]);
    let parent = two_prompt_db(&tmp);
    make_db(&tmp.path().join("conversations"), "kid", &[], &[]);
    let log = read_session(&parent);
    assert!(log.warnings.iter().any(|w| matches!(w, Warning::FormatUnverified { what } if what.contains("too low"))));
}

#[test]
fn parent_cycle_terminates() {
    let tmp = TempDir::new().unwrap();
    make_summaries(tmp.path(), &[("abc", "P", "2026-12-02 01:59:34+00:00", "kid"), ("kid", "K", "2026-12-02 02:00:00+00:00", "abc")]);
    let parent = two_prompt_db(&tmp);
    make_db(&tmp.path().join("conversations"), "kid", &[(0, 14, "t"), (1, 15, "")], &[gen(0, 40, 10, 3, 2, 100)]);
    let log = read_session(&parent);
    assert_eq!(log.prompts[1].usage.subagent, 55);
}

#[test]
fn grandchild_counted_once() {
    let tmp = TempDir::new().unwrap();
    make_summaries(
        tmp.path(),
        &[
            ("abc", "P", "2026-12-02 01:59:34+00:00", ""),
            ("kid", "K", "2026-12-02 02:00:00+00:00", "abc"),
            ("gk", "G", "2026-12-02 02:00:00+00:00", "kid"),
        ],
    );
    let parent = two_prompt_db(&tmp);
    let dir = tmp.path().join("conversations");
    make_db(&dir, "kid", &[(0, 14, "t"), (1, 15, "")], &[gen(0, 40, 10, 3, 2, 100)]);
    make_db(&dir, "gk", &[(0, 14, "t"), (1, 15, "")], &[gen(0, 100, 0, 1, 1, 100)]);
    let log = read_session(&parent);
    // kid (55) + its own child gk (102), counted once via kid; gk is not a direct child of abc.
    assert_eq!(log.prompts[1].usage.subagent, 55 + 102);
}

#[test]
fn missing_child_db_or_no_children_adds_nothing() {
    let tmp = TempDir::new().unwrap();
    make_summaries(tmp.path(), &[("abc", "P", "2026-12-02 01:59:34+00:00", ""), ("kid", "K", "2026-12-02 02:00:00+00:00", "abc")]);
    let log = read_session(&two_prompt_db(&tmp));
    assert!(log.prompts.iter().all(|p| p.usage.subagent == 0));
}

#[test]
fn cli_root_adds_unverified_warning() {
    let tmp = TempDir::new().unwrap();
    let p = make_db(&tmp.path().join("antigravity-cli").join("conversations"), "x", STEPS, &[gen(0, 1, 1, 1, 1, 10)]);
    let log = read_session(&p);
    assert!(log.warnings.iter().any(|w| matches!(w, Warning::FormatUnverified { what } if what.contains("CLI"))));
}

#[test]
fn copy_failure_gives_warning() {
    let tmp = TempDir::new().unwrap();
    let log = read_session(&tmp.path().join("conversations").join("gone.db"));
    assert!(log.prompts.is_empty());
    assert!(log.warnings.iter().any(|w| matches!(w, Warning::CopyFailed { .. })));
}

#[test]
fn reads_from_copy_with_wal() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("conversations");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("w.db");
    let conn = Connection::open(&p).unwrap();
    conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0)).unwrap();
    conn.execute_batch("PRAGMA wal_autocheckpoint=0;").unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    insert(&conn, STEPS, &[gen(0, 123, 0, 1, 1, 10)]);
    let wal = dir.join("w.db-wal");
    assert!(std::fs::metadata(&wal).unwrap().len() > 0);
    let meta = |f: &Path| {
        let m = std::fs::metadata(f).unwrap();
        (m.len(), m.modified().unwrap())
    };
    let (db_before, wal_before) = (meta(&p), meta(&wal));

    let log = read_session(&p);
    assert_eq!(log.prompts[0].usage.input, Some(123));
    assert_eq!(meta(&p), db_before);
    assert_eq!(meta(&wal), wal_before);
    drop(conn);
}
