use agentcompgui::core::model::*;
use agentcompgui::core::store::*;
use chrono::{TimeZone, Utc};
use std::fs;
use tempfile::TempDir;

fn cmp(id: &str) -> Comparison {
    Comparison {
        id: id.into(),
        tester: "Ann".into(),
        prompt_set: "slotbook-v1".into(),
        created: Utc.with_ymd_and_hms(2026, 12, 2, 10, 30, 0).unwrap(),
        imported: false,
        runs: vec![Run {
            agent: Agent::Claude,
            session_id: None,
            model_id: Some("claude-opus-5-5".into()),
            model_ids: vec![],
            effort_confirmed: true,
            model_confirmed: false,
            session_totals_only: false,
            steps: vec![StepResult {
                prompt_no: 1,
                usage: Usage { input: Some(10), output: Some(5), subagent: 2, ..Default::default() },
                nudges: 1,
                source: Source::Auto,
                note: String::new(),
            }],
            warnings: vec![],
            reported_totals: None,
        }],
    }
}

#[test]
fn settings_default_when_missing() {
    let d = TempDir::new().unwrap();
    let s = Store::new(d.path().to_path_buf()).load_settings();
    assert_eq!(s, Settings::default());
    assert_eq!(s.claude_context_window, 1_000_000);
    assert_eq!(s.google_context_window_fallback, 512_000);
    assert!(s.google_extra_ids.is_empty());
}

#[test]
fn settings_default_when_corrupt() {
    let d = TempDir::new().unwrap();
    fs::write(d.path().join("settings.json"), "{not json").unwrap();
    assert_eq!(Store::new(d.path().to_path_buf()).load_settings(), Settings::default());
}

#[test]
fn settings_partial_file_loads() {
    let d = TempDir::new().unwrap();
    fs::write(d.path().join("settings.json"), r#"{"tester":"Bob"}"#).unwrap();
    let s = Store::new(d.path().to_path_buf()).load_settings();
    assert_eq!(s.tester, "Bob");
    assert_eq!(s.claude_context_window, 1_000_000);
}

#[test]
fn settings_roundtrip() {
    let d = TempDir::new().unwrap();
    let st = Store::new(d.path().join("nested"));
    let s = Settings { tester: "Z".into(), google_extra_ids: vec!["x".into()], claude_context_window: 5, google_context_window_fallback: 6, dark_mode: false };
    st.save_settings(&s).unwrap();
    assert_eq!(st.load_settings(), s);
}

#[test]
fn save_and_load_roundtrip() {
    let d = TempDir::new().unwrap();
    let st = Store::new(d.path().to_path_buf());
    let c = cmp("a-1");
    let p = st.save(&c).unwrap();
    assert_eq!(p, d.path().join("comparisons/a-1.json"));
    let (all, errs) = st.load_all();
    assert!(errs.is_empty());
    assert_eq!(all, vec![c]);
    let leftovers: Vec<_> = fs::read_dir(d.path().join("comparisons")).unwrap().collect();
    assert_eq!(leftovers.len(), 1);
}

#[test]
fn load_all_reports_bad_file_but_loads_rest() {
    let d = TempDir::new().unwrap();
    let st = Store::new(d.path().to_path_buf());
    st.save(&cmp("good")).unwrap();
    fs::write(d.path().join("comparisons/bad.json"), "oops").unwrap();
    let (all, errs) = st.load_all();
    assert_eq!(all.len(), 1);
    assert_eq!(errs.len(), 1);
    assert!(errs[0].contains("bad.json"));
}

#[test]
fn import_marks_imported() {
    let d = TempDir::new().unwrap();
    let src = d.path().join("export.json");
    export_json(&cmp("other-1"), &src).unwrap();
    let st = Store::new(d.path().join("base"));
    let c = st.import(&src).unwrap();
    assert!(c.imported);
    assert!(d.path().join("base/comparisons/imported-other-1.json").exists());
    let (all, _) = st.load_all();
    assert_eq!(all.len(), 1);
    assert!(all[0].imported);
}

#[test]
fn import_rejects_own_duplicate_id() {
    let d = TempDir::new().unwrap();
    let st = Store::new(d.path().join("base"));
    st.save(&cmp("mine")).unwrap();
    let src = d.path().join("export.json");
    export_json(&cmp("mine"), &src).unwrap();
    assert!(st.import(&src).is_err());
}

#[test]
fn import_rejects_garbage() {
    let d = TempDir::new().unwrap();
    let src = d.path().join("x.json");
    fs::write(&src, "nope").unwrap();
    assert!(Store::new(d.path().join("b")).import(&src).is_err());
}

#[test]
fn new_id_sanitizes_tester() {
    let c = cmp("x");
    assert_eq!(new_id(c.created, "Ann B/x"), "20261202-103000-Ann-B-x");
}

#[test]
fn csv_header_and_empty_cells() {
    let csv = to_csv(&cmp("a"));
    let mut lines = csv.lines();
    assert_eq!(
        lines.next().unwrap(),
        "tester,prompt_set,agent,prompt_no,source,input,cached_input,cache_write,output,thinking,subagent,context_used,nudges,warnings"
    );
    assert_eq!(lines.next().unwrap(), "Ann,slotbook-v1,Claude Code,1,auto,10,,,5,,2,,1,");
}

#[test]
fn csv_quotes_warning_with_comma() {
    let mut c = cmp("a");
    c.runs[0].warnings = vec![
        Warning::MissingFields { detail: "a, b \"q\"".into() },
        Warning::NoPrompts,
    ];
    let csv = to_csv(&c);
    assert!(csv.contains(
        "\"Some fields are missing: a, b \"\"q\"\" | No prompts were found in this session\""
    ));
}

#[test]
fn catalog_context_window_read() {
    let d = TempDir::new().unwrap();
    let dir = d.path().join(".claude/cache/model-catalog");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.json"), r#"{"catalog":{"config":{"models":[{"id":"other","runtime":{"max_input_tokens":1}},{"id":"claude-opus-5-5","runtime":{"max_input_tokens":777000}}]}}}"#).unwrap();
    assert_eq!(claude_context_window_from_catalog(d.path()), Some(777000));
}

#[test]
fn catalog_missing_or_bad_is_none() {
    let d = TempDir::new().unwrap();
    assert_eq!(claude_context_window_from_catalog(d.path()), None);
    let dir = d.path().join(".claude/cache/model-catalog");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.json"), "garbage").unwrap();
    assert_eq!(claude_context_window_from_catalog(d.path()), None);
}

#[test]
fn unsafe_ids_rejected_and_nothing_written() {
    let d = TempDir::new().unwrap();
    let base = d.path().join("base");
    let st = Store::new(base.clone());
    for id in ["../../x", "a/b", "", ".hidden"] {
        assert!(st.save(&cmp(id)).is_err(), "save {id:?}");
        let src = d.path().join("evil.json");
        fs::write(&src, serde_json::to_string(&cmp(id)).unwrap()).unwrap();
        assert!(st.import(&src).is_err(), "import {id:?}");
        fs::remove_file(&src).unwrap();
    }
    assert!(!base.join("comparisons").exists() || fs::read_dir(base.join("comparisons")).unwrap().next().is_none());
    assert!(!d.path().join("x.json").exists() && !base.join("x.json").exists());
    let names: Vec<_> = fs::read_dir(d.path()).unwrap().flatten().map(|e| e.file_name()).collect();
    assert!(names.iter().all(|n| n == "base"), "{names:?}");
}

#[test]
fn reimport_replaces_previous_import() {
    let d = TempDir::new().unwrap();
    let st = Store::new(d.path().join("base"));
    let src = d.path().join("e.json");
    export_json(&cmp("t-1"), &src).unwrap();
    st.import(&src).unwrap();
    let mut c2 = cmp("t-1");
    c2.tester = "Updated".into();
    c2.runs.clear();
    export_json(&c2, &src).unwrap();
    st.import(&src).unwrap();
    let (all, errs) = st.load_all();
    assert!(errs.is_empty());
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].tester, "Updated");
    assert!(all[0].runs.is_empty());
}

#[test]
fn import_rejects_oversized_file() {
    let d = TempDir::new().unwrap();
    let src = d.path().join("big.json");
    let f = fs::File::create(&src).unwrap();
    f.set_len(50 * 1024 * 1024 + 1).unwrap();
    assert!(Store::new(d.path().join("b")).import(&src).unwrap_err().contains("50 MB"));
}

#[test]
fn csv_neutralises_formulas() {
    let mut c = cmp("a");
    c.tester = "=HYPERLINK(1)".into();
    let csv = to_csv(&c);
    assert!(csv.lines().nth(1).unwrap().starts_with("'=HYPERLINK(1),"));
    c.tester = "-5".into();
    assert!(to_csv(&c).lines().nth(1).unwrap().starts_with("-5,"));
}

#[test]
fn old_pasted_runs_get_their_warnings_back_on_load_and_import() {
    let d = TempDir::new().unwrap();
    let st = Store::new(d.path().join("base"));
    // Saved before pasted runs carried EffortNotChecked / ModelNotVerified.
    let mut c = cmp("old-paste");
    c.runs[0].steps[0].source = Source::Pasted;
    c.runs[0].effort_confirmed = false;
    st.save(&c).unwrap();
    let (all, errors) = st.load_all();
    assert!(errors.is_empty());
    let r = &all[0].runs[0];
    assert!(r.warnings.contains(&Warning::EffortNotChecked));
    assert!(r.warnings.contains(&Warning::ModelNotVerified));
    assert!(!r.is_clean());

    let src = d.path().join("other.json");
    let mut other = cmp("other-paste");
    other.runs[0].steps[0].source = Source::Pasted;
    export_json(&other, &src).unwrap();
    let imp = Store::new(d.path().join("b")).import(&src).unwrap();
    assert!(imp.runs[0].warnings.contains(&Warning::ModelNotVerified));
    // Auto runs are untouched.
    let auto = cmp("auto");
    st.save(&auto).unwrap();
    let (all, _) = st.load_all();
    assert!(all.iter().find(|c| c.id == "auto").unwrap().runs[0].warnings.is_empty());
}
