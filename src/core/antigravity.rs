//! Antigravity reader: turns a conversation `.db` into a `SessionLog`.
//!
//! Field paths are those validated in `docs/log-formats.md` section 1. The database trio
//! (`.db`, `-wal`, `-shm`) is always copied to a temp dir first; the original is never opened.

use crate::core::model::{Agent, RawPrompt, SessionLog, SessionSummary, Usage, Warning};
use crate::core::protobuf::{get_map, get_str, get_u64, walk};
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const SUMMARIES_DB: &str = "conversation_summaries.db";

pub fn default_roots() -> Vec<PathBuf> {
    match dirs::home_dir() {
        Some(h) => vec![h.join(".gemini/antigravity"), h.join(".gemini/antigravity-cli")],
        None => vec![],
    }
}

/// Copy `src` (+ `-wal`, `-shm` when present) into `dest_dir`; returns the copied `.db` path.
pub fn copy_db_trio(src: &Path, dest_dir: &Path) -> std::io::Result<PathBuf> {
    let name = src
        .file_name()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has no file name"))?
        .to_string_lossy()
        .to_string();
    std::fs::copy(src, dest_dir.join(&name))?;
    for suffix in ["-wal", "-shm"] {
        let from = src.with_file_name(format!("{name}{suffix}"));
        if from.exists() {
            std::fs::copy(&from, dest_dir.join(format!("{name}{suffix}")))?;
        }
    }
    Ok(dest_dir.join(name))
}

/// Open a copied db. Read-write on the copy so a WAL can be recovered; the original is untouched.
fn open_copy(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
}

fn parse_time(s: &str) -> Option<DateTime<Utc>> {
    if let Ok(t) = DateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f%:z") {
        return Some(t.with_timezone(&Utc)).filter(|t| t.timestamp() > 0);
    }
    let n = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f").ok()?;
    Some(Utc.from_utc_datetime(&n)).filter(|t| t.timestamp() > 0)
}

struct SummaryRow {
    id: String,
    title: String,
    preview: String,
    modified: Option<DateTime<Utc>>,
    parent: String,
}

/// All rows of a root's `conversation_summaries.db` (read from a copy). Empty on any failure.
fn read_summaries(root: &Path) -> Vec<SummaryRow> {
    let src = root.join(SUMMARIES_DB);
    if !src.exists() {
        return vec![];
    }
    let Ok(tmp) = TempDir::new() else { return vec![] };
    let Ok(copy) = copy_db_trio(&src, tmp.path()) else { return vec![] };
    let Ok(conn) = open_copy(&copy) else { return vec![] };
    let Ok(mut stmt) = conn.prepare(
        "select conversation_id, title, preview, last_modified_time, parent_conversation_id from conversation_summaries",
    ) else {
        return vec![];
    };
    let Ok(rows) = stmt.query_map([], |r| {
        let t: String = r.get::<_, Option<String>>(3)?.unwrap_or_default();
        Ok(SummaryRow {
            id: r.get(0)?,
            title: r.get(1)?,
            preview: r.get(2)?,
            modified: parse_time(&t),
            parent: r.get(4)?,
        })
    }) else {
        return vec![];
    };
    rows.flatten().collect()
}

pub fn list_sessions(roots: &[PathBuf]) -> Vec<SessionSummary> {
    let mut out = vec![];
    for root in roots {
        for r in read_summaries(root) {
            out.push(SessionSummary {
                agent: Agent::Antigravity,
                path: root.join("conversations").join(format!("{}.db", r.id)),
                session_id: r.id,
                title: r.title,
                first_prompt: r.preview,
                modified: r.modified,
                prompt_count_estimate: 0,
            });
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.modified));
    out
}

fn empty_log(db_path: &Path) -> SessionLog {
    SessionLog {
        agent: Agent::Antigravity,
        session_id: db_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        title: String::new(),
        path: db_path.to_path_buf(),
        model_ids: vec![],
        effort: None,
        efforts: vec![],
        context_window: None,
        reported_totals: None,
        prompts: vec![],
        warnings: vec![],
    }
}

/// Per-generation numbers, before assignment to a prompt.
struct Gen {
    step: i64,
    usage: Usage,
    model: Option<String>,
    label: Option<String>,
    window: Option<u64>,
}

fn decode_gen(idx: usize, data: &[u8], warnings: &mut Vec<Warning>) -> Option<Gen> {
    let f = walk(data)?;
    let (input, output, thinking) = (get_u64(&f, "1.4.2"), get_u64(&f, "1.4.3"), get_u64(&f, "1.4.9"));
    if input.is_none() || output.is_none() {
        warnings.push(Warning::MissingFields {
            detail: format!("generation {idx} lacks input or output tokens"),
        });
    }
    if let (Some(o), Some(t), Some(v)) = (output, thinking, get_u64(&f, "1.4.10")) {
        if o != t + v {
            warnings.push(Warning::OutputMismatch { gen: idx });
        }
    }
    let step = get_map(&f, "1.20").into_iter().find(|(k, _)| k == "last_step_index").and_then(|(_, v)| v.parse::<i64>().ok());
    let step = step?;
    Some(Gen {
        step,
        usage: Usage {
            input,
            // 1.4.5 is absent (not 0) on cache-miss generations.
            cached_input: Some(get_u64(&f, "1.4.5").unwrap_or(0)),
            cache_write: None,
            output,
            thinking,
            subagent: 0,
            context_used: get_u64(&f, "1.9.10.1"),
        },
        model: get_str(&f, "1.19"),
        label: get_str(&f, "1.21"),
        window: get_u64(&f, "1.9.10.4"),
    })
}

pub fn read_session(db_path: &Path) -> SessionLog {
    read_session_inner(db_path, &mut vec![])
}

/// `visited` holds the ids of conversations already being read (cycle and double-count guard).
fn read_session_inner(db_path: &Path, visited: &mut Vec<String>) -> SessionLog {
    let mut log = empty_log(db_path);
    let copy_failed = |log: &mut SessionLog, detail: String| log.warnings.push(Warning::CopyFailed { detail });
    let tmp = match TempDir::new() {
        Ok(t) => t,
        Err(e) => {
            copy_failed(&mut log, e.to_string());
            return log;
        }
    };
    let copy = match copy_db_trio(db_path, tmp.path()) {
        Ok(c) => c,
        Err(e) => {
            copy_failed(&mut log, e.to_string());
            return log;
        }
    };
    let conn = match open_copy(&copy) {
        Ok(c) => c,
        Err(e) => {
            copy_failed(&mut log, format!("cannot open copy: {e}"));
            return log;
        }
    };
    if let Err(e) = fill_from_db(&conn, &mut log) {
        log.warnings.push(Warning::MissingFields { detail: format!("database could not be read: {e}") });
    }
    if db_path.components().any(|c| c.as_os_str() == "antigravity-cli") {
        log.warnings.push(Warning::FormatUnverified { what: "Antigravity CLI log format".into() });
    }
    visited.push(log.session_id.clone());
    attach_children(db_path, &mut log, visited);
    log
}

fn fill_from_db(conn: &Connection, log: &mut SessionLog) -> rusqlite::Result<()> {
    // Prompts: step_type 14, text at payload path 19.2.
    let mut idxs: Vec<i64> = vec![];
    let mut stmt = conn.prepare("select idx, step_payload from steps where step_type = 14 order by idx")?;
    for r in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<Vec<u8>>>(1)?)))? {
        let (idx, payload) = r?;
        let text = payload.and_then(|p| walk(&p)).and_then(|f| get_str(&f, "19.2"));
        if text.is_none() {
            log.warnings.push(Warning::MissingFields { detail: format!("prompt text missing at step {idx}") });
        }
        idxs.push(idx);
        log.prompts.push(RawPrompt { text: text.unwrap_or_default(), at: None, usage: Usage::default() });
    }
    if log.prompts.is_empty() {
        log.warnings.push(Warning::NoPrompts);
    }

    let mut stmt = conn.prepare("select idx, data from gen_metadata order by idx")?;
    let rows: Vec<(i64, Vec<u8>)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default())))?.collect::<Result<_, _>>()?;

    let (mut dropped, mut context_bad) = (0usize, false);
    for (i, (_, data)) in rows.iter().enumerate() {
        let Some(g) = decode_gen(i, data, &mut log.warnings) else {
            dropped += 1;
            continue;
        };
        if let Some(m) = g.model {
            if !log.model_ids.contains(&m) {
                log.model_ids.push(m);
            }
        }
        if let Some(label) = g.label {
            if !log.efforts.contains(&label) {
                log.efforts.push(label.clone());
            }
            log.effort = Some(label);
        }
        if g.window.is_some() {
            log.context_window = log.context_window.max(g.window);
        }
        let Some(p) = idxs.iter().rposition(|&s| s <= g.step) else {
            dropped += 1;
            continue;
        };
        if let Some(used) = g.usage.context_used {
            if used == 0 || g.window.is_some_and(|w| used > w) {
                context_bad = true;
            }
        }
        log.prompts[p].usage.add(&g.usage);
    }
    if dropped > 0 {
        log.warnings.push(Warning::GenerationsDropped { count: dropped });
    }
    if context_bad {
        log.warnings.push(Warning::ContextOutOfRange);
    }
    if log.effort.is_none() && !rows.is_empty() {
        log.warnings.push(Warning::EffortNotChecked);
    }
    Ok(())
}

/// Title from the summaries db, and child conversations' tokens added to `subagent`.
/// Child format is unverified: a missing link or missing child db silently adds nothing.
fn attach_children(db_path: &Path, log: &mut SessionLog, visited: &mut Vec<String>) {
    let Some(root) = db_path.parent().and_then(|c| c.parent()) else { return };
    let rows = read_summaries(root);
    if let Some(me) = rows.iter().find(|r| r.id == log.session_id) {
        log.title = me.title.clone();
    }
    // Prompts carry no timestamps yet, so every child goes to the last prompt.
    let (mut attributed, mut child_problem) = (false, false);
    for child in rows.iter().filter(|r| r.parent == log.session_id) {
        if visited.contains(&child.id) {
            continue;
        }
        let child_path = root.join("conversations").join(format!("{}.db", child.id));
        if !child_path.exists() {
            continue;
        }
        let child_log = read_session_inner(&child_path, visited);
        if !child_log.warnings.is_empty() || child_log.prompts.is_empty() {
            child_problem = true;
        }
        let total: u64 = child_log.prompts.iter().map(|p| p.usage.total()).fold(0, u64::saturating_add);
        if let Some(last) = log.prompts.last_mut() {
            last.usage.subagent = last.usage.subagent.saturating_add(total);
            attributed = true;
        }
    }
    if child_problem {
        log.warnings.push(Warning::FormatUnverified {
            what: "a child (subagent) conversation had warnings or no prompts, so the subagent total may be too low".into(),
        });
    }
    if attributed {
        log.warnings.push(Warning::FormatUnverified {
            what: "child (subagent) tokens were attributed to the last prompt because timing is unknown".into(),
        });
    }
}
