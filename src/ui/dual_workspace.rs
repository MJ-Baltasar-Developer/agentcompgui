//! Side-by-side Dual Agent Workspace panels (Antigravity + Claude Code).

use super::branding::agent_logo_widget;
use super::runs_tab::RunsState;
use super::theme::{
    agent_accent, agent_card_frame, agent_header_frame, agent_soft_bg, agent_subcard_frame,
    font_bold, font_extrabold, font_semibold, muted_ink, paper_alt, pill, status_ok,
    status_ok_bg, status_warn, status_warn_bg, stone_border, warm_ink, well_frame,
};
use crate::core::model::{Agent, Comparison, Run, SessionSummary, Usage};
use crate::core::{antigravity, claude};
use eframe::egui::{self, RichText};

/// Render Antigravity and Claude Code side-by-side with logos, verification pills, and structured session cards.
pub fn show_dual_agent_panels(
    ui: &mut egui::Ui,
    st: &mut RunsState,
    active_cmp: Option<&Comparison>,
    list_height: f32,
) {
    let ag_empty = format!(
        "No Antigravity sessions found in {}. See How-To.",
        antigravity::default_roots()
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(" or ")
    );
    let cc_empty = format!(
        "No Claude Code sessions found in {}. See How-To.",
        claude::default_root().display()
    );

    let ag_run = active_cmp.and_then(|c| c.run(Agent::Antigravity));
    let cc_run = active_cmp.and_then(|c| c.run(Agent::Claude));

    ui.columns(2, |cols| {
        agent_panel(
            &mut cols[0],
            Agent::Antigravity,
            &st.ag_sessions,
            &mut st.pick_ag,
            ag_run,
            &ag_empty,
            list_height,
        );
        agent_panel(
            &mut cols[1],
            Agent::Claude,
            &st.cc_sessions,
            &mut st.pick_cc,
            cc_run,
            &cc_empty,
            list_height,
        );
    });
}

fn agent_panel(
    ui: &mut egui::Ui,
    agent: Agent,
    sessions: &[SessionSummary],
    pick: &mut Option<usize>,
    active_run: Option<&Run>,
    empty_msg: &str,
    list_height: f32,
) {
    let accent = agent_accent(agent);
    let soft_bg = agent_soft_bg(agent);

    agent_card_frame(agent).show(ui, |ui| {
        ui.set_min_width(ui.available_width());

        // Agent header banner colored in the agent's main colorway
        agent_header_frame(agent).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                agent_logo_widget(ui, agent, 30.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(agent.label())
                            .size(18.5)
                            .family(font_extrabold())
                            .color(accent),
                    );
                    ui.label(
                        RichText::new(format!("Target: {} · Medium", agent.required_model()))
                            .small()
                            .family(font_semibold())
                            .color(muted_ink()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill(
                        ui,
                        &format!("{} session{}", sessions.len(), if sessions.len() == 1 { "" } else { "s" }),
                        accent,
                        paper_alt(),
                    );
                    if pick.is_some() {
                        pill(ui, "Selected", status_ok(), status_ok_bg());
                    }
                });
            });
        });

        // Active / latest comparison summary strip for this agent
        if let Some(run) = active_run {
            ui.add_space(6.0);
            run_summary_strip(ui, run);
        }

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);

        if sessions.is_empty() {
            well_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(empty_msg).small().color(muted_ink()));
            });
            return;
        }

        // Structured session cards
        egui::ScrollArea::vertical()
            .id_salt(("dual_ws_sessions", agent.label()))
            .max_height(list_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, s) in sessions.iter().enumerate() {
                    let is_sel = *pick == Some(i);
                    let resp = agent_subcard_frame(agent, is_sel)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let date = s
                                .modified
                                .map(|d| d.with_timezone(&chrono::Local).format("%b %d · %H:%M").to_string())
                                .unwrap_or_else(|| "Unknown date".into());
                            let title = [&s.title, &s.first_prompt]
                                .into_iter()
                                .find(|t| !t.trim().is_empty())
                                .map(|t| truncate_one_line(t, 64))
                                .unwrap_or_else(|| "(untitled conversation)".into());

                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&title).family(font_bold()).color(warm_ink()));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if is_sel {
                                        pill(ui, "Picked", status_ok(), status_ok_bg());
                                    } else {
                                        pill(ui, "Ready", accent, soft_bg);
                                    }
                                });
                            });

                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(date).small().color(muted_ink()));
                                ui.label(RichText::new("·").small().color(muted_ink()));
                                let p_label = if s.prompt_count_estimate > 0 {
                                    format!("{} prompts", s.prompt_count_estimate)
                                } else {
                                    "DB log (prompts auto-split)".into()
                                };
                                ui.label(RichText::new(p_label).small().color(muted_ink()));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let short_id = truncate_one_line(&s.session_id, 14);
                                    ui.label(RichText::new(short_id).small().monospace().color(muted_ink()));
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click());

                    if resp.clicked() {
                        *pick = if is_sel { None } else { Some(i) };
                    }
                    ui.add_space(5.0);
                }
            });
    });
}

fn run_summary_strip(ui: &mut egui::Ui, run: &Run) {
    let mut totals = Usage::default();
    for s in &run.steps {
        totals.add(&s.usage);
    }
    let warn_count = run.open_warnings().count();
    let is_pasted = run.is_pasted();
    let total_tok = totals.complete_total().unwrap_or_else(|| totals.total());

    egui::Frame::new()
        .fill(paper_alt())
        .stroke(egui::Stroke::new(0.8, stone_border()))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Active run:").small().strong().color(muted_ink()));
                ui.label(
                    RichText::new(format!("{} steps", run.steps.len()))
                        .small()
                        .strong()
                        .color(warm_ink()),
                );
                ui.label(RichText::new("·").small().color(muted_ink()));
                ui.label(
                    RichText::new(format!("{} tok", format_compact(total_tok)))
                        .small()
                        .strong()
                        .color(warm_ink()),
                );
                if let Some(rep) = &run.reported_totals {
                    ui.label(RichText::new("·").small().color(muted_ink()));
                    ui.label(
                        RichText::new(format!("reported {}", format_compact(rep.total())))
                            .small()
                            .color(muted_ink()),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if warn_count == 0 {
                        pill(ui, "Verified", status_ok(), status_ok_bg());
                    } else {
                        pill(
                            ui,
                            &format!("{warn_count} warn"),
                            status_warn(),
                            status_warn_bg(),
                        );
                    }
                    if is_pasted {
                        pill(ui, "Pasted", agent_accent(Agent::Antigravity), agent_soft_bg(Agent::Antigravity));
                    } else {
                        pill(ui, "Auto", status_ok(), status_ok_bg());
                    }
                });
            });
        });
}

fn format_compact(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn truncate_one_line(s: &str, max_chars: usize) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > max_chars {
        format!("{}…", one.chars().take(max_chars).collect::<String>())
    } else {
        one
    }
}
