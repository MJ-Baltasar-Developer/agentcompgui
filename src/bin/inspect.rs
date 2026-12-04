//! Dev tool: `cargo run --bin inspect -- <path>`. Prints to stdout only.
//!
//! * `<conv>.db`   (Antigravity): copies the db/-wal/-shm trio to a temp dir, then prints the
//!   decoded `1.4.*`, `1.9.10.*`, `1.19`, `1.20` fields of every `gen_metadata` row, the sanity
//!   checks, and the step-type histogram.
//! * `<conv>.db --paths`: also prints every decoded path of the first 3 rows (values: varints and
//!   short strings only).
//! * `<conv>.db --steps`: lists step 14 / 15 payload paths (no text values) to locate prompt text.
//! * `<session>.jsonl` (Claude): per-prompt usage sums, deduplicated by `message.id`.
//!
//! * `--list-sessions`: times both session scans on the real home directory; prints counts and
//!   elapsed milliseconds only (no titles, no ids).
//!
//! Output may contain prompt text lengths and model ids; it never writes anywhere.
use agentcompgui::core::protobuf::{get_map, get_str, get_u64, walk, PbValue};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--list-sessions") {
        list_sessions();
        return;
    }
    let Some(path) = args.first() else {
        eprintln!("usage: inspect <conversation.db | session.jsonl> [--paths] [--steps] | inspect --list-sessions");
        std::process::exit(2);
    };
    let flags: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let res = if path.ends_with(".jsonl") { jsonl(path) } else { sqlite(path, &flags) };
    if let Err(e) = res {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn list_sessions() {
    use agentcompgui::core::{antigravity, claude};
    let t = std::time::Instant::now();
    let c = claude::list_sessions(&claude::default_root());
    let a = antigravity::list_sessions(&antigravity::default_roots());
    println!("claude sessions: {}, antigravity sessions: {}, elapsed: {} ms", c.len(), a.len(), t.elapsed().as_millis());
}

fn sqlite(path: &str, flags: &[&str]) -> Result<(), String> {
    let tmp = tempfile::TempDir::new().map_err(|e| e.to_string())?;
    let copy = agentcompgui::core::antigravity::copy_db_trio(Path::new(path), tmp.path()).map_err(|e| e.to_string())?;
    let conn = Connection::open_with_flags(&copy, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;

    let mut hist: BTreeMap<i64, u32> = BTreeMap::new();
    let mut user_steps: Vec<i64> = vec![];
    let mut stmt = conn.prepare("select idx, step_type from steps order by idx").map_err(|e| e.to_string())?;
    for r in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))).map_err(|e| e.to_string())? {
        let (idx, t) = r.map_err(|e| e.to_string())?;
        *hist.entry(t).or_default() += 1;
        if t == 14 {
            user_steps.push(idx);
        }
    }
    println!("step_type histogram: {hist:?}");
    println!("user steps (type 14) at idx: {user_steps:?}");

    if flags.contains(&"--steps") {
        let mut s = conn
            .prepare("select idx, step_type, step_payload from steps where step_type in (14,15) order by idx limit 6")
            .map_err(|e| e.to_string())?;
        for r in s
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Vec<u8>>(2)?)))
            .map_err(|e| e.to_string())?
        {
            let (idx, t, p) = r.map_err(|e| e.to_string())?;
            println!("step {idx} type {t}: payload {} bytes", p.len());
            match walk(&p) {
                None => println!("  (not protobuf)"),
                Some(f) => {
                    for (path, v) in f {
                        match v {
                            PbValue::Bytes(b) => println!("  {path}: bytes[{}] text={}", b.len(), std::str::from_utf8(&b).is_ok()),
                            PbValue::Varint(n) => println!("  {path}: varint {n}"),
                            other => println!("  {path}: {other:?}"),
                        }
                    }
                }
            }
        }
    }

    let mut stmt = conn.prepare("select idx, data from gen_metadata order by idx").map_err(|e| e.to_string())?;
    let rows: Vec<(i64, Vec<u8>)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| e.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    println!("gen_metadata rows: {}", rows.len());
    println!("idx | 1.4.1 1.4.2(in) 1.4.5(cache) 1.4.3(out) 1.4.9(think) 1.4.10(vis) | 1.9.10.1(ctx) 1.9.10.4(win) | 1.19 | 1.21 | 1.20 map");
    let (mut n, mut ok_sum, mut win_const, mut has_last, mut decoded) = (0, 0, HashSet::new(), 0, 0);
    let mut missing: HashMap<&str, u32> = HashMap::new();
    let mut models: BTreeMap<String, u32> = BTreeMap::new();
    for (idx, data) in &rows {
        n += 1;
        let Some(f) = walk(data) else {
            println!("{idx} | NOT DECODABLE");
            continue;
        };
        decoded += 1;
        let u = |p: &str| get_u64(&f, p);
        let show = |o: Option<u64>| o.map_or("-".to_string(), |v| v.to_string());
        for p in ["1.4.2", "1.4.5", "1.4.3", "1.4.9", "1.4.10", "1.9.10.1", "1.9.10.4"] {
            if u(p).is_none() {
                *missing.entry(p).or_default() += 1;
            }
        }
        if let (Some(o), Some(t), Some(v)) = (u("1.4.3"), u("1.4.9"), u("1.4.10")) {
            if o == t + v {
                ok_sum += 1;
            }
        }
        if let Some(w) = u("1.9.10.4") {
            win_const.insert(w);
        }
        let map = get_map(&f, "1.20");
        if map.iter().any(|(k, _)| k == "last_step_index") {
            has_last += 1;
        }
        let model = get_str(&f, "1.19");
        *models.entry(model.clone().unwrap_or("-".into())).or_default() += 1;
        let menum = map.iter().find(|(k, _)| k == "model_enum").map(|(_, v)| v.as_str()).unwrap_or("-");
        let keys: Vec<&str> = map.iter().map(|(k, _)| k.as_str()).collect();
        let last = map.iter().find(|(k, _)| k == "last_step_index").map(|(_, v)| v.as_str()).unwrap_or("-");
        println!(
            "{idx} | {} {} {} {} {} {} | {} {} | {} | {} | last_step_index={last} model_enum={menum} keys={keys:?}",
            show(u("1.4.1")), show(u("1.4.2")), show(u("1.4.5")), show(u("1.4.3")), show(u("1.4.9")),
            show(u("1.4.10")), show(u("1.9.10.1")), show(u("1.9.10.4")), model.unwrap_or("-".into()),
            get_str(&f, "1.21").unwrap_or("-".into())
        );
        if flags.contains(&"--paths") && n <= 3 {
            for (p, v) in &f {
                match v {
                    PbValue::Varint(x) => println!("    {p} = {x}"),
                    PbValue::Bytes(b) if b.len() < 80 && std::str::from_utf8(b).is_ok() => {
                        println!("    {p} = {:?}", String::from_utf8_lossy(b))
                    }
                    PbValue::Bytes(b) => println!("    {p} = bytes[{}]", b.len()),
                    o => println!("    {p} = {o:?}"),
                }
            }
        }
    }
    println!("--- summary: rows={n} decoded={decoded} out==think+visible on {ok_sum}/{n}");
    println!("window values seen (1.9.10.4): {win_const:?}; last_step_index present on {has_last}/{n}");
    println!("missing field counts: {missing:?}; model ids (1.19): {models:?}");
    Ok(())
}

fn text_of(content: &Value) -> Option<String> {
    match content {
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => {
            let parts: Vec<&str> =
                a.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect();
            if a.iter().any(|b| b["type"] == "tool_result") || parts.is_empty() { None } else { Some(parts.join("\n")) }
        }
        _ => None,
    }
}

/// Real prompt = user line, not meta, string/text content, not a command/caveat/system wrapper.
fn is_real_prompt(v: &Value) -> bool {
    if v["type"] != "user" || v["isMeta"] == true {
        return false;
    }
    let Some(t) = text_of(&v["message"]["content"]) else { return false };
    let t = t.trim_start();
    !(t.is_empty()
        || t.starts_with("<command-name>")
        || t.starts_with("<command-message>")
        || t.starts_with("<local-command-")
        || t.starts_with("<system-reminder>")
        || t.starts_with("Caveat:"))
}

fn jsonl(path: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let (mut bad, mut lines) = (0, 0);
    let mut seen: HashMap<String, [u64; 4]> = HashMap::new();
    let mut dup_same = 0;
    let mut dup_diff = 0;
    // per prompt: [input, cache_create, cache_read, output, max_context, replies, sidechain_replies]
    let mut prompts: Vec<[u64; 7]> = vec![];
    let mut models: BTreeMap<String, u32> = BTreeMap::new();
    let mut keys: BTreeMap<String, u32> = BTreeMap::new();
    let mut efforts: BTreeMap<String, u32> = BTreeMap::new();
    let (mut heuristic_prompts, mut human_origin) = (0, 0);
    for line in text.lines() {
        lines += 1;
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            bad += 1;
            continue;
        };
        if v["type"] == "user" && v["turnOrigin"] == "human" && v["isMeta"] != true {
            human_origin += 1;
        }
        if is_real_prompt(&v) && v["isSidechain"] != true {
            heuristic_prompts += 1;
            prompts.push([0; 7]);
        }
        if v["type"] == "assistant" {
            let u = &v["message"]["usage"];
            let g = |k: &str| u[k].as_u64().unwrap_or(0);
            let t = [g("input_tokens"), g("cache_creation_input_tokens"), g("cache_read_input_tokens"), g("output_tokens")];
            for k in u.as_object().into_iter().flat_map(|o| o.keys()) {
                *keys.entry(k.clone()).or_default() += 1;
            }
            let eff = format!("{}/{}", v["effort"].as_str().unwrap_or("-"), v["perTurnEffort"].as_str().unwrap_or("-"));
            *efforts.entry(eff).or_default() += 1;
            *models.entry(v["message"]["model"].as_str().unwrap_or("-").to_string()).or_default() += 1;
            let id = v["message"]["id"].as_str().unwrap_or("").to_string();
            if let Some(prev) = seen.get(&id) {
                if *prev == t { dup_same += 1 } else { dup_diff += 1 }
                continue;
            }
            seen.insert(id, t);
            if let Some(p) = prompts.last_mut() {
                for i in 0..4 { p[i] += t[i]; }
                p[4] = p[4].max(t[0] + t[1] + t[2]);
                p[5] += 1;
                if v["isSidechain"] == true { p[6] += 1; }
            }
        }
    }
    println!("lines={lines} unparsable={bad} unique assistant message.ids={} duplicate lines: identical usage={dup_same}, differing usage={dup_diff}", seen.len());
    println!("models: {models:?}");
    println!("usage keys seen: {keys:?}");
    println!("effort/perTurnEffort on assistant lines: {efforts:?}");
    println!("real prompts by text heuristic (text-only) = {heuristic_prompts}; user lines with turnOrigin=human = {human_origin} (image-only prompts only count in the latter)");
    println!("prompt | input cache_create cache_read output | max_ctx | replies (sidechain)");
    for (i, p) in prompts.iter().enumerate() {
        println!("{} | {} {} {} {} | {} | {} ({})", i + 1, p[0], p[1], p[2], p[3], p[4], p[5], p[6]);
    }
    Ok(())
}
