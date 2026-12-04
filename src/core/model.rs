//! Data model shared by every part of AgentCompGUI.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Agent {
    Antigravity,
    Claude,
}

impl Agent {
    pub fn label(&self) -> &'static str {
        match self {
            Agent::Antigravity => "Antigravity",
            Agent::Claude => "Claude Code",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Auto,
    Pasted,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Usage {
    pub input: Option<u64>,
    pub cached_input: Option<u64>,
    pub cache_write: Option<u64>,
    pub output: Option<u64>,
    pub thinking: Option<u64>,
    pub subagent: u64,
    pub context_used: Option<u64>,
}

fn add_opt(a: &mut Option<u64>, b: Option<u64>) {
    *a = match (*a, b) {
        (None, None) => None,
        (x, y) => Some(x.unwrap_or(0).saturating_add(y.unwrap_or(0))),
    };
}

impl Usage {
    pub fn add(&mut self, other: &Usage) {
        add_opt(&mut self.input, other.input);
        add_opt(&mut self.cached_input, other.cached_input);
        add_opt(&mut self.cache_write, other.cache_write);
        add_opt(&mut self.output, other.output);
        add_opt(&mut self.thinking, other.thinking);
        // context_used is a high-water mark, not a sum.
        self.context_used = match (self.context_used, other.context_used) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        self.subagent = self.subagent.saturating_add(other.subagent);
    }

    /// A total that can be shown as fact: `None` unless both an input-side
    /// value (input, cached_input or cache_write) and output are present, so a
    /// partial row (e.g. only output pasted) is never shown as a total.
    pub fn complete_total(&self) -> Option<u64> {
        let input_side = self.input.is_some() || self.cached_input.is_some() || self.cache_write.is_some();
        (input_side && self.output.is_some()).then(|| self.total())
    }

    /// Sum of present input, cached_input, cache_write, output and subagent.
    pub fn total(&self) -> u64 {
        [self.input, self.cached_input, self.cache_write, self.output]
            .into_iter()
            .flatten()
            .fold(self.subagent, |a, b| a.saturating_add(b))
    }
}

/// One user prompt as found in a log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawPrompt {
    pub text: String,
    pub at: Option<DateTime<Utc>>,
    pub usage: Usage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionLog {
    pub agent: Agent,
    pub session_id: String,
    pub title: String,
    pub path: PathBuf,
    pub model_ids: Vec<String>,
    /// Last effort value seen (for display).
    pub effort: Option<String>,
    /// Every distinct effort value seen, in order of first appearance.
    #[serde(default)]
    pub efforts: Vec<String>,
    pub context_window: Option<u64>,
    /// Session totals as reported by the agent itself (Claude `cost-state`), if any.
    #[serde(default)]
    pub reported_totals: Option<Usage>,
    pub prompts: Vec<RawPrompt>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub agent: Agent,
    pub session_id: String,
    pub path: PathBuf,
    pub title: String,
    pub first_prompt: String,
    pub modified: Option<DateTime<Utc>>,
    pub prompt_count_estimate: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Warning {
    MissingFields { detail: String },
    OutputMismatch { gen: usize },
    ContextOutOfRange,
    NoPrompts,
    ModelMismatch { found: String },
    EffortNotChecked,
    EffortMismatch { found: String },
    TotalDecreased { prompt_no: u32 },
    BadLines { count: usize },
    CopyFailed { detail: String },
    UnmatchedPrompts { count: usize },
    UnmatchedUsageDropped { count: usize },
    PasteSpansGap { prompt_no: u32 },
    FormatUnverified { what: String },
    GenerationsDropped { count: usize },
    /// Pasted numbers carry no model id; cleared only by the tester's "I ran this on …" tick.
    ModelNotVerified,
}

impl Warning {
    /// One-line human-readable text.
    pub fn message(&self) -> String {
        match self {
            Warning::MissingFields { detail } => format!("Some fields are missing: {detail}"),
            Warning::OutputMismatch { gen } => {
                format!("Output tokens do not match for generation {gen}")
            }
            Warning::ContextOutOfRange => "Context size is outside the expected range".into(),
            Warning::NoPrompts => "No prompts were found in this session".into(),
            Warning::ModelMismatch { found } => {
                format!("Model is not the expected one (found {found})")
            }
            Warning::EffortNotChecked => "Effort level was not checked".into(),
            Warning::EffortMismatch { found } => {
                format!("Effort is not the expected Medium (found {found})")
            }
            Warning::TotalDecreased { prompt_no } => {
                format!("Running total went down at prompt {prompt_no}")
            }
            Warning::BadLines { count } => format!("{count} unreadable log line(s) skipped"),
            Warning::CopyFailed { detail } => format!("Could not copy the log: {detail}"),
            Warning::UnmatchedPrompts { count } => {
                format!("{count} prompt(s) did not match the prompt set; their usage was added to the first matched step")
            }
            Warning::UnmatchedUsageDropped { count } => format!(
                "{count} prompt(s) did not match the prompt set; their usage is NOT included in any step total"
            ),
            Warning::PasteSpansGap { prompt_no } => format!(
                "Prompt {prompt_no}'s number also includes the skipped row(s) before it"
            ),
            Warning::FormatUnverified { what } => format!("Not verified: {what}"),
            Warning::GenerationsDropped { count } => {
                format!("{count} generation(s) could not be assigned to a prompt; their tokens are excluded from the totals")
            }
            Warning::ModelNotVerified => "Model not verified — numbers were pasted".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepResult {
    pub prompt_no: u32,
    pub usage: Usage,
    pub nudges: u32,
    pub source: Source,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub agent: Agent,
    pub session_id: Option<String>,
    /// Last model id seen (kept for older files and short labels).
    pub model_id: Option<String>,
    /// Every distinct model id seen in the log, in order.
    #[serde(default)]
    pub model_ids: Vec<String>,
    pub effort_confirmed: bool,
    /// The tester ticked "I ran this on <required model>" (pasted runs).
    #[serde(default)]
    pub model_confirmed: bool,
    pub session_totals_only: bool,
    pub steps: Vec<StepResult>,
    pub warnings: Vec<Warning>,
    /// Session totals reported by the agent itself, copied from the log by the UI.
    #[serde(default)]
    pub reported_totals: Option<Usage>,
}

impl Agent {
    /// The model the tester must use, as shown in the banner.
    pub fn required_model(&self) -> &'static str {
        match self {
            Agent::Antigravity => "Gemini 4 Neon",
            Agent::Claude => "Claude Opus 5.5",
        }
    }
}

impl Run {
    /// True when any step was pasted by the tester.
    pub fn is_pasted(&self) -> bool {
        self.steps.iter().any(|s| s.source == Source::Pasted)
    }

    /// Warnings still open: `EffortNotChecked` and `ModelNotVerified` drop out
    /// once the tester ticked the matching box.
    pub fn open_warnings(&self) -> impl Iterator<Item = &Warning> {
        self.warnings.iter().filter(move |w| {
            !((self.effort_confirmed && **w == Warning::EffortNotChecked)
                || (self.model_confirmed && **w == Warning::ModelNotVerified))
        })
    }

    /// True when no warning is open.
    pub fn is_clean(&self) -> bool {
        self.open_warnings().next().is_none()
    }

    /// Pasted numbers never verify effort or model: make sure both warnings are
    /// present (also repairs files saved before these warnings existed).
    pub fn mark_paste_unverified(&mut self) {
        if !self.is_pasted() {
            return;
        }
        for w in [Warning::EffortNotChecked, Warning::ModelNotVerified] {
            if !self.warnings.contains(&w) {
                self.warnings.push(w);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
    pub id: String,
    pub tester: String,
    pub prompt_set: String,
    pub created: DateTime<Utc>,
    pub imported: bool,
    pub runs: Vec<Run>,
}

impl Comparison {
    pub fn run(&self, a: Agent) -> Option<&Run> {
        self.runs.iter().find(|r| r.agent == a)
    }
}
