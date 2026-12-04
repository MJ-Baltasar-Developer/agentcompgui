//! Claude Code reader: turns a session JSONL (plus its `subagents/` files) into a `SessionLog`.
//!
//! Field paths are those validated in `docs/log-formats.md` section 3. Files are only ever
//! opened read-only. Anything uncertain becomes a `Warning`.

use crate::core::model::{Agent, RawPrompt, SessionLog, SessionSummary, Usage, Warning};
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

pub fn default_root() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(".claude/projects")
}

const NON_PROMPT_PREFIXES: [&str; 8] = [
    "<command-name>",
    "<command-message>",
    "<local-command-",
    "<system-reminder>",
    "<task-notification>",
    "[Request interrupted",
    "Caveat:",
    "<local-command-caveat>",
];

fn parse_time(v: &Value) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(v.as_str()?).ok().map(|t| t.with_timezone(&Utc))
}

/// `Some(text)` when this `user` line is a real prompt (text may be empty for image-only prompts).
fn prompt_text(v: &Value) -> Option<String> {
    if v["type"] != "user" || v["isSidechain"] == true || v["isMeta"] == true {
        return None;
    }
    if let Some(origin) = v.get("turnOrigin").filter(|o| !o.is_null()) {
        if origin != "human" {
            return None;
        }
    }
    let content = &v["message"]["content"];
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => {
            if blocks.iter().any(|b| b["type"] == "tool_result") {
                return None;
            }
            let texts: Vec<&str> = blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
            if texts.is_empty() {
                if blocks.iter().any(|b| b["type"] == "image") {
                    return Some(String::new());
                }
                return None;
            }
            texts.join("\n")
        }
        _ => return None,
    };
    let trimmed = text.trim_start();
    if NON_PROMPT_PREFIXES.iter().any(|p| trimmed.starts_with(p)) {
        return None;
    }
    Some(text)
}

/// Cheap header scan: (first real prompt text, first `message.model`, lines read).
/// Stops as soon as both are found.
pub fn scan_header<R: BufRead>(mut r: R) -> (String, Option<String>, usize) {
    let (mut prompt, mut model, mut lines) = (None::<String>, None::<String>, 0usize);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match r.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        lines += 1;
        let Ok(v) = serde_json::from_slice::<Value>(&buf) else { continue };
        if prompt.is_none() {
            prompt = prompt_text(&v);
        }
        if model.is_none() {
            model = v["message"]["model"].as_str().filter(|m| *m != "<synthetic>").map(String::from);
        }
        if prompt.is_some() && model.is_some() {
            break;
        }
    }
    (prompt.unwrap_or_default(), model, lines)
}

/// Estimate without JSON parsing: lines holding a user entry that is not a tool result.
fn count_user_lines(path: &Path) -> usize {
    let Ok(f) = File::open(path) else { return 0 };
    let mut r = BufReader::new(f);
    let (mut n, mut buf) = (0, Vec::new());
    loop {
        buf.clear();
        match r.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => return n,
            Ok(_) => {}
        }
        let s = String::from_utf8_lossy(&buf);
        if s.contains("\"type\":\"user\"") && !s.contains("\"tool_result\"") {
            n += 1;
        }
    }
}

fn short_title(text: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 80 {
        format!("{}…", one.chars().take(80).collect::<String>())
    } else {
        one
    }
}

pub fn list_sessions(root: &Path) -> Vec<SessionSummary> {
    let mut out = vec![];
    let Ok(projects) = std::fs::read_dir(root) else { return out };
    for proj in projects.flatten() {
        let Ok(files) = std::fs::read_dir(proj.path()) else { continue };
        for f in files.flatten() {
            let path = f.path();
            if !path.is_file() || path.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let Ok(file) = File::open(&path) else { continue };
            let (first, _model, _) = scan_header(BufReader::new(file));
            out.push(SessionSummary {
                agent: Agent::Claude,
                session_id: path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                title: short_title(&first),
                first_prompt: first,
                modified: std::fs::metadata(&path).and_then(|m| m.modified()).ok().map(DateTime::<Utc>::from),
                prompt_count_estimate: count_user_lines(&path),
                path,
            });
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.modified));
    out
}

fn num(v: &Value) -> Option<u64> {
    v.as_u64()
}

/// Usage of one reply. `None` when the line has no `message.usage` object.
fn reply_usage(v: &Value) -> Option<Usage> {
    let u = v["message"]["usage"].as_object()?;
    let g = |k: &str| u.get(k).and_then(num);
    let (input, cw, cr) = (g("input_tokens"), g("cache_creation_input_tokens"), g("cache_read_input_tokens"));
    let ctx = if input.is_none() && cw.is_none() && cr.is_none() {
        None
    } else {
        Some(input.unwrap_or(0).saturating_add(cw.unwrap_or(0)).saturating_add(cr.unwrap_or(0)))
    };
    Some(Usage {
        input,
        cached_input: cr,
        cache_write: cw,
        output: g("output_tokens"),
        // Already included in output_tokens; kept separately for display only.
        thinking: u.get("output_tokens_details").and_then(|d| d.get("thinking_tokens")).and_then(num),
        subagent: 0,
        context_used: ctx,
    })
}

struct Sub {
    prompt_id: Option<String>,
    at: Option<DateTime<Utc>>,
    total: u64,
}

struct State {
    log: SessionLog,
    prompt_ids: Vec<Option<String>>,
    seen: HashSet<String>,
    subs: Vec<Sub>,
    bad_lines: usize,
    dropped: usize,
    missing_usage: usize,
}

impl State {
    /// Handle one assistant line. `current` is the prompt index replies belong to (main file only).
    fn assistant(&mut self, v: &Value, current: Option<usize>, subagent: bool, file_prompt_id: Option<&str>) {
        if let Some(id) = v["message"]["id"].as_str() {
            if !self.seen.insert(id.to_string()) {
                return;
            }
        }
        let model = v["message"]["model"].as_str();
        let synthetic = model == Some("<synthetic>");
        // Subagents use their own models; only the main thread's models count for the model check.
        if let Some(m) = model.filter(|_| !synthetic && !subagent) {
            if !self.log.model_ids.iter().any(|x| x == m) {
                self.log.model_ids.push(m.to_string());
            }
        }
        let Some(usage) = reply_usage(v) else {
            if !synthetic {
                self.missing_usage += 1;
            }
            return;
        };
        if subagent {
            let pid = file_prompt_id.or_else(|| v["promptId"].as_str()).map(String::from);
            self.subs.push(Sub { prompt_id: pid, at: parse_time(&v["timestamp"]), total: usage.total() });
            return;
        }
        if !synthetic {
            if let Some(e) = v["effort"].as_str() {
                self.log.effort = Some(e.to_string());
                if !self.log.efforts.iter().any(|x| x == e) {
                    self.log.efforts.push(e.to_string());
                }
            }
        }
        match current {
            Some(i) => self.log.prompts[i].usage.add(&usage),
            None => self.dropped += 1,
        }
    }

    fn attach_subagents(&mut self) {
        for s in std::mem::take(&mut self.subs) {
            let by_id = s.prompt_id.as_ref().and_then(|p| self.prompt_ids.iter().position(|x| x.as_ref() == Some(p)));
            let idx = by_id.or_else(|| {
                let at = s.at?;
                self.log.prompts.iter().rposition(|p| p.at.is_some_and(|t| t <= at))
            });
            match idx {
                Some(i) => self.log.prompts[i].usage.subagent = self.log.prompts[i].usage.subagent.saturating_add(s.total),
                None => self.dropped += 1,
            }
        }
    }
}

fn for_each_line(path: &Path, bad: &mut usize, mut f: impl FnMut(Value)) -> std::io::Result<()> {
    let mut r = BufReader::new(File::open(path)?);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        if r.read_until(b'\n', &mut buf)? == 0 {
            return Ok(());
        }
        if buf.iter().all(|b| b.is_ascii_whitespace()) {
            continue;
        }
        match serde_json::from_slice::<Value>(&buf) {
            Ok(v) => f(v),
            Err(_) => *bad += 1,
        }
    }
}

fn reported_totals(v: &Value) -> Option<Usage> {
    // An empty `modelUsage: {}` carries no numbers: not a total of 0.
    let models = v["modelUsage"].as_object().filter(|m| !m.is_empty())?;
    let mut t = Usage { input: Some(0), cached_input: Some(0), cache_write: Some(0), output: Some(0), thinking: Some(0), ..Default::default() };
    for m in models.values() {
        let g = |k: &str| m.get(k).and_then(num).unwrap_or(0);
        t.add(&Usage {
            input: Some(g("inputTokens")),
            cached_input: Some(g("cacheReadInputTokens")),
            cache_write: Some(g("cacheCreationInputTokens")),
            output: Some(g("outputTokens")),
            thinking: Some(g("thinkingTokens")),
            ..Default::default()
        });
    }
    Some(t)
}

pub fn read_session(path: &Path) -> SessionLog {
    let log = SessionLog {
        agent: Agent::Claude,
        session_id: path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
        title: String::new(),
        path: path.to_path_buf(),
        model_ids: vec![],
        effort: None,
        efforts: vec![],
        context_window: None,
        reported_totals: None,
        prompts: vec![],
        warnings: vec![],
    };
    let mut st = State { log, prompt_ids: vec![], seen: HashSet::new(), subs: vec![], bad_lines: 0, dropped: 0, missing_usage: 0 };
    let mut bad = 0;
    let mut current: Option<usize> = None;
    let mut cost: Option<Usage> = None;

    let res = for_each_line(path, &mut bad, |v| match v["type"].as_str() {
        Some("user") => {
            if let Some(text) = prompt_text(&v) {
                st.log.prompts.push(RawPrompt { text, at: parse_time(&v["timestamp"]), usage: Usage::default() });
                st.prompt_ids.push(v["promptId"].as_str().map(String::from));
                current = Some(st.log.prompts.len() - 1);
            }
        }
        Some("assistant") => {
            let side = v["isSidechain"] == true;
            st.assistant(&v, current, side, None);
        }
        Some("cost-state") => {
            if let Some(t) = reported_totals(&v) {
                cost = Some(t);
            }
        }
        _ => {}
    });
    st.bad_lines += bad;
    if let Err(e) = res {
        st.log.warnings.push(Warning::MissingFields { detail: format!("log could not be read: {e}") });
        return st.log;
    }
    st.log.reported_totals = cost;

    // Subagent files: <session-id>/subagents/agent-*.jsonl, read in name order for stable dedup.
    let dir = path.with_extension("").join("subagents");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension().is_some_and(|e| e == "jsonl")
                        && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("agent-"))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    for f in files {
        let mut lines = vec![];
        let mut bad = 0;
        if for_each_line(&f, &mut bad, |v| lines.push(v)).is_err() {
            st.log.warnings.push(Warning::MissingFields { detail: format!("subagent log {} could not be read", f.display()) });
            continue;
        }
        st.bad_lines += bad;
        let pid = lines.iter().find(|v| v["type"] == "user").and_then(|v| v["promptId"].as_str()).map(String::from);
        for v in lines.iter().filter(|v| v["type"] == "assistant") {
            st.assistant(v, None, true, pid.as_deref());
        }
    }
    st.attach_subagents();

    if let Some(p) = st.log.prompts.first() {
        st.log.title = short_title(&p.text);
    }
    if st.bad_lines > 0 {
        st.log.warnings.push(Warning::BadLines { count: st.bad_lines });
    }
    if st.log.prompts.is_empty() {
        st.log.warnings.push(Warning::NoPrompts);
    }
    if st.dropped > 0 {
        st.log.warnings.push(Warning::GenerationsDropped { count: st.dropped });
    }
    if st.missing_usage > 0 {
        st.log.warnings.push(Warning::MissingFields { detail: format!("{} reply line(s) have no token usage", st.missing_usage) });
    }
    if st.log.effort.is_none() && !st.log.prompts.is_empty() {
        st.log.warnings.push(Warning::EffortNotChecked);
    }
    st.log
}
