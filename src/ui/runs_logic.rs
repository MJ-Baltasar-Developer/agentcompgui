//! Pure helpers of the Runs tab (kept free of UI so tests can reach them).

use crate::core::model::{Comparison, Run, Source};

/// Replace the agent's run: a comparison holds at most one run per agent.
pub fn set_run(c: &mut Comparison, run: Run) {
    c.runs.retain(|r| r.agent != run.agent);
    c.runs.push(run);
    c.runs.sort_by_key(|r| r.agent);
}

/// Rebuild after "Yes, remember it" only if the current run is still the
/// auto-imported one from the same session; never overwrite pasted numbers.
pub fn should_rebuild(current: Option<&Run>, session_id: &str) -> bool {
    current.is_some_and(|r| {
        r.session_id.as_deref() == Some(session_id)
            && !r.steps.is_empty()
            && r.steps.iter().all(|s| s.source == Source::Auto)
    })
}

/// Add an imported comparison to the in-memory list. Re-importing the same
/// file replaces the earlier imported copy instead of counting it twice.
/// Returns the index of the entry.
pub fn upsert_imported(comps: &mut Vec<Comparison>, c: Comparison) -> usize {
    match comps.iter().position(|x| x.imported && x.id == c.id) {
        Some(i) => {
            comps[i] = c;
            i
        }
        None => {
            comps.push(c);
            comps.len() - 1
        }
    }
}

/// The Antigravity model question, with the display label(s) from the log next to the id.
pub fn model_question(id: &str, labels: &[String]) -> String {
    let shown = match labels {
        [] => String::new(),
        [one] => format!(" (Antigravity's label: \"{one}\")"),
        many => format!(
            " (Antigravity's labels in this session: {})",
            many.iter().map(|l| format!("\"{l}\"")).collect::<Vec<_>>().join(", ")
        ),
    };
    format!(
        "This Antigravity session used model `{id}`{shown}, which doesn't look like Gemini 4 Neon, Hydrogen or Carbon. Which model was it?"
    )
}

/// Session-list suffix: the Claude count is a cheap estimate; 0 means unknown.
pub fn prompt_count_suffix(estimate: usize) -> String {
    if estimate > 0 {
        format!("  (~{estimate} prompts)")
    } else {
        String::new()
    }
}

/// Status line for saved comparison files that failed to load; `None` when all loaded.
pub fn load_errors_line(errors: &[String]) -> Option<String> {
    if errors.is_empty() {
        return None;
    }
    Some(format!(
        "⚠ {} saved comparison file(s) could not be loaded and are not shown: {}",
        errors.len(),
        errors.join("; ")
    ))
}
