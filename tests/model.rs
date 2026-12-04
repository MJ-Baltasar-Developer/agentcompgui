use agentcompgui::core::model::*;
use chrono::Utc;

#[test]
fn usage_add_keeps_none_when_both_none() {
    let mut a = Usage::default();
    a.add(&Usage::default());
    assert_eq!(a.input, None);
}

#[test]
fn usage_add_sums_present() {
    let mut a = Usage { input: Some(10), output: None, subagent: 3, ..Default::default() };
    let b = Usage { input: Some(5), output: Some(5), subagent: 4, ..Default::default() };
    a.add(&b);
    assert_eq!(a.input, Some(15));
    assert_eq!(a.output, Some(5));
    assert_eq!(a.subagent, 7);
}

#[test]
fn usage_total_skips_none() {
    let u = Usage { input: Some(100), output: Some(20), subagent: 5, ..Default::default() };
    assert_eq!(u.total(), 125);
}

fn run(agent: Agent) -> Run {
    Run {
        agent,
        session_id: Some("s1".into()),
        model_id: Some("m".into()),
        model_ids: vec![],
        effort_confirmed: true,
        model_confirmed: false,
        session_totals_only: false,
        steps: vec![StepResult {
            prompt_no: 1,
            usage: Usage { input: Some(1), ..Default::default() },
            nudges: 0,
            source: Source::Auto,
            note: String::new(),
        }],
        warnings: vec![
            Warning::NoPrompts,
            Warning::FormatUnverified { what: "x".into() },
            Warning::GenerationsDropped { count: 2 },
            Warning::OutputMismatch { gen: 3 },
            Warning::ModelMismatch { found: "x".into() },
            Warning::EffortMismatch { found: "high".into() },
            Warning::UnmatchedUsageDropped { count: 2 },
            Warning::PasteSpansGap { prompt_no: 3 },
        ],
        reported_totals: None,
    }
}

#[test]
fn comparison_json_roundtrip() {
    let c = Comparison {
        id: "c1".into(),
        tester: "t".into(),
        prompt_set: "slotbook-v1".into(),
        created: Utc::now(),
        imported: false,
        runs: vec![run(Agent::Antigravity), run(Agent::Claude)],
    };
    let json = serde_json::to_string(&c).unwrap();
    let back: Comparison = serde_json::from_str(&json).unwrap();
    assert_eq!(c, back);
    assert!(back.run(Agent::Claude).is_some());
    assert_eq!(Agent::Claude.label(), "Claude Code");
}

#[test]
fn run_is_clean_ignores_effort_when_confirmed() {
    let mut r = run(Agent::Claude);
    r.warnings = vec![Warning::EffortNotChecked];
    r.effort_confirmed = true;
    assert!(r.is_clean());
    r.effort_confirmed = false;
    assert!(!r.is_clean());
}

#[test]
fn usage_add_context_takes_max() {
    let mut a = Usage { context_used: Some(500), ..Default::default() };
    a.add(&Usage { context_used: Some(300), ..Default::default() });
    assert_eq!(a.context_used, Some(500));
    let mut b = Usage::default();
    b.add(&Usage { context_used: Some(300), ..Default::default() });
    assert_eq!(b.context_used, Some(300));
}

#[test]
fn usage_add_saturates() {
    let mut a = Usage { input: Some(u64::MAX), ..Default::default() };
    a.add(&Usage { input: Some(1), ..Default::default() });
    assert_eq!(a.input, Some(u64::MAX));
}

#[test]
fn json_without_new_fields_still_loads() {
    // A comparison saved before model_ids / model_confirmed existed.
    let json = r#"{"id":"c1","tester":"t","prompt_set":"slotbook-v1","created":"2026-12-02T10:00:00Z","imported":false,
        "runs":[{"agent":"Claude","session_id":null,"model_id":"claude-opus-5-5","effort_confirmed":true,
        "session_totals_only":false,"steps":[],"warnings":[]}]}"#;
    let c: Comparison = serde_json::from_str(json).unwrap();
    let r = &c.runs[0];
    assert!(r.model_ids.is_empty());
    assert!(!r.model_confirmed);
    assert_eq!(r.reported_totals, None);
    // A session log saved before `efforts` existed.
    let log = r#"{"agent":"Antigravity","session_id":"s","title":"","path":"/x","model_ids":[],"effort":"Gemini 4 Neon (Medium)",
        "context_window":null,"prompts":[],"warnings":[]}"#;
    let l: SessionLog = serde_json::from_str(log).unwrap();
    assert!(l.efforts.is_empty());
}

#[test]
fn is_clean_needs_both_ticks_for_pasted_warnings() {
    let mut r = run(Agent::Claude);
    r.warnings = vec![Warning::EffortNotChecked, Warning::ModelNotVerified];
    r.effort_confirmed = false;
    r.model_confirmed = false;
    assert!(!r.is_clean());
    r.effort_confirmed = true;
    assert!(!r.is_clean());
    assert_eq!(r.open_warnings().collect::<Vec<_>>(), vec![&Warning::ModelNotVerified]);
    r.model_confirmed = true;
    assert!(r.is_clean());
    r.effort_confirmed = false;
    assert!(!r.is_clean());
}

#[test]
fn mark_paste_unverified_only_touches_pasted_runs() {
    let mut auto = run(Agent::Claude);
    auto.warnings.clear();
    auto.mark_paste_unverified();
    assert!(auto.warnings.is_empty());
    let mut pasted = auto.clone();
    pasted.steps[0].source = Source::Pasted;
    pasted.mark_paste_unverified();
    pasted.mark_paste_unverified();
    assert_eq!(pasted.warnings, vec![Warning::EffortNotChecked, Warning::ModelNotVerified]);
}

#[test]
fn complete_total_needs_input_side_and_output() {
    assert_eq!(Usage { output: Some(5), ..Default::default() }.complete_total(), None);
    assert_eq!(Usage { input: Some(5), ..Default::default() }.complete_total(), None);
    assert_eq!(Usage { cached_input: Some(3), output: Some(5), ..Default::default() }.complete_total(), Some(8));
    assert_eq!(Usage { cache_write: Some(3), output: Some(5), subagent: 2, ..Default::default() }.complete_total(), Some(10));
    assert_eq!(Usage { subagent: 9, ..Default::default() }.complete_total(), None);
}

#[test]
fn required_model_names() {
    assert_eq!(Agent::Antigravity.required_model(), "Gemini 4 Neon");
    assert_eq!(Agent::Claude.required_model(), "Claude Opus 5.5");
}
