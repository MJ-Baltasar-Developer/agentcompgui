//! Dashboard view: side-by-side Dual Agent Workspace + recent comparisons overview.

use super::dual_workspace::show_dual_agent_panels;
use super::runs_tab::{ensure_sessions_loaded, poll_runs_background, start_comparison_from_picks, start_listing};
use super::theme::{
    card_frame, font_bold, page_heading, pill, section_heading, styled_button,
    styled_button_enabled, styled_small_button, well_frame, ButtonTone, accent_ag, accent_ag_soft,
    accent_claude, muted_ink, status_ok, status_ok_bg, status_warn, status_warn_bg, warm_ink,
};
use super::{App, Tab};
use crate::core::model::Agent;
use eframe::egui::{self, RichText};

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let ctx = ui.ctx().clone();

    ensure_sessions_loaded(&mut app.runs_state, &ctx);
    poll_runs_background(app);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        // Header bar
        ui.horizontal(|ui| {
            page_heading(
                ui,
                "Dual-Agent Starter Workspace",
                Some("Learn and compare Antigravity and Claude Code side-by-side—built for developers adopting both agents."),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let loading = app.runs_state.list_rx.is_some();
                if styled_button_enabled(ui, !loading, "↻ Refresh sessions", ButtonTone::Secondary).clicked() {
                    start_listing(&mut app.runs_state, &ctx);
                }
                let can_create = (app.runs_state.pick_ag.is_some() || app.runs_state.pick_cc.is_some())
                    && app.runs_state.read_rx.is_none()
                    && app.runs_state.confirm_model.is_none();
                if styled_button_enabled(ui, can_create, "＋ Compare picked", ButtonTone::Primary)
                    .on_hover_text("Create a comparison from the selected Antigravity and/or Claude Code sessions")
                    .clicked()
                {
                    start_comparison_from_picks(app, &ctx);
                    app.tab = Tab::Runs;
                }
                if loading || app.runs_state.read_rx.is_some() {
                    ui.spinner();
                }
            });
        });

        ui.add_space(8.0);

        // Quick KPI summary strip
        let total_cmps = app.comparisons.len();
        let clean_cmps = app
            .comparisons
            .iter()
            .filter(|c| !c.runs.is_empty() && c.runs.iter().all(|r| r.is_clean()))
            .count();
        let tester_label = if app.settings.tester.trim().is_empty() {
            "Unset (configure in Settings)".to_string()
        } else {
            app.settings.tester.clone()
        };

        card_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Tester:").family(font_bold()).color(muted_ink()));
                ui.label(RichText::new(&tester_label).family(font_bold()).color(warm_ink()));
                ui.separator();
                ui.label(RichText::new("Comparisons:").family(font_bold()).color(muted_ink()));
                pill(ui, &total_cmps.to_string(), accent_ag(), accent_ag_soft());
                ui.separator();
                ui.label(RichText::new("Verified clean:").family(font_bold()).color(muted_ink()));
                pill(
                    ui,
                    &format!("{clean_cmps}/{total_cmps}"),
                    if clean_cmps == total_cmps && total_cmps > 0 { status_ok() } else { status_warn() },
                    if clean_cmps == total_cmps && total_cmps > 0 { status_ok_bg() } else { status_warn_bg() },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("Prompt set: {}", app.runs_state.set_id)).small().color(muted_ink()));
                });
            });
        });

        ui.add_space(10.0);

        // Side-by-side Dual Agent Workspace
        let active_cmp = app
            .selected
            .and_then(|i| app.comparisons.get(i))
            .or_else(|| app.comparisons.last());
        show_dual_agent_panels(ui, &mut app.runs_state, active_cmp, 340.0);

        ui.add_space(12.0);

        // Recent Comparisons table
        card_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                section_heading(ui, "Recent Comparisons");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if styled_button(ui, "Open Runs / Sessions →", ButtonTone::SoftBlue).clicked() {
                        app.tab = Tab::Runs;
                    }
                    if styled_button(ui, "Open Analytics →", ButtonTone::SoftWarm).clicked() {
                        app.tab = Tab::Analytics;
                    }
                });
            });
            ui.add_space(6.0);

            if app.comparisons.is_empty() {
                well_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("No comparisons yet. Pick a session from Antigravity and/or Claude Code above and click \"＋ Compare picked\".")
                            .color(muted_ink()),
                    );
                });
            } else {
                egui::Grid::new("dashboard_recent_cmps")
                    .striped(true)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        for h in ["Tester", "Prompt Set", "Created", "Antigravity", "Claude Code", "Actions"] {
                            let color = match h {
                                "Antigravity" => accent_ag(),
                                "Claude Code" => accent_claude(),
                                _ => muted_ink(),
                            };
                            ui.label(RichText::new(h).small().family(font_bold()).color(color));
                        }
                        ui.end_row();

                        for (i, c) in app.comparisons.iter().enumerate().rev().take(8) {
                            let tester = if c.tester.is_empty() { "(no name)" } else { &c.tester };
                            ui.label(RichText::new(tester).family(font_bold()).color(warm_ink()));
                            ui.label(&c.prompt_set);
                            ui.label(
                                RichText::new(c.created.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
                                    .small()
                                    .color(muted_ink()),
                            );
                            run_status_cell(ui, c.run(Agent::Antigravity));
                            run_status_cell(ui, c.run(Agent::Claude));
                            ui.horizontal(|ui| {
                                if styled_small_button(ui, "Inspect", ButtonTone::SoftBlue).clicked() {
                                    app.selected = Some(i);
                                    app.tab = Tab::Runs;
                                }
                                if styled_small_button(ui, "Analyze", ButtonTone::SoftWarm).clicked() {
                                    app.selected = Some(i);
                                    app.tab = Tab::Analytics;
                                }
                            });
                            ui.end_row();
                        }
                    });
            }
        });
    });
}

fn run_status_cell(ui: &mut egui::Ui, run: Option<&crate::core::model::Run>) {
    match run {
        None => {
            ui.label(RichText::new("—").color(muted_ink()));
        }
        Some(r) => {
            let warns = r.open_warnings().count();
            if warns == 0 {
                pill(ui, &format!("{} steps · Clean", r.steps.len()), status_ok(), status_ok_bg());
            } else {
                pill(ui, &format!("{} steps · {warns} warn", r.steps.len()), status_warn(), status_warn_bg());
            }
        }
    }
}
