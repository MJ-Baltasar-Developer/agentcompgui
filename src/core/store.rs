//! Settings and comparison storage, JSON export/import and CSV output.

use super::model::{Comparison, Source};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tester: String,
    pub google_extra_ids: Vec<String>,
    pub claude_context_window: u64,
    pub google_context_window_fallback: u64,
    #[serde(default)]
    pub dark_mode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            tester: String::new(),
            google_extra_ids: vec![],
            // Claude Code's local model catalog lists claude-opus-5-5 max_input_tokens 1000000.
            claude_context_window: 1_000_000,
            google_context_window_fallback: 512_000,
            dark_mode: false,
        }
    }
}

/// Reads `<home>/.claude/cache/model-catalog/*.json` and returns the
/// `max_input_tokens` of `claude-opus-5-5`. Any error gives `None`.
pub fn claude_context_window_from_catalog(home: &Path) -> Option<u64> {
    let dir = home.join(".claude/cache/model-catalog");
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    for f in files {
        let Ok(text) = fs::read_to_string(&f) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let found = v["catalog"]["config"]["models"]
            .as_array()
            .and_then(|ms| ms.iter().find(|m| m["id"] == "claude-opus-5-5"))
            .and_then(|m| m["runtime"]["max_input_tokens"].as_u64());
        if found.is_some() {
            return found;
        }
    }
    None
}

/// `YYYYmmdd-HHMMSS-<tester>` with unsafe characters replaced by `-`.
pub fn new_id(created: DateTime<Utc>, tester: &str) -> String {
    let t: String = tester
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let t = if t.is_empty() { "anonymous".to_string() } else { t };
    format!("{}-{}", created.format("%Y%m%d-%H%M%S"), t)
}

/// Ids become file names, so only a conservative character set is allowed.
pub fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && !id.starts_with('.')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

const MAX_IMPORT_BYTES: u64 = 50 * 1024 * 1024;

pub struct Store {
    pub base: PathBuf,
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

fn to_io<E: std::error::Error + Send + Sync + 'static>(e: E) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

impl Store {
    pub fn default_base() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".local/share/agentcompgui")
    }

    pub fn new(base: PathBuf) -> Store {
        Store { base }
    }

    fn comparisons_dir(&self) -> PathBuf {
        self.base.join("comparisons")
    }

    pub fn load_settings(&self) -> Settings {
        fs::read_to_string(self.base.join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> io::Result<()> {
        let json = serde_json::to_vec_pretty(s).map_err(to_io)?;
        write_atomic(&self.base.join("settings.json"), &json)
    }

    pub fn save(&self, c: &Comparison) -> io::Result<PathBuf> {
        if !is_safe_id(&c.id) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "unsafe comparison id"));
        }
        let path = self.comparisons_dir().join(format!("{}.json", c.id));
        let json = serde_json::to_vec_pretty(c).map_err(to_io)?;
        write_atomic(&path, &json)?;
        Ok(path)
    }

    pub fn load_all(&self) -> (Vec<Comparison>, Vec<String>) {
        let mut ok = vec![];
        let mut errors = vec![];
        let Ok(rd) = fs::read_dir(self.comparisons_dir()) else {
            return (ok, errors);
        };
        let mut paths: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        paths.sort();
        for p in paths {
            let name = p.display();
            match fs::read_to_string(&p) {
                Err(e) => errors.push(format!("{name}: {e}")),
                Ok(t) => match serde_json::from_str::<Comparison>(&t) {
                    Ok(mut c) => {
                        // Files saved before pasted runs carried their ⚠ get them back.
                        c.runs.iter_mut().for_each(|r| r.mark_paste_unverified());
                        ok.push(c)
                    }
                    Err(e) => errors.push(format!("{name}: {e}")),
                },
            }
        }
        (ok, errors)
    }

    pub fn import(&self, from: &Path) -> Result<Comparison, String> {
        let len = fs::metadata(from).map_err(|e| format!("Cannot read file: {e}"))?.len();
        if len > MAX_IMPORT_BYTES {
            return Err("File is larger than 50 MB".into());
        }
        let text = fs::read_to_string(from).map_err(|e| format!("Cannot read file: {e}"))?;
        let mut c: Comparison =
            serde_json::from_str(&text).map_err(|e| format!("Not a comparison file: {e}"))?;
        if !is_safe_id(&c.id) {
            return Err(format!("Unsafe comparison id {:?}", c.id));
        }
        if self.comparisons_dir().join(format!("{}.json", c.id)).exists() {
            return Err(format!("A comparison with id {} already exists as your own", c.id));
        }
        c.imported = true;
        c.runs.iter_mut().for_each(|r| r.mark_paste_unverified());
        let path = self.comparisons_dir().join(format!("imported-{}.json", c.id));
        let json = serde_json::to_vec_pretty(&c).map_err(|e| e.to_string())?;
        write_atomic(&path, &json).map_err(|e| format!("Cannot save: {e}"))?;
        Ok(c)
    }
}

pub fn export_json(c: &Comparison, to: &Path) -> io::Result<()> {
    let json = serde_json::to_vec_pretty(c).map_err(to_io)?;
    write_atomic(to, &json)
}

fn cell(s: &str) -> String {
    // Neutralise spreadsheet formulas coming from imported text.
    let formula = s.starts_with(['=', '+', '-', '@']) && s.parse::<f64>().is_err();
    let s = &if formula { format!("'{s}") } else { s.to_string() };
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn opt(v: Option<u64>) -> String {
    v.map(|n| n.to_string()).unwrap_or_default()
}

pub fn to_csv(c: &Comparison) -> String {
    let mut out = String::from(
        "tester,prompt_set,agent,prompt_no,source,input,cached_input,cache_write,output,thinking,subagent,context_used,nudges,warnings\n",
    );
    for run in &c.runs {
        let warnings = run
            .warnings
            .iter()
            .map(|w| w.message())
            .collect::<Vec<_>>()
            .join(" | ");
        for s in &run.steps {
            let u = &s.usage;
            let src = match s.source {
                Source::Auto => "auto",
                Source::Pasted => "pasted",
            };
            let row = [
                cell(&c.tester),
                cell(&c.prompt_set),
                cell(run.agent.label()),
                s.prompt_no.to_string(),
                src.to_string(),
                opt(u.input),
                opt(u.cached_input),
                opt(u.cache_write),
                opt(u.output),
                opt(u.thinking),
                u.subagent.to_string(),
                opt(u.context_used),
                s.nudges.to_string(),
                cell(&warnings),
            ];
            out.push_str(&row.join(","));
            out.push('\n');
        }
    }
    out
}
