//! UI-free data shaping for the Analytics tab: comparisons / aggregates in,
//! table rows, tile data, chart points and 3D bars out.

use crate::core::aggregate::{aggregate, Aggregate, Stat};
use crate::core::model::{Agent, Comparison, Run, SessionLog, Source, StepResult, Usage, Warning};
use crate::core::plot3d::Bar3;
use crate::core::store::Settings;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Mine,
    AllTesters,
    Sample,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Metric {
    #[default]
    Total,
    Output,
    ContextUsed,
}

impl Metric {
    pub fn label(&self) -> &'static str {
        match self {
            Metric::Total => "Total tokens",
            Metric::Output => "Output tokens",
            Metric::ContextUsed => "Context used",
        }
    }
}

/// Segment kinds of a 3D bar.
pub const KIND_CACHED: u8 = 0;
pub const KIND_FRESH: u8 = 1;
pub const KIND_OUTPUT: u8 = 2;
pub const KIND_SUBAGENT: u8 = 3;
/// Placeholder for a prompt/agent with no usable value.
pub const KIND_MISSING: u8 = 4;
pub const KIND_CONTEXT: u8 = 5;
/// Fixed normalised height of a placeholder bar.
pub const MISSING_HEIGHT: f32 = 0.03;

/// World row of an agent (Task 10 layout).
pub fn agent_row(a: Agent) -> f32 {
    match a {
        Agent::Antigravity => 0.0,
        Agent::Claude => 1.2,
    }
}

/// Legend entries for the 3D chart in the given view.
pub fn legend(mode: Mode, metric: Metric) -> Vec<(u8, &'static str)> {
    let mut v = match (mode, metric) {
        (Mode::Mine, Metric::Total) => vec![
            (KIND_CACHED, "cached input"),
            (KIND_FRESH, "fresh input (input + cache write)"),
            (KIND_OUTPUT, "output"),
            (KIND_SUBAGENT, "subagent"),
        ],
        (_, Metric::Output) => vec![(KIND_OUTPUT, "output")],
        (Mode::AllTesters, Metric::Total) => {
            vec![(KIND_FRESH, "mean total (no split across testers)")]
        }
        (Mode::Sample, Metric::Total) => {
            vec![(KIND_FRESH, "mean total (across 2 recent sessions)")]
        }
        (_, Metric::ContextUsed) => vec![(KIND_CONTEXT, "context used")],
    };
    v.push((KIND_MISSING, "grey = not reported"));
    v
}

/// Provenance of the numbers behind an aggregate view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceSummary {
    pub auto: usize,
    pub pasted: usize,
    pub excluded: usize,
}

impl SourceSummary {
    pub fn line(&self) -> String {
        format!(
            "Sources: {} auto runs, {} pasted runs ({} excluded for ⚠)",
            self.auto, self.pasted, self.excluded
        )
    }
}

fn run_is_pasted(run: &Run) -> bool {
    run.is_pasted()
}

pub fn source_summary(comps: &[Comparison], prompt_set: &str, include_warned: bool) -> SourceSummary {
    let mut out = SourceSummary { auto: 0, pasted: 0, excluded: 0 };
    for run in comps.iter().filter(|c| c.prompt_set == prompt_set).flat_map(|c| &c.runs) {
        if !include_warned && !run.is_clean() {
            out.excluded += 1;
        } else if run_is_pasted(run) {
            out.pasted += 1;
        } else {
            out.auto += 1;
        }
    }
    out
}

/// Caption for the Mine-mode charts; flags runs that still have open warnings.
pub fn mine_source_caption(comp: &Comparison) -> String {
    let mut c = if comp.runs.iter().any(run_is_pasted) {
        "Numbers: includes pasted numbers".to_string()
    } else {
        "Numbers: auto from logs".to_string()
    };
    if comp.runs.iter().any(|r| !r.is_clean()) {
        c += " (⚠ run has warnings — see tiles)";
    }
    c
}

/// Newest own (non-imported) comparison, else newest imported; `None` when empty.
pub fn default_selection(comps: &[Comparison]) -> Option<usize> {
    let newest = |imported: bool| {
        comps
            .iter()
            .enumerate()
            .filter(|(_, c)| c.imported == imported)
            .max_by_key(|(_, c)| c.created)
            .map(|(i, _)| i)
    };
    newest(false).or_else(|| newest(true))
}

/// Input without the cached part: fresh input plus cache writes.
fn fresh(u: &Usage) -> Option<u64> {
    match (u.input, u.cache_write) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0).saturating_add(b.unwrap_or(0))),
    }
}

fn has_any_tokens(u: &Usage) -> bool {
    u.input.is_some()
        || u.cached_input.is_some()
        || u.cache_write.is_some()
        || u.output.is_some()
        || u.subagent != 0
}

/// One prompt (or the whole session) of one agent.
#[derive(Debug, Clone, PartialEq)]
pub struct PromptRow {
    pub agent: Agent,
    /// 0 = session total (session-totals-only runs).
    pub prompt_no: u32,
    pub usage: Usage,
    pub nudges: u32,
    pub source: Source,
    pub note: String,
    /// The run has warnings, so a missing value is a warning and not just "not reported".
    pub run_warned: bool,
}

impl PromptRow {
    pub fn label(&self) -> String {
        if self.prompt_no == 0 {
            "session total".into()
        } else {
            format!("Prompt {}", self.prompt_no)
        }
    }
    pub fn fresh(&self) -> Option<u64> {
        fresh(&self.usage)
    }
    /// Only a complete row (input side and output present) has a total.
    pub fn total(&self) -> Option<u64> {
        self.usage.complete_total()
    }
    /// Some token numbers exist, but not enough for a total.
    pub fn is_partial(&self) -> bool {
        has_any_tokens(&self.usage) && self.total().is_none()
    }
    /// Agent column text: "⚠ " in front when the run has open warnings.
    pub fn agent_cell(&self) -> String {
        if self.run_warned {
            format!("⚠ {}", self.agent.label())
        } else {
            self.agent.label().to_string()
        }
    }
}

fn fold_steps(run: &Run) -> BTreeMap<u32, (Usage, u32, Source, Vec<String>)> {
    let mut m: BTreeMap<u32, (Usage, u32, Source, Vec<String>)> = BTreeMap::new();
    for s in &run.steps {
        let no = if run.session_totals_only { 0 } else { s.prompt_no };
        let e = m.entry(no).or_insert((Usage::default(), 0, Source::Auto, vec![]));
        e.0.add(&s.usage);
        e.1 += s.nudges;
        if s.source == Source::Pasted {
            e.2 = Source::Pasted;
        }
        if !s.note.trim().is_empty() {
            e.3.push(s.note.trim().to_string());
        }
    }
    m
}

/// Rows sorted by prompt number, then agent.
pub fn rows_mine(comp: &Comparison) -> Vec<PromptRow> {
    let mut rows = Vec::new();
    for run in &comp.runs {
        for (no, (usage, nudges, source, notes)) in fold_steps(run) {
            rows.push(PromptRow {
                agent: run.agent,
                prompt_no: no,
                usage,
                nudges,
                source,
                note: notes.join("; "),
                run_warned: !run.is_clean(),
            });
        }
    }
    rows.sort_by_key(|r| (r.prompt_no, r.agent));
    rows
}

pub fn fmt_stat(s: &Stat) -> String {
    format!("{:.0} ({}–{}, n={})", s.mean, s.min, s.max, s.n)
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggRow {
    pub agent: Agent,
    pub prompt_no: u32,
    pub total: Option<String>,
    pub output: Option<String>,
    pub context_used: Option<String>,
}

pub fn rows_agg(agg: &Aggregate) -> Vec<AggRow> {
    let mut rows: Vec<AggRow> = agg
        .cells
        .iter()
        .map(|(&(agent, no), set)| AggRow {
            agent,
            prompt_no: no,
            total: set.total.as_ref().map(fmt_stat),
            output: set.output.as_ref().map(fmt_stat),
            context_used: set.context_used.as_ref().map(fmt_stat),
        })
        .collect();
    rows.sort_by_key(|r| (r.prompt_no, r.agent));
    rows
}

/// One point of the 2D charts.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartPoint {
    pub agent: Agent,
    pub prompt_no: u32,
    pub total: Option<f64>,
    pub context_used: Option<f64>,
}

pub fn points_mine(comp: &Comparison) -> Vec<ChartPoint> {
    rows_mine(comp)
        .iter()
        .map(|r| ChartPoint {
            agent: r.agent,
            prompt_no: r.prompt_no,
            total: r.total().map(|t| t as f64),
            context_used: r.usage.context_used.map(|c| c as f64),
        })
        .collect()
}

/// Means across testers.
pub fn points_agg(agg: &Aggregate) -> Vec<ChartPoint> {
    agg.cells
        .iter()
        .map(|(&(agent, no), s)| ChartPoint {
            agent,
            prompt_no: no,
            total: s.total.as_ref().map(|t| t.mean),
            context_used: s.context_used.as_ref().map(|t| t.mean),
        })
        .collect()
}

/// 3D bars plus tooltip text per bar id.
pub struct Chart3d {
    pub bars: Vec<Bar3>,
    pub tips: BTreeMap<(Agent, u32), String>,
}

fn x_positions(keys: impl Iterator<Item = u32>) -> BTreeMap<u32, f32> {
    keys.collect::<BTreeSet<_>>()
        .into_iter()
        .enumerate()
        .map(|(i, no)| (no, i as f32))
        .collect()
}

fn opt(v: Option<u64>) -> String {
    v.map_or("not reported".to_string(), |v| v.to_string())
}

fn total_text(r: &PromptRow) -> String {
    match r.total() {
        Some(t) => t.to_string(),
        None if r.is_partial() => "not reported (partial)".into(),
        None => "not reported".into(),
    }
}

fn row_tip(r: &PromptRow) -> String {
    let u = &r.usage;
    let mut t = format!(
        "{} — {}\ncached input: {}\nfresh input (input + cache write): {}\noutput: {}{}\nsubagent: {}\ntotal: {}\ncontext used: {}\nsource: {}",
        r.agent.label(),
        r.label(),
        opt(u.cached_input),
        opt(r.fresh()),
        opt(u.output),
        u.thinking.map_or(String::new(), |t| format!(" (thinking {t})")),
        u.subagent,
        total_text(r),
        opt(u.context_used),
        if r.source == Source::Auto { "auto" } else { "pasted" },
    );
    if r.nudges > 0 {
        t += &format!("\nnudges: {}", r.nudges);
    }
    if !r.note.is_empty() {
        t += &format!("\nnote: {}", r.note);
    }
    t
}

/// Bars for "My comparison": stacked segments sum to the bar's total share.
pub fn bars_mine(comp: &Comparison, metric: Metric) -> Chart3d {
    let rows = rows_mine(comp);
    let xs = x_positions(rows.iter().map(|r| r.prompt_no));
    // (row index, raw segments)
    let value = |r: &PromptRow| match metric {
        Metric::Total => r.total(),
        Metric::Output => r.usage.output,
        Metric::ContextUsed => r.usage.context_used,
    };
    let raw: Vec<Vec<(u64, u8)>> = rows
        .iter()
        .map(|r| match metric {
            Metric::Total => vec![
                (r.usage.cached_input.unwrap_or(0), KIND_CACHED),
                (r.fresh().unwrap_or(0), KIND_FRESH),
                (r.usage.output.unwrap_or(0), KIND_OUTPUT),
                (r.usage.subagent, KIND_SUBAGENT),
            ],
            Metric::Output => vec![(r.usage.output.unwrap_or(0), KIND_OUTPUT)],
            Metric::ContextUsed => vec![(r.usage.context_used.unwrap_or(0), KIND_CONTEXT)],
        })
        .collect();
    // Scale only by bars that are drawn; a placeholder (missing or partial) row must not shrink the others.
    let max = raw
        .iter()
        .zip(&rows)
        .filter(|(_, r)| value(r).is_some())
        .map(|(s, _)| s.iter().fold(0u64, |a, (v, _)| a.saturating_add(*v)))
        .max()
        .unwrap_or(0)
        .max(1) as f64;
    let mut chart = Chart3d { bars: vec![], tips: BTreeMap::new() };
    for (r, segs) in rows.iter().zip(raw) {
        let id = (r.agent, r.prompt_no);
        let missing = value(r).is_none();
        chart.bars.push(Bar3 {
            x: xs[&r.prompt_no],
            y: agent_row(r.agent),
            segments: if missing {
                vec![(MISSING_HEIGHT, KIND_MISSING)]
            } else {
                segs.into_iter().map(|(v, k)| ((v as f64 / max) as f32, k)).collect()
            },
            id,
        });
        let tip = row_tip(r);
        chart.tips.insert(
            id,
            if missing {
                let partial = if metric == Metric::Total && r.is_partial() { " (partial)" } else { "" };
                format!("{} not reported{partial}\n{tip}", metric.label())
            } else {
                tip
            },
        );
    }
    chart
}

/// Bars for "All testers": one segment with the mean.
pub fn bars_agg(agg: &Aggregate, metric: Metric) -> Chart3d {
    let pick = |s: &crate::core::aggregate::StatSet| match metric {
        Metric::Total => s.total.clone(),
        Metric::Output => s.output.clone(),
        Metric::ContextUsed => s.context_used.clone(),
    };
    let kind = match metric {
        Metric::Output => KIND_OUTPUT,
        Metric::ContextUsed => KIND_CONTEXT,
        Metric::Total => KIND_FRESH,
    };
    let xs = x_positions(agg.cells.keys().map(|k| k.1));
    let max = agg
        .cells
        .values()
        .filter_map(|s| pick(s).map(|t| t.mean))
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let mut chart = Chart3d { bars: vec![], tips: BTreeMap::new() };
    for (&(agent, no), set) in &agg.cells {
        let Some(st) = pick(set) else {
            chart.bars.push(Bar3 {
                x: xs[&no],
                y: agent_row(agent),
                segments: vec![(MISSING_HEIGHT, KIND_MISSING)],
                id: (agent, no),
            });
            let label = if no == 0 { "session total".to_string() } else { format!("Prompt {no}") };
            chart.tips.insert((agent, no), format!("{} — {}\n{} not reported", agent.label(), label, metric.label()));
            continue;
        };
        chart.bars.push(Bar3 {
            x: xs[&no],
            y: agent_row(agent),
            segments: vec![((st.mean / max) as f32, kind)],
            id: (agent, no),
        });
        let label = if no == 0 { "session total".to_string() } else { format!("Prompt {no}") };
        chart.tips.insert(
            (agent, no),
            format!(
                "{} — {}\n{}: mean {:.0}, min {}, max {}, n={}",
                agent.label(), label, metric.label(), st.mean, st.min, st.max, st.n
            ),
        );
    }
    chart
}

#[derive(Debug, Clone, PartialEq)]
pub enum EffortStatus {
    CheckedFromLog,
    ConfirmedByTester,
    NotChecked,
    /// The mismatch warning's message.
    Mismatch(String),
}

/// Numbers of one agent's run for the summary tile.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub agent: Agent,
    pub total_input: Option<u64>,
    pub total_output: Option<u64>,
    pub thinking: Option<u64>,
    pub subagent: u64,
    pub peak_context: Option<u64>,
    pub window: u64,
    pub context_pct: Option<f64>,
    pub prompts: usize,
    pub session_totals_only: bool,
    /// Every distinct model id seen in the log.
    pub models: Vec<String>,
    /// The tester ticked "I ran this on <required model>" (pasted runs have no model id).
    pub model_confirmed: bool,
    pub effort: EffortStatus,
    pub warnings: Vec<String>,
    /// Pasted if any step is pasted.
    pub source: Source,
    /// Claude Code's own session total, when reported.
    pub reported_total: Option<u64>,
}

pub fn tile(run: &Run, settings: &Settings) -> Tile {
    let mut sum = Usage::default();
    for s in &run.steps {
        sum.add(&s.usage);
    }
    let total_input = if sum.input.is_none() && sum.cached_input.is_none() && sum.cache_write.is_none() {
        None
    } else {
        Some(
            sum.input
                .unwrap_or(0)
                .saturating_add(sum.cached_input.unwrap_or(0))
                .saturating_add(sum.cache_write.unwrap_or(0)),
        )
    };
    let window = match run.agent {
        Agent::Claude => settings.claude_context_window,
        // Runs do not store the window seen in the log; use the setting.
        Agent::Antigravity => settings.google_context_window_fallback,
    };
    let effort = if let Some(w) = run
        .warnings
        .iter()
        .find(|w| matches!(w, Warning::EffortMismatch { .. }))
    {
        EffortStatus::Mismatch(w.message())
    } else if !run.warnings.contains(&Warning::EffortNotChecked) && !run.is_pasted() {
        // Pasted numbers never carry an effort from a log.
        EffortStatus::CheckedFromLog
    } else if run.effort_confirmed {
        EffortStatus::ConfirmedByTester
    } else {
        EffortStatus::NotChecked
    };
    let warnings = run.open_warnings().map(|w| w.message()).collect();
    let models = if run.model_ids.is_empty() {
        run.model_id.iter().cloned().collect()
    } else {
        run.model_ids.clone()
    };
    Tile {
        agent: run.agent,
        total_input,
        total_output: sum.output,
        thinking: sum.thinking,
        subagent: sum.subagent,
        peak_context: sum.context_used,
        window,
        context_pct: sum
            .context_used
            .filter(|_| window > 0)
            .map(|c| c as f64 * 100.0 / window as f64),
        prompts: run.steps.iter().map(|s: &StepResult| s.prompt_no).collect::<BTreeSet<_>>().len(),
        session_totals_only: run.session_totals_only,
        models,
        model_confirmed: run.model_confirmed,
        effort,
        warnings,
        source: if run.steps.iter().any(|s| s.source == Source::Pasted) {
            Source::Pasted
        } else {
            Source::Auto
        },
        reported_total: if run.agent == Agent::Claude {
            run.reported_totals.as_ref().filter(|u| has_any_tokens(u)).map(|u| u.total())
        } else {
            None
        },
    }
}

/// Convert a raw `SessionLog` into a `Run` for sample analytics display.
pub fn run_from_session_log(log: &SessionLog, settings: &Settings) -> Run {
    let run = Run {
        agent: log.agent,
        session_id: Some(log.session_id.clone()),
        model_id: log.model_ids.first().cloned(),
        model_ids: log.model_ids.clone(),
        effort_confirmed: false,
        model_confirmed: false,
        session_totals_only: log.prompts.is_empty(),
        steps: log
            .prompts
            .iter()
            .enumerate()
            .map(|(i, p)| StepResult {
                prompt_no: (i + 1) as u32,
                usage: p.usage.clone(),
                nudges: 0,
                source: Source::Auto,
                note: String::new(),
            })
            .collect(),
        warnings: log.warnings.clone(),
        reported_totals: log.reported_totals.clone(),
    };
    if run.agent == Agent::Antigravity && log.context_window.is_none() {
        let _ = settings.google_context_window_fallback;
    }
    run
}

/// Build up to 2 sample `Comparison`s from the recent session logs of each agent
/// and aggregate them so charts and tables compare both agents across their 2 recent sessions.
pub fn sample_aggregate(logs: &[SessionLog], settings: &Settings) -> Aggregate {
    let ag_runs: Vec<Run> = logs
        .iter()
        .filter(|l| l.agent == Agent::Antigravity)
        .take(2)
        .map(|l| run_from_session_log(l, settings))
        .collect();
    let cc_runs: Vec<Run> = logs
        .iter()
        .filter(|l| l.agent == Agent::Claude)
        .take(2)
        .map(|l| run_from_session_log(l, settings))
        .collect();
    let count = ag_runs.len().max(cc_runs.len());
    let mut comps = Vec::with_capacity(count);
    for i in 0..count {
        let mut runs = Vec::new();
        if let Some(r) = ag_runs.get(i) {
            runs.push(r.clone());
        }
        if let Some(r) = cc_runs.get(i) {
            runs.push(r.clone());
        }
        comps.push(Comparison {
            id: format!("sample-{i}"),
            tester: "sample".into(),
            prompt_set: "sample".into(),
            created: chrono::Utc::now(),
            imported: false,
            runs,
        });
    }
    aggregate(&comps, "sample", true)
}
