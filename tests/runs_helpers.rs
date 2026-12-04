use agentcompgui::ui::runs_tab::{parse_cell, rows_from_form, PasteForm};

#[test]
fn parse_cell_cases() {
    assert_eq!(parse_cell("12,345"), Some(12345));
    assert_eq!(parse_cell(" 1_000 "), Some(1000));
    assert_eq!(parse_cell(""), None);
    assert_eq!(parse_cell("   "), None);
    assert_eq!(parse_cell("abc"), None);
    assert_eq!(parse_cell("12abc"), None);
    assert_eq!(parse_cell("-5"), None);
    assert_eq!(parse_cell("99999999999999999999999"), None);
    assert_eq!(parse_cell("0"), Some(0));
}

#[test]
fn blank_cells_stay_missing() {
    let f = PasteForm { rows: vec![["100".into(), "".into(), "5,000".into()]], ..Default::default() };
    let rows = rows_from_form(&f);
    assert_eq!(rows[0].input, Some(100));
    assert_eq!(rows[0].output, None);
    assert_eq!(rows[0].context_used, Some(5000));
}

mod logic {
    use agentcompgui::core::model::*;
    use agentcompgui::ui::runs_logic::{set_run, should_rebuild};
    use chrono::Utc;

    fn run(agent: Agent, sid: Option<&str>, src: Source) -> Run {
        Run {
            agent,
            session_id: sid.map(String::from),
            model_id: None,
            model_ids: vec![],
            effort_confirmed: false,
            model_confirmed: false,
            session_totals_only: false,
            steps: vec![StepResult { prompt_no: 1, usage: Usage::default(), nudges: 0, source: src, note: String::new() }],
            warnings: vec![],
            reported_totals: None,
        }
    }

    #[test]
    fn set_run_keeps_one_run_per_agent() {
        let mut c = Comparison { id: "x".into(), tester: "t".into(), prompt_set: "s".into(), created: Utc::now(), imported: false, runs: vec![] };
        set_run(&mut c, run(Agent::Claude, Some("a"), Source::Auto));
        set_run(&mut c, run(Agent::Antigravity, Some("b"), Source::Auto));
        set_run(&mut c, run(Agent::Claude, None, Source::Pasted));
        assert_eq!(c.runs.len(), 2);
        assert_eq!(c.run(Agent::Claude).unwrap().steps[0].source, Source::Pasted);
    }

    #[test]
    fn rebuild_decision() {
        assert!(should_rebuild(Some(&run(Agent::Antigravity, Some("s1"), Source::Auto)), "s1"));
        assert!(!should_rebuild(Some(&run(Agent::Antigravity, Some("s1"), Source::Pasted)), "s1"));
        assert!(!should_rebuild(Some(&run(Agent::Antigravity, Some("s2"), Source::Auto)), "s1"));
        assert!(!should_rebuild(None, "s1"));
    }
}

mod helpers {
    use agentcompgui::core::model::*;
    use agentcompgui::ui::runs_logic::{load_errors_line, model_question, prompt_count_suffix, upsert_imported};
    use chrono::Utc;

    fn cmp(id: &str, imported: bool, tester: &str) -> Comparison {
        Comparison { id: id.into(), tester: tester.into(), prompt_set: "s".into(), created: Utc::now(), imported, runs: vec![] }
    }

    #[test]
    fn reimport_replaces_in_memory_copy() {
        let mut v = vec![cmp("own", false, "me"), cmp("x", true, "old")];
        assert_eq!(upsert_imported(&mut v, cmp("x", true, "new")), 1);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].tester, "new");
        // An own comparison with the same id is never replaced.
        assert_eq!(upsert_imported(&mut v, cmp("own", true, "them")), 2);
        assert_eq!(v.len(), 3);
        assert!(!v[0].imported);
    }

    #[test]
    fn model_question_shows_label_next_to_id() {
        let q = model_question("gemini-3-pro", &["Gemini 3 Pro (High)".to_string()]);
        assert!(q.contains("`gemini-3-pro` (Antigravity's label: \"Gemini 3 Pro (High)\")"), "{q}");
        assert!(q.ends_with("Which model was it?"));
        let q = model_question("x", &["A".to_string(), "B".to_string()]);
        assert!(q.contains("labels in this session: \"A\", \"B\""), "{q}");
        assert!(model_question("x", &[]).contains("model `x`, which"));
    }

    #[test]
    fn prompt_count_is_an_estimate() {
        assert_eq!(prompt_count_suffix(12), "  (~12 prompts)");
        assert_eq!(prompt_count_suffix(0), "");
    }

    #[test]
    fn load_errors_become_a_status_line() {
        assert_eq!(load_errors_line(&[]), None);
        let l = load_errors_line(&["a.json: bad".to_string(), "b.json: bad".to_string()]).unwrap();
        assert!(l.starts_with("⚠ 2 saved comparison file(s) could not be loaded"), "{l}");
        assert!(l.contains("a.json: bad; b.json: bad"));
    }
}
