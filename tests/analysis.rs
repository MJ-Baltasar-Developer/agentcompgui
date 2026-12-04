use agentcompgui::core::analysis::*;
use agentcompgui::core::model::*;
use agentcompgui::core::prompts::{LibPrompt, PromptSet};
use std::path::PathBuf;

fn set() -> PromptSet {
    let mk = |no: u32, text: &str| LibPrompt {
        no,
        title: format!("P{no}"),
        text: text.into(),
        good_result: vec![],
    };
    PromptSet {
        id: "t".into(),
        name: "t".into(),
        intro: String::new(),
        prompts: vec![
            mk(1, "Build a small web page with a header and a footer, then explain what you did."),
            mk(2, "Add a contact form to the page"),
            mk(3, "Make the page responsive for phones"),
        ],
    }
}

fn u(input: u64, output: u64, ctx: u64) -> Usage {
    Usage { input: Some(input), output: Some(output), context_used: Some(ctx), ..Default::default() }
}

fn rp(text: &str, usage: Usage) -> RawPrompt {
    RawPrompt { text: text.into(), at: None, usage }
}

fn log(agent: Agent, models: &[&str], prompts: Vec<RawPrompt>) -> SessionLog {
    SessionLog {
        agent,
        session_id: "s1".into(),
        title: "t".into(),
        path: PathBuf::new(),
        model_ids: models.iter().map(|s| s.to_string()).collect(),
        effort: Some("medium".into()),
        efforts: vec![],
        context_window: None,
        reported_totals: None,
        prompts,
        warnings: vec![],
    }
}

fn claude_log(prompts: Vec<RawPrompt>) -> SessionLog {
    log(Agent::Claude, &["claude-opus-5-5"], prompts)
}

#[test]
fn exact_match() {
    assert_eq!(match_prompt("Add a contact form to the page", &set()), Some(2));
    assert_eq!(match_prompt("something else entirely", &set()), None);
}

#[test]
fn prefix_match_with_extra_whitespace_and_case() {
    let s = set();
    let long = "  \"BUILD a small   web page\nwith a header and a footer, then explain what you did.\n\nExtra trailing text the agent added\" ";
    assert_eq!(match_prompt(long, &s), Some(1));
    // library prompt is longer than the text but text is a prefix of it (vice versa)
    assert_eq!(normalize("  \"Hi   There\" "), "hi there");
}

#[test]
fn nudge_folds_into_previous_step() {
    let l = claude_log(vec![
        rp("Build a small web page with a header and a footer, then explain what you did.", u(10, 1, 5)),
        rp("Add a contact form to the page", u(100, 10, 50)),
        rp("continue", u(20, 2, 70)),
    ]);
    let run = build_run(&l, &set(), &[]);
    assert_eq!(run.steps.len(), 2);
    let s2 = &run.steps[1];
    assert_eq!(s2.prompt_no, 2);
    assert_eq!(s2.nudges, 1);
    assert_eq!(s2.usage.input, Some(120));
    assert_eq!(s2.usage.output, Some(12));
    assert_eq!(s2.usage.context_used, Some(70));
    assert_eq!(s2.source, Source::Auto);
    assert_eq!(run.session_id.as_deref(), Some("s1"));
    assert_eq!(run.model_id.as_deref(), Some("claude-opus-5-5"));
}

#[test]
fn repeated_prompt_is_a_nudge() {
    let l = claude_log(vec![
        rp("Make the page responsive for phones", u(10, 1, 5)),
        rp("Make the page responsive for phones", u(5, 1, 6)),
    ]);
    let run = build_run(&l, &set(), &[]);
    assert_eq!(run.steps.len(), 1);
    assert_eq!(run.steps[0].prompt_no, 3);
    assert_eq!(run.steps[0].nudges, 1);
    assert_eq!(run.steps[0].usage.input, Some(15));
}

#[test]
fn leading_unmatched_reported() {
    let l = claude_log(vec![
        rp("hello?", u(1, 1, 1)),
        rp("Build a small web page with a header and a footer, then explain what you did.", u(10, 1, 5)),
    ]);
    let run = build_run(&l, &set(), &[]);
    assert!(run.warnings.contains(&Warning::UnmatchedPrompts { count: 1 }));
    assert_eq!(run.steps.len(), 1);
    assert_eq!(run.steps[0].usage.input, Some(11));
    assert_eq!(run.steps[0].nudges, 0);
}

#[test]
fn model_mismatch_for_claude() {
    let bad = log(Agent::Claude, &["claude-3-5-haiku"], vec![]);
    assert!(build_run(&bad, &set(), &[])
        .warnings
        .contains(&Warning::ModelMismatch { found: "claude-3-5-haiku".into() }));
    let opus = log(Agent::Claude, &["claude-opus-5-5"], vec![]);
    assert!(!build_run(&opus, &set(), &[]).warnings.iter().any(|w| matches!(w, Warning::ModelMismatch { .. })));
    let sonnet = log(Agent::Claude, &["claude-sonnet-5-5"], vec![]);
    assert!(!build_run(&sonnet, &set(), &[]).warnings.iter().any(|w| matches!(w, Warning::ModelMismatch { .. })));
    let haiku = log(Agent::Claude, &["claude-haiku-5-5"], vec![]);
    assert!(!build_run(&haiku, &set(), &[]).warnings.iter().any(|w| matches!(w, Warning::ModelMismatch { .. })));
}

#[test]
fn antigravity_neon_hydrogen_carbon_accepted_old_flagged() {
    let has_mm = |r: &Run| r.warnings.iter().any(|w| matches!(w, Warning::ModelMismatch { .. }));
    let neon = log(Agent::Antigravity, &["gemini-4-neon"], vec![]);
    assert!(!has_mm(&build_run(&neon, &set(), &[])));
    let hydrogen = log(Agent::Antigravity, &["gemini-4-hydrogen"], vec![]);
    assert!(!has_mm(&build_run(&hydrogen, &set(), &[])));
    let carbon = log(Agent::Antigravity, &["gemini-4-carbon"], vec![]);
    assert!(!has_mm(&build_run(&carbon, &set(), &[])));
    let both = log(Agent::Antigravity, &["gemini-3-pro", "gemini-4-neon"], vec![]);
    let r = build_run(&both, &set(), &[]);
    assert_eq!(
        r.warnings.iter().filter(|w| matches!(w, Warning::ModelMismatch { .. })).collect::<Vec<_>>(),
        vec![&Warning::ModelMismatch { found: "gemini-3-pro".into() }]
    );
    assert_eq!(r.model_id.as_deref(), Some("gemini-4-neon"));
    let old = log(Agent::Antigravity, &["gemini-3-pro"], vec![]);
    assert!(!has_mm(&build_run(&old, &set(), &["gemini-3-pro".to_string()])));
}

#[test]
fn effort_checks() {
    let mut l = claude_log(vec![]);
    l.effort = None;
    assert!(build_run(&l, &set(), &[]).warnings.contains(&Warning::EffortNotChecked));
    l.effort = Some("high".into());
    let r = build_run(&l, &set(), &[]);
    assert!(r.warnings.contains(&Warning::EffortMismatch { found: "high".into() }));
    assert!(!r.warnings.contains(&Warning::EffortNotChecked));
    l.effort = Some("medium".into());
    assert!(!build_run(&l, &set(), &[]).warnings.iter().any(|w| matches!(w, Warning::EffortMismatch { .. } | Warning::EffortNotChecked)));
    let mut a = log(Agent::Antigravity, &["gemini-4-neon"], vec![]);
    a.effort = Some("Gemini 4 Neon (Medium)".into());
    assert!(!build_run(&a, &set(), &[]).warnings.iter().any(|w| matches!(w, Warning::EffortMismatch { .. })));
}

#[test]
fn context_out_of_range_and_warning_copy() {
    let mut l = claude_log(vec![rp("Add a contact form to the page", u(1, 1, 500))]);
    l.context_window = Some(400);
    l.warnings = vec![Warning::BadLines { count: 2 }];
    let r = build_run(&l, &set(), &[]);
    assert!(r.warnings.contains(&Warning::ContextOutOfRange));
    assert!(r.warnings.contains(&Warning::BadLines { count: 2 }));
    l.context_window = Some(1000);
    assert!(!build_run(&l, &set(), &[]).warnings.contains(&Warning::ContextOutOfRange));
}

fn row(i: Option<u64>, o: Option<u64>, c: Option<u64>) -> PasteRow {
    PasteRow { input: i, output: o, context_used: c }
}

#[test]
fn paste_running_totals_diffs() {
    let rows = [row(Some(100), None, None), row(Some(250), None, None), row(Some(400), None, None)];
    let (steps, w) = steps_from_paste(&rows, true);
    let v: Vec<_> = steps.iter().map(|s| s.usage.input).collect();
    assert_eq!(v, [Some(100), Some(150), Some(150)]);
    assert!(w.is_empty());
    assert!(steps.iter().all(|s| s.source == Source::Pasted));
    assert_eq!(steps.iter().map(|s| s.prompt_no).collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
fn paste_blank_stays_missing() {
    let rows = [row(Some(100), None, None), row(None, None, None), row(Some(400), None, None)];
    let (steps, w) = steps_from_paste(&rows, true);
    assert_eq!(w, vec![Warning::PasteSpansGap { prompt_no: 3 }]);
    assert_eq!(steps[1].usage.input, None);
    assert_eq!(steps[2].usage.input, Some(300));
}

#[test]
fn paste_after_gap_or_decrease_flags_span() {
    let rows = [row(Some(100), None, None), row(None, None, None), row(Some(400), None, None)];
    let (_, w) = steps_from_paste(&rows, true);
    assert_eq!(w, vec![Warning::PasteSpansGap { prompt_no: 3 }]);
    let rows = [row(Some(100), None, None), row(Some(80), None, None), row(Some(130), None, None)];
    let (steps, w) = steps_from_paste(&rows, true);
    assert_eq!(w, vec![Warning::TotalDecreased { prompt_no: 2 }, Warning::PasteSpansGap { prompt_no: 3 }]);
    assert_eq!(steps[2].usage.input, Some(50));
    let (_, w) = steps_from_paste(&[row(Some(1), None, None), row(Some(2), None, None)], true);
    assert!(w.is_empty());
}

#[test]
fn short_text_does_not_match() {
    assert_eq!(match_prompt("slotbook", &set()), None);
    assert_eq!(match_prompt("Review", &set()), None);
}

#[test]
fn vice_versa_prefix_matches() {
    let s = set();
    let t: String = s.prompts[2].text.chars().take(50).collect();
    assert_eq!(match_prompt(&t, &s), Some(3));
}

#[test]
fn ambiguous_prefix_returns_none() {
    let mut s = set();
    let common = "Refactor the whole project so that every module has docs and ";
    s.prompts[0].text = format!("{common}tests added");
    s.prompts[1].text = format!("{common}examples added");
    assert!(common.len() >= 60);
    assert_eq!(match_prompt(common, &s), None);
}

#[test]
fn unmatched_never_matched_drops_usage_loudly() {
    let l = claude_log(vec![rp("hello?", u(1, 1, 1))]);
    let r = build_run(&l, &set(), &[]);
    assert!(r.steps.is_empty());
    assert!(r.warnings.contains(&Warning::UnmatchedUsageDropped { count: 1 }));
    assert!(!r.warnings.iter().any(|w| matches!(w, Warning::UnmatchedPrompts { .. })));
}

#[test]
fn empty_model_ids_and_case_insensitive_extra() {
    let l = log(Agent::Claude, &[], vec![]);
    assert!(build_run(&l, &set(), &[]).warnings.contains(&Warning::MissingFields { detail: "model id not found in log".into() }));
    let c = log(Agent::Antigravity, &["Gemini-4-Carbon"], vec![]);
    assert!(!build_run(&c, &set(), &["gemini-4-carbon".to_string()]).warnings.iter().any(|w| matches!(w, Warning::ModelMismatch { .. })));
}

#[test]
fn paste_decrease_warns() {
    let rows = [row(Some(100), None, None), row(Some(80), None, None)];
    let (steps, w) = steps_from_paste(&rows, true);
    assert_eq!(w, vec![Warning::TotalDecreased { prompt_no: 2 }]);
    assert_eq!(steps[1].usage.input, None);
}

#[test]
fn paste_context_not_differenced() {
    let rows = [row(None, None, Some(1000)), row(None, None, Some(900))];
    let (steps, w) = steps_from_paste(&rows, true);
    assert_eq!(steps[0].usage.context_used, Some(1000));
    assert_eq!(steps[1].usage.context_used, Some(900));
    assert!(w.is_empty());
}

#[test]
fn paste_per_prompt_mode_passthrough() {
    let rows = [row(Some(100), Some(5), None), row(Some(80), Some(3), None)];
    let (steps, w) = steps_from_paste(&rows, false);
    assert_eq!(steps[1].usage.input, Some(80));
    assert_eq!(steps[1].usage.output, Some(3));
    assert!(w.is_empty());
}

#[test]
fn session_total_paste_is_one_step_zero() {
    let r = session_total_paste(Agent::Claude, &row(Some(9), Some(2), Some(4)));
    assert!(r.session_totals_only);
    assert_eq!(r.steps.len(), 1);
    assert_eq!(r.steps[0].prompt_no, 0);
    assert_eq!(r.steps[0].usage.input, Some(9));
    assert_eq!(r.steps[0].source, Source::Pasted);
}

#[test]
fn mixed_efforts_flag_each_non_medium_value() {
    let mut l = claude_log(vec![]);
    l.effort = Some("medium".into()); // last value seen
    l.efforts = vec!["medium".into(), "high".into(), "low".into()];
    let r = build_run(&l, &set(), &[]);
    let mm: Vec<_> = r.warnings.iter().filter(|w| matches!(w, Warning::EffortMismatch { .. })).collect();
    assert_eq!(
        mm,
        vec![&Warning::EffortMismatch { found: "high".into() }, &Warning::EffortMismatch { found: "low".into() }]
    );
    assert!(!r.warnings.contains(&Warning::EffortNotChecked));
    // All Medium: no mismatch.
    l.efforts = vec!["medium".into()];
    assert!(!build_run(&l, &set(), &[]).warnings.iter().any(|w| matches!(w, Warning::EffortMismatch { .. })));
    // Antigravity labels.
    let mut a = log(Agent::Antigravity, &["gemini-4-neon"], vec![]);
    a.effort = Some("Gemini 4 Neon (Medium)".into());
    a.efforts = vec!["Gemini 4 Neon (High)".into(), "Gemini 4 Neon (Medium)".into()];
    assert!(build_run(&a, &set(), &[]).warnings.contains(&Warning::EffortMismatch { found: "Gemini 4 Neon (High)".into() }));
}

#[test]
fn build_run_keeps_every_distinct_model_id() {
    let l = log(Agent::Antigravity, &["gemini-4-carbon", "gemini-4-neon", "gemini-4-carbon"], vec![]);
    let r = build_run(&l, &set(), &[]);
    assert_eq!(r.model_ids, vec!["gemini-4-carbon", "gemini-4-neon"]);
    assert!(!r.model_confirmed);
}

#[test]
fn pasted_runs_are_never_clean_until_both_ticks() {
    let (steps, warnings) = steps_from_paste(&[row(Some(10), Some(5), Some(100))], true);
    let mut per_prompt = pasted_run(Agent::Claude, steps, warnings, false);
    let mut totals = session_total_paste(Agent::Antigravity, &row(Some(9), Some(2), Some(4)));
    for r in [&mut per_prompt, &mut totals] {
        assert!(r.warnings.contains(&Warning::EffortNotChecked));
        assert!(r.warnings.contains(&Warning::ModelNotVerified));
        assert_eq!(r.model_id, None);
        assert!(!r.is_clean());
        r.effort_confirmed = true;
        assert!(!r.is_clean(), "effort tick alone is not enough");
        r.model_confirmed = true;
        assert!(r.is_clean());
    }
    // A real paste warning keeps the run warned even after both ticks.
    let (steps, warnings) = steps_from_paste(&[row(Some(10), None, None), row(Some(5), None, None)], true);
    let mut r = pasted_run(Agent::Claude, steps, warnings, false);
    r.effort_confirmed = true;
    r.model_confirmed = true;
    assert!(!r.is_clean());
    assert_eq!(Warning::ModelNotVerified.message(), "Model not verified — numbers were pasted");
}
