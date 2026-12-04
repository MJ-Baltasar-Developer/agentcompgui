//! Runs tab: session lists, comparison creation, paste fallback, saved/imported comparisons.

use super::dual_workspace::show_dual_agent_panels;
use super::runs_logic::{
    load_errors_line, model_question, set_run, should_rebuild, upsert_imported,
};
use super::theme::{
    agent_accent, agent_card_frame, agent_header_frame, card_frame, font_bold, font_extrabold,
    page_heading, section_heading, styled_button, styled_button_enabled, ButtonTone, muted_ink,
    status_err, status_warn, warm_ink,
};
use super::App;
use crate::core::analysis::{build_run, pasted_run, session_total_paste, steps_from_paste, PasteRow};
use crate::core::model::{
    Agent, Comparison, Run, SessionLog, SessionSummary, Source, Warning,
};
use crate::core::store::{export_json, new_id, to_csv};
use crate::core::{antigravity, claude};
use eframe::egui::{self, RichText};
use std::sync::mpsc::{channel, Receiver};

/// Result of the background session read: (antigravity log, claude log, antigravity id, claude id).
type ReadResult = (Option<SessionLog>, Option<SessionLog>, String, String);

const CLAUDE_NOTE: &str =
    "Per-prompt numbers exclude background calls Claude Code does not log per message.";

const PASTE_CLAUDE: &str = "Claude Code (CLI or VS Code panel): after each prompt, type /context and note the total tokens in use and the window size; type /cost (and /usage if it exists in your version) and note any token counts shown for the session. Teams-account behaviour is unverified: if /cost shows only money or \"included in plan\", use only /context and the session totals, and say so in the note. Paste exactly what the screen shows (running totals), do not do arithmetic.";
const PASTE_ANTIGRAVITY: &str = "Antigravity (IDE): look for a usage or context indicator in the conversation view/agent panel; the exact menu is unverified. If a panel shows input, output and context after a prompt, paste those. If nothing shows tokens, use \"session totals only\" and rely on the auto numbers, which are read from the local database. CLI: the installed agy binary contains the strings /status, \"Remaining AI Credits\" and \"Set the reasoning effort\" / \"Effort set to %s\" (so a /status screen and an effort selector exist), but what /status prints was not checked.";
const PASTE_FOOT: &str = "Because on-disk numbers exist for both agents, the paste form is a fallback and a cross-check, and every pasted number keeps the pasted badge. These instructions are unverified; the first real tester should confirm them.";

#[derive(Default)]
pub struct PasteForm {
    pub enabled: bool,
    pub running_totals: bool,
    pub totals_only: bool,
    pub rows: Vec<[String; 3]>,
}

impl PasteForm {
    fn fresh() -> PasteForm {
        PasteForm { running_totals: true, ..Default::default() }
    }
}

#[derive(Default)]
pub struct RunsState {
    pub ag_sessions: Vec<SessionSummary>,
    pub cc_sessions: Vec<SessionSummary>,
    pub pick_ag: Option<usize>,
    pub pick_cc: Option<usize>,
    pub set_id: String,
    pub paste: [PasteForm; 2],
    pub confirm_model: Option<String>,
    // Not part of the brief's field list: plumbing for threads, modal and messages.
    pub list_rx: Option<Receiver<(Vec<SessionSummary>, Vec<SessionSummary>)>>,
    pub listed_once: bool,
    pub read_rx: Option<Receiver<ReadResult>>,
    /// Comparison id and Antigravity log the open model question belongs to.
    confirm_ctx: Option<(String, SessionLog)>,
    note_pending: bool,
    last_cmp_id: Option<String>,
    status: Option<(String, bool)>,
    init: bool,
}

/// "12,345" -> Some(12345); blank or anything with a non-digit -> None (missing, never 0).
pub fn parse_cell(s: &str) -> Option<u64> {
    let t: String = s.chars().filter(|c| !matches!(c, ',' | '_') && !c.is_whitespace()).collect();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    t.parse().ok()
}

pub fn rows_from_form(f: &PasteForm) -> Vec<PasteRow> {
    f.rows
        .iter()
        .map(|r| PasteRow {
            input: parse_cell(&r[0]),
            output: parse_cell(&r[1]),
            context_used: parse_cell(&r[2]),
        })
        .collect()
}

fn truncate(s: &str, n: usize) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > n {
        format!("{}…", one.chars().take(n).collect::<String>())
    } else {
        one
    }
}

fn idx(a: Agent) -> usize {
    if a == Agent::Antigravity { 0 } else { 1 }
}

/// Build a run from a log, applying context-window rulings.
fn prepare_run(
    mut log: SessionLog,
    set: &crate::core::prompts::PromptSet,
    settings: &crate::core::store::Settings,
) -> Run {
    match log.agent {
        Agent::Claude => log.context_window = Some(settings.claude_context_window),
        Agent::Antigravity => {
            if log.context_window.is_none() {
                log.context_window = Some(settings.google_context_window_fallback);
            }
        }
    }
    let mut run = build_run(&log, set, &settings.google_extra_ids);
    run.reported_totals = log.reported_totals.clone();
    run
}

fn first_mismatch(run: &Run) -> Option<String> {
    run.warnings.iter().find_map(|w| match w {
        Warning::ModelMismatch { found } => Some(found.clone()),
        _ => None,
    })
}

pub fn start_listing(st: &mut RunsState, ctx: &egui::Context) {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    st.list_rx = Some(rx);
    st.listed_once = true;
    std::thread::spawn(move || {
        let ag = antigravity::list_sessions(&antigravity::default_roots());
        let cc = claude::list_sessions(&claude::default_root());
        let _ = tx.send((ag, cc));
        ctx.request_repaint();
    });
}

pub fn ensure_sessions_loaded(st: &mut RunsState, ctx: &egui::Context) {
    if !st.init {
        st.init = true;
        st.paste = [PasteForm::fresh(), PasteForm::fresh()];
    }
    if !st.listed_once {
        start_listing(st, ctx);
    }
}

pub fn start_comparison_from_picks(app: &mut App, ctx: &egui::Context) {
    let st = &mut app.runs_state;
    if st.set_id.is_empty() {
        if let Some(s) = app.sets.first() {
            st.set_id = s.id.clone();
        }
    }
    let a = st.pick_ag.and_then(|i| st.ag_sessions.get(i)).map(|s| s.path.clone());
    let c = st.pick_cc.and_then(|i| st.cc_sessions.get(i)).map(|s| s.path.clone());
    let (tx, rx) = channel();
    st.read_rx = Some(rx);
    let (set_id, tester) = (st.set_id.clone(), app.settings.tester.clone());
    let ctx2 = ctx.clone();
    std::thread::spawn(move || {
        let ag = a.map(|p| antigravity::read_session(&p));
        let cc = c.map(|p| claude::read_session(&p));
        let _ = tx.send((ag, cc, set_id, tester));
        ctx2.request_repaint();
    });
}

pub fn poll_runs_background(app: &mut App) {
    let App { store, settings, sets, comparisons, selected, runs_state: st, .. } = app;
    if st.set_id.is_empty() {
        if let Some(s) = sets.first() {
            st.set_id = s.id.clone();
        }
    }
    if let Some(rx) = &st.list_rx {
        if let Ok((ag, cc)) = rx.try_recv() {
            st.ag_sessions = ag;
            st.cc_sessions = cc;
            st.pick_ag = None;
            st.pick_cc = None;
            st.list_rx = None;
        }
    }
    let mut finished = None;
    if let Some(rx) = &st.read_rx {
        if let Ok(r) = rx.try_recv() {
            finished = Some(r);
        }
    }
    if let Some((ag, cc, set_id, tester)) = finished {
        st.read_rx = None;
        let set_id_msg = set_id.clone();
        if let Some(set) = sets.iter().find(|s| s.id == set_id) {
            let now = chrono::Utc::now();
            let mut c = Comparison {
                id: new_id(now, &tester),
                tester,
                prompt_set: set_id,
                created: now,
                imported: false,
                runs: vec![],
            };
            for log in [ag, cc].into_iter().flatten() {
                let is_ag = log.agent == Agent::Antigravity;
                let run = prepare_run(log.clone(), set, settings);
                if is_ag {
                    if let Some(id) = first_mismatch(&run) {
                        st.confirm_model = Some(id);
                        st.confirm_ctx = Some((c.id.clone(), log));
                    }
                }
                set_run(&mut c, run);
            }
            if c.run(Agent::Antigravity).is_none_or(|r| first_mismatch(r).is_none()) {
                st.confirm_model = None;
                st.confirm_ctx = None;
            }
            match store.save(&c) {
                Ok(_) => st.status = Some(("Comparison created and saved.".into(), false)),
                Err(e) => st.status = Some((format!("Could not save: {e}"), true)),
            }
            comparisons.push(c);
            *selected = Some(comparisons.len() - 1);
        } else {
            st.status = Some((format!("Prompt set {set_id_msg} was not found; no comparison was created."), true));
        }
    }
}

fn status_label(ui: &mut egui::Ui, st: &RunsState) {
    if let Some((m, err)) = &st.status {
        ui.colored_label(if *err { status_err() } else { ui.visuals().text_color() }, m);
    }
}

fn pick_file<T>(f: impl FnOnce() -> Option<T>) -> Result<Option<T>, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .map_err(|_| "No file dialog is available on this system (no desktop portal).".to_string())
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let ctx = ui.ctx().clone();
    ensure_sessions_loaded(&mut app.runs_state, &ctx);
    poll_runs_background(app);
    let App { store, settings, sets, comparisons, selected, runs_state: st, load_errors, .. } = app;

    // Model question modal.
    if let (Some(id), Some((cid, ctx_log))) = (st.confirm_model.clone(), st.confirm_ctx.clone()) {
        let mut answer: Option<bool> = None;
        egui::Window::new("Check the Antigravity model")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(&ctx, |ui| {
                ui.label(model_question(&id, &ctx_log.efforts));
                ui.horizontal(|ui| {
                    if styled_button(ui, "Yes, remember it", ButtonTone::Success).clicked() {
                        answer = Some(true);
                    }
                    if styled_button(ui, "No", ButtonTone::Secondary).clicked() {
                        answer = Some(false);
                    }
                });
            });
        match answer {
            Some(true) => {
                let mut errors: Vec<String> = vec![];
                if !settings.google_extra_ids.contains(&id) {
                    settings.google_extra_ids.push(id);
                }
                if let Err(e) = store.save_settings(settings) {
                    errors.push(format!("Could not save settings: {e}"));
                }
                let (_, log) = st.confirm_ctx.take().expect("checked above");
                st.confirm_model = None;
                if let Some(c) = comparisons.iter_mut().find(|c| c.id == cid) {
                    if should_rebuild(c.run(Agent::Antigravity), &log.session_id) {
                        if let Some(set) = sets.iter().find(|s| s.id == c.prompt_set) {
                            let old = c.run(Agent::Antigravity).map(|r| (r.effort_confirmed, r.steps.iter().map(|s| s.note.clone()).collect::<Vec<_>>()));
                            let mut run = prepare_run(log.clone(), set, settings);
                            if let Some((eff, notes)) = old {
                                run.effort_confirmed = eff;
                                for (s, n) in run.steps.iter_mut().zip(notes) {
                                    s.note = n;
                                }
                            }
                            let again = first_mismatch(&run);
                            set_run(c, run);
                            if let Err(e) = store.save(c) {
                                errors.push(format!("Could not save: {e}"));
                            }
                            if let Some(id2) = again {
                                st.confirm_model = Some(id2);
                                st.confirm_ctx = Some((cid, log));
                            }
                        } else {
                            errors.push(format!("Prompt set {} was not found; the run was not rebuilt.", c.prompt_set));
                        }
                    }
                }
                if !errors.is_empty() {
                    st.status = Some((errors.join(" "), true));
                }
            }
            Some(false) => {
                st.confirm_model = None;
                st.confirm_ctx = None;
            }
            None => {}
        }
    }

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if let Some(line) = load_errors_line(load_errors) {
            ui.colored_label(status_err(), line);
        }
        // Header.
        card_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                page_heading(
                    ui,
                    "Practice Runs & Sessions",
                    Some("Pair a session from your familiar agent with one from the new agent to inspect token & context differences."),
                );
                ui.separator();
                ui.label(RichText::new("Tester name:").family(font_bold()).color(muted_ink()));
                let r = ui.add(egui::TextEdit::singleline(&mut settings.tester).desired_width(180.0));
                if r.changed() {
                    if let Err(e) = store.save_settings(settings) {
                        st.status = Some((format!("Could not save settings: {e}"), true));
                    }
                }
                let loading = st.list_rx.is_some();
                if styled_button_enabled(ui, !loading, "↻ Refresh sessions", ButtonTone::Secondary).clicked() {
                    start_listing(st, &ctx);
                }
                if loading {
                    ui.spinner();
                }
            });
            status_label(ui, st);
        });

        ui.add_space(8.0);

        // Side-by-side Dual Agent Session Lists.
        let active_cmp = (*selected).and_then(|i| comparisons.get(i));
        show_dual_agent_panels(ui, st, active_cmp, 240.0);

        // Create.
        ui.add_space(8.0);
        card_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Prompt set:").family(font_bold()).color(muted_ink()));
                egui::ComboBox::from_id_salt("runs_set")
                    .selected_text(st.set_id.clone())
                    .show_ui(ui, |ui| {
                        for s in sets.iter() {
                            ui.selectable_value(&mut st.set_id, s.id.clone(), format!("{} ({})", s.name, s.id));
                        }
                    });
                let busy = st.read_rx.is_some();
                let any = (st.pick_ag.is_some() || st.pick_cc.is_some()) && st.confirm_model.is_none();
                if styled_button_enabled(ui, any && !busy, "＋ Create comparison", ButtonTone::Primary)
                    .on_hover_text("Pick one session per agent (one is enough; the other can be pasted).")
                    .clicked()
                {
                    let a = st.pick_ag.and_then(|i| st.ag_sessions.get(i)).map(|s| s.path.clone());
                    let c = st.pick_cc.and_then(|i| st.cc_sessions.get(i)).map(|s| s.path.clone());
                    let (tx, rx) = channel();
                    st.read_rx = Some(rx);
                    let (set_id, tester) = (st.set_id.clone(), settings.tester.clone());
                    let ctx2 = ctx.clone();
                    std::thread::spawn(move || {
                        let ag = a.map(|p| antigravity::read_session(&p));
                        let cc = c.map(|p| claude::read_session(&p));
                        let _ = tx.send((ag, cc, set_id, tester));
                        ctx2.request_repaint();
                    });
                }
                if styled_button_enabled(ui, !busy, "New empty comparison (paste only)", ButtonTone::Secondary).clicked() {
                    let now = chrono::Utc::now();
                    let c = Comparison {
                        id: new_id(now, &settings.tester),
                        tester: settings.tester.clone(),
                        prompt_set: st.set_id.clone(),
                        created: now,
                        imported: false,
                        runs: vec![],
                    };
                    if let Err(e) = store.save(&c) {
                        st.status = Some((format!("Could not save: {e}"), true));
                    }
                    comparisons.push(c);
                    *selected = Some(comparisons.len() - 1);
                }
                if busy {
                    ui.spinner();
                    ui.label("Reading logs…");
                }
            });
        });

        ui.add_space(8.0);
        section_heading(ui, "Saved comparisons");
        ui.horizontal(|ui| {
            if styled_button(ui, "Import…", ButtonTone::SoftBlue).clicked() {
                match pick_file(|| rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file()) {
                    Err(e) => st.status = Some((e, true)),
                    Ok(None) => {}
                    Ok(Some(p)) => match store.import(&p) {
                        Ok(c) => {
                            st.status = Some((format!("Imported {}.", c.id), false));
                            *selected = Some(upsert_imported(comparisons, c));
                        }
                        Err(e) => st.status = Some((format!("Import failed: {e}"), true)),
                    },
                }
            }
        });
        if comparisons.is_empty() {
            ui.label("No saved comparisons yet.");
        }
        for (i, c) in comparisons.iter().enumerate() {
            let label = if c.imported {
                format!("imported · {} · {} · {}", c.tester, c.prompt_set, c.created.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M"))
            } else {
                format!("{} · {} · {}", if c.tester.is_empty() { "(no name)" } else { &c.tester }, c.prompt_set, c.created.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M"))
            };
            if ui.selectable_label(*selected == Some(i), label).clicked() {
                *selected = Some(i);
            }
        }

        let Some(sel) = *selected else { return };
        let Some(set) = comparisons.get(sel).and_then(|c| sets.iter().find(|s| s.id == c.prompt_set)).cloned() else {
            if sel < comparisons.len() {
                ui.colored_label(status_warn(), format!("⚠ Prompt set {} is not installed in this version; showing numbers only.", comparisons[sel].prompt_set));
            }
            return;
        };
        let Some(c) = comparisons.get_mut(sel) else { return };
        ui.separator();
        detail(ui, c, &set, store, settings, st);
    });
}

fn detail(
    ui: &mut egui::Ui,
    c: &mut Comparison,
    set: &crate::core::prompts::PromptSet,
    store: &crate::core::store::Store,
    _settings: &crate::core::store::Settings,
    st: &mut RunsState,
) {
    let readonly = c.imported;
    if st.last_cmp_id.as_deref() != Some(c.id.as_str()) {
        st.last_cmp_id = Some(c.id.clone());
        st.paste = [PasteForm::fresh(), PasteForm::fresh()];
        st.note_pending = false;
    }
    section_heading(
        ui,
        &format!(
            "{}{} · {}",
            if readonly { "imported · " } else { "" },
            if c.tester.is_empty() { "(no name)" } else { &c.tester },
            c.prompt_set
        ),
    );
    ui.horizontal(|ui| {
        if styled_button(ui, "Export JSON", ButtonTone::SoftBlue).clicked() {
            let name = format!("{}.json", c.id);
            match pick_file(|| rfd::FileDialog::new().set_file_name(name).add_filter("JSON", &["json"]).save_file()) {
                Err(e) => st.status = Some((e, true)),
                Ok(None) => {}
                Ok(Some(p)) => {
                    st.status = Some(match export_json(c, &p) {
                        Ok(()) => (format!("Exported to {}.", p.display()), false),
                        Err(e) => (format!("Export failed: {e}"), true),
                    })
                }
            }
        }
        if styled_button(ui, "Export CSV", ButtonTone::SoftWarm).clicked() {
            let name = format!("{}.csv", c.id);
            match pick_file(|| rfd::FileDialog::new().set_file_name(name).add_filter("CSV", &["csv"]).save_file()) {
                Err(e) => st.status = Some((e, true)),
                Ok(None) => {}
                Ok(Some(p)) => {
                    st.status = Some(match std::fs::write(&p, to_csv(c)) {
                        Ok(()) => (format!("Exported to {}.", p.display()), false),
                        Err(e) => (format!("Export failed: {e}"), true),
                    })
                }
            }
        }
    });
    status_label(ui, st);
    if readonly {
        ui.label("Imported comparisons are read-only.");
    }

    let mut dirty = false;
    for agent in [Agent::Antigravity, Agent::Claude] {
        ui.add_space(8.0);
        agent_card_frame(agent).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            agent_header_frame(agent).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(agent.label())
                        .size(16.5)
                        .family(font_extrabold())
                        .color(agent_accent(agent)),
                );
            });
            ui.add_space(6.0);
            let Some(run) = c.runs.iter_mut().find(|r| r.agent == agent) else {
                ui.label("No run for this agent yet.");
                if !readonly {
                    paste_section(ui, c, agent, set, store, st);
                }
                return;
            };
            let pasted = run.is_pasted();
            let auto = run.steps.iter().any(|s| s.source == Source::Auto);
            let models = if !run.model_ids.is_empty() {
                run.model_ids.join(", ")
            } else {
                run.model_id.clone().unwrap_or_else(|| "unknown".into())
            };
            ui.label(format!(
                "Model: {} · source: {}",
                models,
                match (auto, pasted) {
                    (true, true) => "auto + pasted",
                    (false, true) => "pasted",
                    _ => "auto",
                }
            ));
            // Effort.
            let not_checked = run.warnings.contains(&Warning::EffortNotChecked);
            if not_checked || pasted {
                let r = ui.add_enabled(!readonly, egui::Checkbox::new(&mut run.effort_confirmed, "I ran this on Medium"));
                dirty |= r.changed();
            } else if !run.warnings.iter().any(|w| matches!(w, Warning::EffortMismatch { .. })) {
                ui.label("✔ Effort: Medium (read from the log)");
            }
            // Model: pasted numbers carry no model id, so the tester confirms it.
            if run.warnings.contains(&Warning::ModelNotVerified) {
                let text = format!("I ran this on {}", agent.required_model());
                let r = ui.add_enabled(!readonly, egui::Checkbox::new(&mut run.model_confirmed, text));
                dirty |= r.changed();
            }
            // Warnings: always visible.
            for w in run.open_warnings() {
                ui.colored_label(status_warn(), format!("⚠ {}", w.message()));
            }
            if agent == Agent::Claude && auto {
                ui.small(CLAUDE_NOTE);
            }
            // Steps.
            egui::Grid::new(format!("steps_{:?}", agent)).striped(true).show(ui, |ui| {
                for h in ["#", "Input", "Output", "Context", "Nudges", "Source", "Note"] {
                    ui.label(RichText::new(h).family(font_bold()).color(warm_ink()));
                }
                ui.end_row();
                for s in run.steps.iter_mut() {
                    let f = |v: Option<u64>| v.map(|n| n.to_string()).unwrap_or_else(|| "–".into());
                    ui.label(if s.prompt_no == 0 { "all".to_string() } else { s.prompt_no.to_string() });
                    ui.label(f(s.usage.input));
                    ui.label(f(s.usage.output));
                    ui.label(f(s.usage.context_used));
                    ui.label(s.nudges.to_string());
                    ui.label(match s.source { Source::Auto => "auto", Source::Pasted => "pasted" });
                    if readonly {
                        ui.label(&s.note);
                    } else {
                        let r = ui.add(egui::TextEdit::singleline(&mut s.note).desired_width(220.0));
                        if r.changed() {
                            st.note_pending = true;
                        }
                        if r.lost_focus() && st.note_pending {
                            st.note_pending = false;
                            dirty = true;
                        }
                    }
                    ui.end_row();
                }
            });
            if !readonly {
                paste_section(ui, c, agent, set, store, st);
            }
        });
    }
    if dirty && !readonly {
        if let Err(e) = store.save(c) {
            st.status = Some((format!("Could not save: {e}"), true));
        }
    }
}

fn paste_section(
    ui: &mut egui::Ui,
    c: &mut Comparison,
    agent: Agent,
    set: &crate::core::prompts::PromptSet,
    store: &crate::core::store::Store,
    st: &mut RunsState,
) {
    let form = &mut st.paste[idx(agent)];
    ui.checkbox(&mut form.enabled, "Paste numbers instead");
    if !form.enabled {
        return;
    }
    ui.colored_label(status_warn(), "⚠ Pasted numbers replace this agent's run in this comparison.");
    ui.horizontal(|ui| {
        ui.radio_value(&mut form.running_totals, true, "running totals (as shown on screen)");
        ui.radio_value(&mut form.running_totals, false, "per-prompt numbers");
        ui.checkbox(&mut form.totals_only, "session totals only");
    });
    let n = if form.totals_only { 1 } else { set.prompts.len() };
    if form.rows.len() != n {
        form.rows.resize(n, Default::default());
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            egui::Grid::new(format!("paste_{:?}", agent)).show(ui, |ui| {
                for h in ["Prompt", "Input", "Output", "Context used"] {
                    ui.label(RichText::new(h).family(font_bold()).color(warm_ink()));
                }
                ui.end_row();
                for (i, row) in form.rows.iter_mut().enumerate() {
                    let lbl = if form.totals_only {
                        "Whole session".to_string()
                    } else {
                        format!("{}. {}", set.prompts[i].no, truncate(&set.prompts[i].title, 30))
                    };
                    ui.label(lbl);
                    for cell in row.iter_mut() {
                        let bad = !cell.trim().is_empty() && parse_cell(cell).is_none();
                        let mut te = egui::TextEdit::singleline(cell).desired_width(90.0);
                        if bad {
                            te = te.text_color(status_err());
                        }
                        ui.add(te);
                    }
                    ui.end_row();
                }
            });
            ui.small("Blank cell = missing (not 0). Commas and underscores are allowed; cells with other characters are treated as missing (shown in red).");
        });
        ui.vertical(|ui| {
            ui.set_max_width(380.0);
            ui.label(if agent == Agent::Claude { PASTE_CLAUDE } else { PASTE_ANTIGRAVITY });
            ui.small(PASTE_FOOT);
        });
    });
    if styled_button(ui, "Use pasted numbers", ButtonTone::Success).clicked() {
        let rows = rows_from_form(form);
        let run = if form.totals_only {
            session_total_paste(agent, &rows[0])
        } else {
            let (steps, warnings) = steps_from_paste(&rows, form.running_totals);
            let steps = steps
                .into_iter()
                .map(|mut s| {
                    // Form rows are the library prompts in order; row k is prompt set.prompts[k-1].
                    if let Some(p) = (s.prompt_no as usize).checked_sub(1).and_then(|k| set.prompts.get(k)) {
                        s.prompt_no = p.no;
                    }
                    s
                })
                .collect();
            pasted_run(agent, steps, warnings, false)
        };
        set_run(c, run);
        st.status = Some(match store.save(c) {
            Ok(_) => ("Pasted numbers saved (they replaced this agent's run).".into(), false),
            Err(e) => (format!("Could not save: {e}"), true),
        });
    }
}
