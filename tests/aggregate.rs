use agentcompgui::core::aggregate::aggregate;
use agentcompgui::core::model::*;
use chrono::Utc;

fn usage(input: Option<u64>, output: Option<u64>, ctx: Option<u64>) -> Usage {
    Usage { input, output, context_used: ctx, ..Default::default() }
}

fn step(no: u32, u: Usage) -> StepResult {
    StepResult { prompt_no: no, usage: u, nudges: 0, source: Source::Auto, note: String::new() }
}

fn run(agent: Agent, totals_only: bool, warnings: Vec<Warning>, steps: Vec<StepResult>) -> Run {
    Run {
        agent,
        session_id: None,
        model_id: None,
        model_ids: vec![],
        effort_confirmed: true,
        model_confirmed: false,
        session_totals_only: totals_only,
        steps,
        warnings,
        reported_totals: None,
    }
}

fn comp(id: &str, set: &str, runs: Vec<Run>) -> Comparison {
    Comparison {
        id: id.into(),
        tester: id.into(),
        prompt_set: set.into(),
        created: Utc::now(),
        imported: false,
        runs,
    }
}

fn simple(id: &str, set: &str, inp: u64, out: u64) -> Comparison {
    comp(id, set, vec![run(Agent::Claude, false, vec![], vec![step(1, usage(Some(inp), Some(out), Some(inp)))])])
}

#[test]
fn mean_min_max_over_two_testers() {
    let c = vec![simple("a", "s", 100, 10), simple("b", "s", 300, 30)];
    let a = aggregate(&c, "s", false);
    assert_eq!(a.comparisons, 2);
    let t = a.cells[&(Agent::Claude, 1)].total.as_ref().unwrap();
    assert_eq!((t.mean, t.min, t.max, t.n), (220.0, 110, 330, 2));
    let o = a.cells[&(Agent::Claude, 1)].output.as_ref().unwrap();
    assert_eq!((o.mean, o.min, o.max, o.n), (20.0, 10, 30, 2));
    let c = a.cells[&(Agent::Claude, 1)].context_used.as_ref().unwrap();
    assert_eq!((c.min, c.max), (100, 300));
}

#[test]
fn warned_runs_excluded_by_default() {
    let mut bad = simple("b", "s", 300, 30);
    bad.runs[0].warnings.push(Warning::NoPrompts);
    let c = vec![simple("a", "s", 100, 10), bad];
    let a = aggregate(&c, "s", false);
    assert_eq!(a.comparisons, 1);
    assert_eq!(a.cells[&(Agent::Claude, 1)].total.as_ref().unwrap().n, 1);
    let a = aggregate(&c, "s", true);
    assert_eq!(a.comparisons, 2);
    assert_eq!(a.cells[&(Agent::Claude, 1)].total.as_ref().unwrap().n, 2);
}

#[test]
fn none_values_skipped_not_zero() {
    let blank = comp("b", "s", vec![run(Agent::Claude, false, vec![], vec![step(1, usage(None, None, None))])]);
    let c = vec![simple("a", "s", 100, 10), blank];
    let a = aggregate(&c, "s", false);
    let cell = &a.cells[&(Agent::Claude, 1)];
    let t = cell.total.as_ref().unwrap();
    assert_eq!((t.min, t.n), (110, 1));
    assert_eq!(cell.output.as_ref().unwrap().n, 1);
    assert_eq!(cell.context_used.as_ref().unwrap().n, 1);
    assert_eq!(a.comparisons, 1);
}

#[test]
fn other_prompt_set_ignored() {
    let c = vec![simple("a", "s", 100, 10), simple("b", "other", 300, 30)];
    let a = aggregate(&c, "s", false);
    assert_eq!(a.prompt_set, "s");
    assert_eq!(a.comparisons, 1);
    assert_eq!(a.cells[&(Agent::Claude, 1)].total.as_ref().unwrap().max, 110);
}

#[test]
fn session_totals_go_to_prompt_zero() {
    let c = vec![comp(
        "a",
        "s",
        vec![run(Agent::Antigravity, true, vec![], vec![step(3, usage(Some(500), Some(50), None))])],
    )];
    let a = aggregate(&c, "s", false);
    assert_eq!(a.cells[&(Agent::Antigravity, 0)].total.as_ref().unwrap().min, 550);
    assert!(!a.cells.contains_key(&(Agent::Antigravity, 3)));
}

#[test]
fn partial_rows_are_skipped_in_totals() {
    let only_output = comp("a", "s", vec![run(Agent::Claude, false, vec![], vec![step(1, usage(None, Some(40), None))])]);
    let only_input = comp("b", "s", vec![run(Agent::Claude, false, vec![], vec![step(1, usage(Some(500), None, None))])]);
    let full = simple("c", "s", 100, 10);
    let a = aggregate(&[only_output, only_input, full], "s", false);
    let cell = &a.cells[&(Agent::Claude, 1)];
    let t = cell.total.as_ref().unwrap();
    assert_eq!((t.n, t.min, t.max), (1, 110, 110));
    // Output on its own is still a real output number.
    assert_eq!(cell.output.as_ref().unwrap().n, 2);
}

#[test]
fn counts_comparisons_and_distinct_testers() {
    let mut a1 = simple("a1", "s", 1, 1);
    a1.tester = "Ann".into();
    let mut a2 = simple("a2", "s", 2, 2);
    a2.tester = " Ann ".into();
    let mut b = simple("b", "s", 3, 3);
    b.tester = "Bob".into();
    let mut e1 = simple("e1", "s", 4, 4);
    e1.tester = String::new();
    let mut e2 = simple("e2", "s", 5, 5);
    e2.tester = "  ".into();
    let agg = aggregate(&[a1, a2, b, e1, e2], "s", false);
    assert_eq!(agg.comparisons, 5);
    // Ann, Bob and one "anonymous" for both blank names.
    assert_eq!(agg.distinct_testers, 3);
    // Each comparison counts once in the stats.
    assert_eq!(agg.cells[&(Agent::Claude, 1)].total.as_ref().unwrap().n, 5);
}
