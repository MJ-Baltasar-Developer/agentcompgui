use agentcompgui::core::prompts::{load_builtin, parse};

#[test]
fn builtin_sets_are_slotbook_and_onboarding() {
    let ids: Vec<String> = load_builtin().into_iter().map(|s| s.id).collect();
    assert_eq!(ids, vec!["slotbook-v1", "onboarding-v1"]);
}

#[test]
fn slotbook_has_7_numbered_prompts() {
    let sets = load_builtin();
    let s = sets.iter().find(|s| s.id == "slotbook-v1").unwrap();
    assert_eq!(s.prompts.iter().map(|p| p.no).collect::<Vec<_>>(), (1..=7).collect::<Vec<u32>>());
    for p in &s.prompts {
        assert!(p.text.starts_with(&format!("SlotBook step {} of 7.", p.no)));
        assert!(p.text.contains("Plain HTML, CSS and JavaScript only — no frameworks, no build tools, no packages."));
        assert!(p.text.contains("Build on what already exists in this folder. It must work by opening index.html directly in a browser — no server, no ES modules (no type=\"module\", no import/export)."));
    }
}

#[test]
fn every_prompt_has_good_result() {
    for s in load_builtin() {
        for p in &s.prompts {
            assert!((3..=5).contains(&p.good_result.len()), "{} #{}", s.id, p.no);
        }
    }
}

#[test]
fn onboarding_has_4_numbered_steps() {
    let sets = load_builtin();
    let s = sets.iter().find(|s| s.id == "onboarding-v1").unwrap();
    assert_eq!(s.prompts.iter().map(|p| p.no).collect::<Vec<_>>(), (1..=4).collect::<Vec<u32>>());
    for p in &s.prompts {
        assert!(p.text.starts_with(&format!("Onboarding step {} of 4.", p.no)), "{}", p.text);
    }
}

#[test]
fn parse_rejects_duplicate_numbers() {
    let t = r#"
[[sets]]
id = "x"
name = "X"
intro = "i"
[[sets.prompts]]
no = 1
title = "a"
text = "a"
good_result = ["g"]
[[sets.prompts]]
no = 1
title = "b"
text = "b"
good_result = ["g"]
"#;
    assert!(parse(t).is_err());
}
