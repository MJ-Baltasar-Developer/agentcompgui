//! Prompt matching, nudges, paste diffing and sanity checks.
//!
//! Anti-goal: never show a wrong number as fact. All arithmetic on tester
//! input is checked (no negative or wrapped `u64`), and a blank cell stays
//! "missing" (`None`), never 0.

use std::collections::BTreeMap;

use crate::core::model::{Agent, Run, SessionLog, Source, StepResult, Usage, Warning};
use crate::core::prompts::PromptSet;

/// Lowercase, collapse whitespace, trim, strip leading/trailing quotes.
pub fn normalize(s: &str) -> String {
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    collapsed
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}'))
        .trim()
        .to_string()
}

fn head(s: &str) -> String {
    s.chars().take(60).collect()
}

/// Match a prompt text to a library prompt number: exact (normalized) first,
/// then a 60-character prefix match in either direction.
pub fn match_prompt(text: &str, set: &PromptSet) -> Option<u32> {
    let t = normalize(text);
    if t.is_empty() {
        return None;
    }
    let lib: Vec<(u32, String)> = set.prompts.iter().map(|p| (p.no, normalize(&p.text))).collect();
    if let Some((no, _)) = lib.iter().find(|(_, l)| *l == t) {
        return Some(*no);
    }
    // Prefix match: the log text starts with a library prompt's first 60 chars, or
    // (only for log text of at least 40 chars) a library prompt starts with the log text.
    let long_enough = t.chars().count() >= 40;
    let ht = head(&t);
    let hits: Vec<u32> = lib
        .iter()
        .filter(|(_, l)| {
            !l.is_empty() && (t.starts_with(&head(l)) || (long_enough && l.starts_with(&ht)))
        })
        .map(|(no, _)| *no)
        .collect();
    match hits.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

fn new_step(no: u32) -> StepResult {
    StepResult { prompt_no: no, usage: Usage::default(), nudges: 0, source: Source::Auto, note: String::new() }
}

fn push_unique(w: &mut Vec<Warning>, x: Warning) {
    if !w.contains(&x) {
        w.push(x);
    }
}

fn model_accepted(agent: Agent, id: &str, extra_google_ids: &[String]) -> bool {
    let lower = id.to_lowercase();
    match agent {
        Agent::Claude => {
            lower.contains("opus-5-5") || lower.contains("sonnet-5-5") || lower.contains("haiku-5-5")
        }
        Agent::Antigravity => {
            lower.contains("neon")
                || lower.contains("hydrogen")
                || lower.contains("carbon")
                || extra_google_ids.iter().any(|e| e.to_lowercase() == lower)
        }
    }
}

/// Turn a session log into per-library-prompt steps plus sanity warnings.
pub fn build_run(log: &SessionLog, set: &PromptSet, extra_google_ids: &[String]) -> Run {
    let mut steps: BTreeMap<u32, StepResult> = BTreeMap::new();
    let mut current: Option<u32> = None;
    let mut pending = Usage::default();
    let mut leading_unmatched = 0usize;

    for p in &log.prompts {
        match match_prompt(&p.text, set) {
            Some(no) => {
                let first = !steps.contains_key(&no);
                let step = steps.entry(no).or_insert_with(|| new_step(no));
                if !first {
                    step.nudges += 1;
                }
                step.usage.add(&p.usage);
                if current.is_none() {
                    step.usage.add(&pending);
                    pending = Usage::default();
                }
                current = Some(no);
            }
            None => match current.and_then(|n| steps.get_mut(&n)) {
                Some(step) => {
                    step.nudges += 1;
                    step.usage.add(&p.usage);
                }
                None => {
                    leading_unmatched += 1;
                    pending.add(&p.usage);
                }
            },
        }
    }

    let mut warnings = log.warnings.clone();
    if leading_unmatched > 0 {
        let w = if steps.is_empty() {
            Warning::UnmatchedUsageDropped { count: leading_unmatched }
        } else {
            Warning::UnmatchedPrompts { count: leading_unmatched }
        };
        push_unique(&mut warnings, w);
    }
    if log.model_ids.is_empty() {
        push_unique(&mut warnings, Warning::MissingFields { detail: "model id not found in log".into() });
    }
    let mut seen: Vec<&String> = Vec::new();
    for id in &log.model_ids {
        if !seen.contains(&id) {
            seen.push(id);
            if !model_accepted(log.agent, id, extra_google_ids) {
                push_unique(&mut warnings, Warning::ModelMismatch { found: id.clone() });
            }
        }
    }
    // Every distinct effort counts: a session that switched to High and back is not "Medium".
    let efforts: Vec<&String> = if log.efforts.is_empty() { log.effort.iter().collect() } else { log.efforts.iter().collect() };
    if efforts.is_empty() {
        push_unique(&mut warnings, Warning::EffortNotChecked);
    }
    for e in efforts {
        if !e.to_lowercase().contains("medium") {
            push_unique(&mut warnings, Warning::EffortMismatch { found: e.clone() });
        }
    }
    if let Some(window) = log.context_window {
        if steps.values().any(|s| s.usage.context_used.is_some_and(|c| c > window)) {
            push_unique(&mut warnings, Warning::ContextOutOfRange);
        }
    }

    Run {
        agent: log.agent,
        session_id: Some(log.session_id.clone()),
        model_id: log.model_ids.last().cloned(),
        model_ids: seen.into_iter().cloned().collect(),
        effort_confirmed: false,
        model_confirmed: false,
        session_totals_only: false,
        steps: steps.into_values().collect(),
        warnings,
        reported_totals: None,
    }
}

/// One row of the paste form; `None` is a blank cell (missing, not 0).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PasteRow {
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub context_used: Option<u64>,
}

/// Baseline of one running-total column.
#[derive(Default)]
struct Column {
    prev: Option<u64>,
    prev_idx: Option<usize>,
    /// The baseline moved after a decrease, so the next difference is not trustworthy.
    reset: bool,
}

struct Diff {
    value: Option<u64>,
    decreased: bool,
    spans_gap: bool,
}

impl Column {
    /// Per-prompt value for row `idx`; the baseline moves to the latest present value.
    fn diff(&mut self, idx: usize, cur: Option<u64>) -> Diff {
        let Some(c) = cur else {
            return Diff { value: None, decreased: false, spans_gap: false };
        };
        let spans_gap = self.reset || self.prev_idx.map_or(idx > 0, |p| p + 1 != idx);
        let (value, decreased) = match self.prev {
            None => (Some(c), false),
            Some(p) => match c.checked_sub(p) {
                Some(d) => (Some(d), false),
                None => (None, true),
            },
        };
        self.prev = Some(c);
        self.prev_idx = Some(idx);
        self.reset = decreased;
        Diff { value, decreased, spans_gap }
    }
}

/// Rows become steps numbered 1..n. With `running_totals`, input and output
/// are differenced against the previous present value; `context_used` is a
/// level and is never differenced.
pub fn steps_from_paste(rows: &[PasteRow], running_totals: bool) -> (Vec<StepResult>, Vec<Warning>) {
    let mut warnings = Vec::new();
    let mut steps = Vec::with_capacity(rows.len());
    let (mut cin, mut cout) = (Column::default(), Column::default());
    for (i, r) in rows.iter().enumerate() {
        let no = i as u32 + 1;
        let (input, output) = if running_totals {
            let (a, b) = (cin.diff(i, r.input), cout.diff(i, r.output));
            if a.decreased || b.decreased {
                warnings.push(Warning::TotalDecreased { prompt_no: no });
            }
            if (a.spans_gap && a.value.is_some()) || (b.spans_gap && b.value.is_some()) {
                warnings.push(Warning::PasteSpansGap { prompt_no: no });
            }
            (a.value, b.value)
        } else {
            (r.input, r.output)
        };
        let mut step = new_step(no);
        step.source = Source::Pasted;
        step.usage = Usage { input, output, context_used: r.context_used, ..Default::default() };
        steps.push(step);
    }
    (steps, warnings)
}

/// A run built from pasted steps. Pasted numbers verify neither effort nor
/// model, so both warnings are always added; the tester clears them with the ticks.
pub fn pasted_run(agent: Agent, steps: Vec<StepResult>, warnings: Vec<Warning>, session_totals_only: bool) -> Run {
    let mut run = Run {
        agent,
        session_id: None,
        model_id: None,
        model_ids: vec![],
        effort_confirmed: false,
        model_confirmed: false,
        session_totals_only,
        steps,
        warnings,
        reported_totals: None,
    };
    for w in [Warning::EffortNotChecked, Warning::ModelNotVerified] {
        push_unique(&mut run.warnings, w);
    }
    run
}

/// A run where the tester only has whole-session numbers: one step, prompt 0.
pub fn session_total_paste(agent: Agent, row: &PasteRow) -> Run {
    let mut step = new_step(0);
    step.source = Source::Pasted;
    step.usage = Usage { input: row.input, output: row.output, context_used: row.context_used, ..Default::default() };
    pasted_run(agent, vec![step], vec![], true)
}
