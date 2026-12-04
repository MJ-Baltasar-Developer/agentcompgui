use agentcompgui::core::store::Settings;
use agentcompgui::ui::settings_data::SettingsDraft;

fn settings() -> Settings {
    Settings {
        tester: "Ann".into(),
        google_extra_ids: vec!["gemini-4-carbon".into(), "gemini-x".into()],
        claude_context_window: 1_000_000,
        google_context_window_fallback: 512_000,
        dark_mode: false,
    }
}

#[test]
fn draft_roundtrips_settings() {
    let s = settings();
    assert_eq!(SettingsDraft::from_settings(&s).to_settings(), Ok(s));
}

#[test]
fn draft_parses_windows_with_separators_and_trims_name() {
    let mut d = SettingsDraft::from_settings(&settings());
    d.tester = "  Bob ".into();
    d.claude_context_window = "200,000".into();
    d.google_context_window_fallback = " 1_048_576 ".into();
    let s = d.to_settings().unwrap();
    assert_eq!(s.tester, "Bob");
    assert_eq!(s.claude_context_window, 200_000);
    assert_eq!(s.google_context_window_fallback, 1_048_576);
}

#[test]
fn bad_or_zero_window_is_rejected_with_field_name() {
    let mut d = SettingsDraft::from_settings(&settings());
    for bad in ["", "0", "abc", "-5"] {
        d.claude_context_window = bad.into();
        let e = d.to_settings().unwrap_err();
        assert!(e.starts_with("Claude context window"), "{e}");
    }
    d.claude_context_window = "1".into();
    d.google_context_window_fallback = "x".into();
    assert!(d.to_settings().unwrap_err().starts_with("Google context window fallback"));
}

#[test]
fn remove_extra_id() {
    let mut d = SettingsDraft::from_settings(&settings());
    d.remove_extra_id(0);
    d.remove_extra_id(9); // out of range: ignored
    assert_eq!(d.to_settings().unwrap().google_extra_ids, vec!["gemini-x"]);
}
