use agentcompgui::core::aggregate::aggregate;
use agentcompgui::core::model::*;
use agentcompgui::core::store::Settings;
use agentcompgui::ui::analytics_data::*;
use chrono::Utc;

fn full(i: u64, c: u64, w: u64, o: u64, sub: u64, ctx: u64) -> Usage {
    Usage {
        input: Some(i),
        cached_input: Some(c),
        cache_write: Some(w),
        output: Some(o),
        thinking: Some(5),
        subagent: sub,
        context_used: Some(ctx),
    }
}

fn step(no: u32, u: Usage) -> StepResult {
    StepResult { prompt_no: no, usage: u, nudges: 0, source: Source::Auto, note: format!("n{no}") }
}

fn run(agent: Agent, totals_only: bool, warnings: Vec<Warning>, steps: Vec<StepResult>) -> Run {
    Run {
        agent,
        session_id: None,
        model_id: Some("m".into()),
        model_ids: vec![],
        effort_confirmed: false,
        model_confirmed: false,
        session_totals_only: totals_only,
        steps,
        warnings,
        reported_totals: None,
    }
}

fn comp(id: &str, runs: Vec<Run>) -> Comparison {
    Comparison {
        id: id.into(),
        tester: id.into(),
        prompt_set: "s".into(),
        created: Utc::now(),
        imported: false,
        runs,
    }
}

#[test]
fn stacked_segments_sum_to_total_share() {
    let c = comp(
        "a",
        vec![
            run(Agent::Claude, false, vec![], vec![step(1, full(100, 200, 50, 150, 100, 900)), step(2, full(10, 20, 5, 15, 0, 100))]),
            run(Agent::Antigravity, false, vec![], vec![step(1, full(10, 0, 0, 40, 0, 50))]),
        ],
    );
    let ch = bars_mine(&c, Metric::Total);
    assert_eq!(ch.bars.len(), 3);
    let sum = |a, n| -> f32 {
        ch.bars.iter().find(|b| b.id == (a, n)).unwrap().segments.iter().map(|s| s.0).sum()
    };
    // Largest total is Claude prompt 1 = 600.
    assert!((sum(Agent::Claude, 1) - 1.0).abs() < 1e-6);
    assert!((sum(Agent::Claude, 2) - 50.0 / 600.0).abs() < 1e-6);
    assert!((sum(Agent::Antigravity, 1) - 50.0 / 600.0).abs() < 1e-6);
    let b = ch.bars.iter().find(|b| b.id == (Agent::Claude, 1)).unwrap();
    // cached, fresh (input + cache write), output, subagent
    assert_eq!(b.segments.iter().map(|s| s.1).collect::<Vec<_>>(), vec![0, 1, 2, 3]);
    assert!((b.segments[1].0 - 150.0 / 600.0).abs() < 1e-6);
    assert_eq!(b.y, 1.2);
    assert!(ch.tips[&(Agent::Claude, 1)].contains("note: n1"));
}

#[test]
fn session_totals_only_is_single_bar_prompt_zero() {
    let c = comp(
        "a",
        vec![run(Agent::Antigravity, true, vec![], vec![step(1, full(1, 1, 0, 1, 0, 5)), step(2, full(2, 2, 0, 2, 0, 9))])],
    );
    let rows = rows_mine(&c);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].prompt_no, 0);
    assert_eq!(rows[0].label(), "session total");
    assert_eq!(rows[0].usage.context_used, Some(9));
    let ch = bars_mine(&c, Metric::Total);
    assert_eq!(ch.bars.len(), 1);
    assert_eq!(ch.bars[0].id, (Agent::Antigravity, 0));
}

#[test]
fn all_testers_uses_mean() {
    let mk = |id: &str, out| {
        let mut r = run(Agent::Claude, false, vec![], vec![step(1, full(0, 0, 0, out, 0, 10))]);
        r.effort_confirmed = true;
        comp(id, vec![r])
    };
    let agg = aggregate(&[mk("a", 100), mk("b", 300)], "s", false);
    let ch = bars_agg(&agg, Metric::Output);
    assert_eq!(ch.bars.len(), 1);
    assert!((ch.bars[0].segments[0].0 - 1.0).abs() < 1e-6);
    assert!(ch.tips[&(Agent::Claude, 1)].contains("mean 200"));
    assert!(ch.tips[&(Agent::Claude, 1)].contains("n=2"));
    let rows = rows_agg(&agg);
    assert_eq!(rows[0].output.as_deref(), Some("200 (100–300, n=2)"));
    assert_eq!(points_agg(&agg)[0].total, Some(200.0));
}

#[test]
fn tile_sums_effort_and_context() {
    let s = Settings::default();
    let mut r = run(Agent::Claude, false, vec![Warning::EffortNotChecked], vec![step(1, full(1, 2, 3, 4, 5, 500_000)), step(2, full(1, 2, 3, 4, 5, 250_000))]);
    r.reported_totals = Some(Usage { output: Some(99), ..Default::default() });
    let t = tile(&r, &s);
    assert_eq!(t.total_input, Some(12));
    assert_eq!(t.total_output, Some(8));
    assert_eq!(t.thinking, Some(10));
    assert_eq!(t.subagent, 10);
    assert_eq!(t.peak_context, Some(500_000));
    assert_eq!(t.window, s.claude_context_window);
    assert_eq!(t.context_pct, Some(500_000.0 * 100.0 / s.claude_context_window as f64));
    assert_eq!(t.effort, EffortStatus::NotChecked);
    assert_eq!(t.reported_total, Some(99));
    r.effort_confirmed = true;
    let t = tile(&r, &s);
    assert_eq!(t.effort, EffortStatus::ConfirmedByTester);
    assert!(t.warnings.is_empty());
    r.warnings = vec![Warning::EffortMismatch { found: "High".into() }];
    assert!(matches!(tile(&r, &s).effort, EffortStatus::Mismatch(m) if m.contains("High")));
    r.warnings.clear();
    assert_eq!(tile(&r, &s).effort, EffortStatus::CheckedFromLog);
    let mut ag = r.clone();
    ag.agent = Agent::Antigravity;
    let t = tile(&ag, &s);
    assert_eq!(t.window, s.google_context_window_fallback);
    assert_eq!(t.reported_total, None);
}

#[test]
fn missing_value_gets_grey_placeholder_and_tooltip() {
    let empty = Usage::default();
    let c = comp(
        "a",
        vec![run(Agent::Claude, false, vec![], vec![step(1, full(1, 1, 0, 8, 0, 5)), step(2, empty)])],
    );
    let ch = bars_mine(&c, Metric::Total);
    let b = ch.bars.iter().find(|b| b.id == (Agent::Claude, 2)).unwrap();
    assert_eq!(b.segments, vec![(MISSING_HEIGHT, KIND_MISSING)]);
    assert!(ch.tips[&(Agent::Claude, 2)].contains("not reported"));
    assert!(legend(Mode::Mine, Metric::Total).iter().any(|l| l.1 == "grey = not reported"));
    let real = ch.bars.iter().find(|b| b.id == (Agent::Claude, 1)).unwrap();
    assert!((real.segments.iter().map(|s| s.0).sum::<f32>() - 1.0).abs() < 1e-6);
}

#[test]
fn source_summary_and_default_selection() {
    let mut pasted = run(Agent::Claude, false, vec![], vec![step(1, full(1, 1, 0, 1, 0, 1))]);
    pasted.steps[0].source = Source::Pasted;
    let auto = run(Agent::Antigravity, false, vec![], vec![step(1, full(1, 1, 0, 1, 0, 1))]);
    let warned = run(Agent::Claude, false, vec![Warning::NoPrompts], vec![]);
    let c = comp("a", vec![pasted, auto, warned]);
    let s = source_summary(std::slice::from_ref(&c), "s", false);
    assert_eq!((s.auto, s.pasted, s.excluded), (1, 1, 1));
    assert_eq!(s.line(), "Sources: 1 auto runs, 1 pasted runs (1 excluded for ⚠)");
    assert_eq!(source_summary(std::slice::from_ref(&c), "s", true).excluded, 0);
    // `warned` has open warnings, so the caption points at the tiles.
    assert_eq!(mine_source_caption(&c), "Numbers: includes pasted numbers (⚠ run has warnings — see tiles)");

    let mut own = comp("own", vec![]);
    let mut imp = comp("imp", vec![]);
    imp.imported = true;
    imp.created = own.created + chrono::Duration::seconds(10);
    own.created = imp.created - chrono::Duration::seconds(20);
    assert_eq!(default_selection(&[imp.clone(), own]), Some(1));
    assert_eq!(default_selection(&[imp]), Some(0));
    assert_eq!(default_selection(&[]), None);
}

#[test]
fn pasted_run_effort_is_never_checked_from_log() {
    use agentcompgui::core::analysis::{session_total_paste, PasteRow};
    let s = Settings::default();
    let mut r = session_total_paste(Agent::Claude, &PasteRow { input: Some(10), output: Some(5), context_used: None });
    assert_eq!(tile(&r, &s).effort, EffortStatus::NotChecked);
    r.effort_confirmed = true;
    assert_eq!(tile(&r, &s).effort, EffortStatus::ConfirmedByTester);
    // A pasted run saved before the warnings existed (no warnings at all) is still not "checked from log".
    let mut old = run(Agent::Claude, false, vec![], vec![step(1, full(1, 1, 0, 1, 0, 1))]);
    old.steps[0].source = Source::Pasted;
    assert_eq!(tile(&old, &s).effort, EffortStatus::NotChecked);
}

#[test]
fn pasted_run_tile_lists_model_warning_until_ticked() {
    use agentcompgui::core::analysis::{session_total_paste, PasteRow};
    let s = Settings::default();
    let mut r = session_total_paste(Agent::Antigravity, &PasteRow { input: Some(10), output: Some(5), context_used: None });
    r.effort_confirmed = true;
    let t = tile(&r, &s);
    assert!(t.warnings.iter().any(|w| w.contains("Model not verified")), "{:?}", t.warnings);
    assert!(t.models.is_empty() && !t.model_confirmed);
    r.model_confirmed = true;
    let t = tile(&r, &s);
    assert!(t.warnings.is_empty(), "{:?}", t.warnings);
    assert!(t.model_confirmed);
}

#[test]
fn tile_shows_every_model_id_seen() {
    let s = Settings::default();
    let mut r = run(Agent::Antigravity, false, vec![], vec![step(1, full(1, 1, 0, 1, 0, 1))]);
    r.model_ids = vec!["gemini-4-carbon".into(), "gemini-4-neon".into()];
    assert_eq!(tile(&r, &s).models, vec!["gemini-4-carbon", "gemini-4-neon"]);
    // Older files have only `model_id`.
    r.model_ids.clear();
    assert_eq!(tile(&r, &s).models, vec!["m"]);
}

#[test]
fn partial_row_has_no_total_and_grey_partial_bar() {
    let only_output = Usage { output: Some(50), ..Default::default() };
    let only_input = Usage { input: Some(70), ..Default::default() };
    let c = comp(
        "a",
        vec![run(
            Agent::Claude,
            false,
            vec![],
            vec![step(1, full(1, 1, 0, 8, 0, 5)), step(2, only_output), step(3, only_input)],
        )],
    );
    let rows = rows_mine(&c);
    assert_eq!(rows[0].total(), Some(10));
    for r in &rows[1..] {
        assert_eq!(r.total(), None, "prompt {}", r.prompt_no);
        assert!(r.is_partial());
    }
    let ch = bars_mine(&c, Metric::Total);
    for no in [2, 3] {
        let b = ch.bars.iter().find(|b| b.id == (Agent::Claude, no)).unwrap();
        assert_eq!(b.segments, vec![(MISSING_HEIGHT, KIND_MISSING)]);
        let tip = &ch.tips[&(Agent::Claude, no)];
        assert!(tip.contains("Total tokens not reported (partial)"), "{tip}");
        assert!(tip.contains("total: not reported (partial)"), "{tip}");
    }
    // The one complete bar is full height: partial rows do not change the scale.
    let full_bar = ch.bars.iter().find(|b| b.id == (Agent::Claude, 1)).unwrap();
    assert!((full_bar.segments.iter().map(|s| s.0).sum::<f32>() - 1.0).abs() < 1e-6);
    let pts = points_mine(&c);
    assert_eq!(pts.iter().filter(|p| p.total.is_some()).count(), 1);
    // Output alone still shows on the Output metric.
    let out = bars_mine(&c, Metric::Output);
    assert_ne!(out.bars.iter().find(|b| b.id == (Agent::Claude, 2)).unwrap().segments[0].1, KIND_MISSING);
}

#[test]
fn warned_run_rows_get_agent_marker_and_caption() {
    let clean = {
        let mut r = run(Agent::Claude, false, vec![], vec![step(1, full(1, 1, 0, 1, 0, 1))]);
        r.effort_confirmed = true;
        r
    };
    let warned = run(Agent::Antigravity, false, vec![Warning::ModelMismatch { found: "x".into() }], vec![step(1, full(1, 1, 0, 1, 0, 1))]);
    let c = comp("a", vec![clean.clone(), warned]);
    let rows = rows_mine(&c);
    let ag = rows.iter().find(|r| r.agent == Agent::Antigravity).unwrap();
    let cc = rows.iter().find(|r| r.agent == Agent::Claude).unwrap();
    assert_eq!(ag.agent_cell(), "⚠ Antigravity");
    assert_eq!(cc.agent_cell(), "Claude Code");
    assert!(mine_source_caption(&c).ends_with(" (⚠ run has warnings — see tiles)"));
    assert_eq!(mine_source_caption(&comp("b", vec![clean])), "Numbers: auto from logs");
}

#[test]
fn sample_aggregate_takes_two_recent_sessions_per_agent() {
    let mk_log = |agent: Agent, id: &str, out: u64| SessionLog {
        agent,
        session_id: id.into(),
        title: id.into(),
        path: std::path::PathBuf::new(),
        model_ids: vec!["m".into()],
        effort: None,
        efforts: vec![],
        context_window: Some(1000),
        reported_totals: None,
        prompts: vec![RawPrompt {
            text: "hi".into(),
            at: None,
            usage: full(100, 0, 0, out, 0, 500),
        }],
        warnings: vec![],
    };
    let logs = vec![
        mk_log(Agent::Antigravity, "ag1", 50),
        mk_log(Agent::Antigravity, "ag2", 150),
        mk_log(Agent::Antigravity, "ag3", 999),
        mk_log(Agent::Claude, "cc1", 80),
        mk_log(Agent::Claude, "cc2", 120),
    ];
    let agg = sample_aggregate(&logs, &Settings::default());
    assert_eq!(agg.comparisons, 2);
    let ag_cell = &agg.cells[&(Agent::Antigravity, 1)];
    assert_eq!(ag_cell.output.as_ref().unwrap().n, 2);
    assert!((ag_cell.output.as_ref().unwrap().mean - 100.0).abs() < 1e-6);
    let cc_cell = &agg.cells[&(Agent::Claude, 1)];
    assert_eq!(cc_cell.output.as_ref().unwrap().n, 2);
    assert!((cc_cell.output.as_ref().unwrap().mean - 100.0).abs() < 1e-6);
}
