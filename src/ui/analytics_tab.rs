//! Analytics tab: summary tiles, per-prompt table, 2D charts and the 3D graph.

use super::analytics_data::*;
use super::branding::agent_logo_widget;
use super::plot3d_widget::{kind_color, plot3d_widget};
use super::runs_tab::{ensure_sessions_loaded, poll_runs_background};
use super::theme::{
    accent_ag, accent_claude, agent_accent, agent_card_frame, agent_header_frame,
    agent_subcard_frame, card_frame, font_bold, font_extrabold, font_semibold, muted_ink,
    page_heading, pill, section_heading, section_subheading, segmented_tab, status_warn,
    styled_button, warm_ink, well_frame, ButtonTone, accent_ag_soft, status_ok, status_ok_bg,
};
use super::App;
use crate::core::aggregate::aggregate;
use crate::core::model::{Agent, SessionLog, Source};
use crate::core::plot3d::Camera;
use crate::core::store::Settings;
use crate::core::{antigravity, claude};
use eframe::egui::{self, Color32, RichText};
use egui_plot::{Bar, BarChart, HoverPosition, Legend, Line, LineStyle, Plot};
use std::sync::mpsc::{channel, Receiver};

const REPORTED_TOTAL_BADGE: &str =
    "[from Claude Code — last cost-state entry; may predate the last prompts; unverified vs /cost]";

#[derive(Default)]
pub struct AnalyticsState {
    pub mode: Mode,
    pub mode_picked: bool,
    pub include_warned: bool,
    pub metric: Metric,
    pub camera: Camera,
    /// Prompt set picked for "All testers".
    pub prompt_set: String,
    pub sample_logs: Vec<(String, SessionLog)>,
    pub sample_rx: Option<Receiver<Vec<(String, SessionLog)>>>,
    pub sample_loaded: bool,
}

fn agent_color(a: Agent) -> Color32 {
    agent_accent(a)
}

fn badge(ui: &mut egui::Ui, s: Source) {
    match s {
        Source::Auto => pill(ui, "auto", status_ok(), status_ok_bg()),
        Source::Pasted => pill(ui, "pasted", accent_ag(), accent_ag_soft()),
    }
}

fn num(v: Option<u64>) -> String {
    v.map_or("not reported".into(), |v| v.to_string())
}

/// A number line with its source badge; missing values are marked, not zero.
fn line(ui: &mut egui::Ui, label: &str, value: String, source: Source) {
    ui.horizontal(|ui| {
        ui.label(format!("{label}: {value}"));
        badge(ui, source);
    });
}

fn tile_ui(ui: &mut egui::Ui, t: &Tile, subtitle: Option<&str>) {
    let accent = agent_accent(t.agent);
    agent_card_frame(t.agent).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        agent_header_frame(t.agent).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                agent_logo_widget(ui, t.agent, 24.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(t.agent.label())
                            .size(18.0)
                            .family(font_extrabold())
                            .color(accent),
                    );
                    if let Some(sub) = subtitle {
                        ui.label(
                            RichText::new(sub)
                                .small()
                                .family(font_semibold())
                                .color(muted_ink()),
                        );
                    }
                });
            });
        });
        ui.add_space(4.0);
        if !t.models.is_empty() {
            ui.label(format!("Model{}: {}", if t.models.len() > 1 { "s seen" } else { "" }, t.models.join(", ")));
        } else if t.model_confirmed {
            ui.label(format!("Model: {} (ticked by tester; not read from a log)", t.agent.required_model()));
        } else {
            ui.colored_label(status_warn(), "⚠ Model id not known");
        }
        let s = t.source;
        line(ui, "Total input (fresh + cached + cache write)", num(t.total_input), s);
        let out = match (t.total_output, t.thinking) {
            (Some(o), Some(th)) => format!("{o} [thinking {th}]"),
            (Some(o), None) => format!("{o} [thinking not reported]"),
            (None, _) => num(None),
        };
        line(ui, "Total output", out, s);
        line(ui, "Subagent tokens", t.subagent.to_string(), s);
        if let Some(r) = t.reported_total {
            ui.horizontal(|ui| {
                ui.label(format!("Claude Code's own session total: {r}"));
                ui.label(RichText::new(REPORTED_TOTAL_BADGE).small().color(status_warn()));
            });
            ui.label(RichText::new("Per-prompt numbers exclude background calls Claude Code does not log per message.").small().weak());
        }
        let ctx = match (t.peak_context, t.context_pct) {
            (Some(c), Some(p)) => format!("{c} / {} ({p:.1}%)", t.window),
            _ => format!("not reported / {}", t.window),
        };
        line(ui, "Peak context used / window", ctx, s);
        if t.agent == Agent::Antigravity {
            ui.label(RichText::new("Window: Settings fallback (not stored in the run).").small().weak());
        }
        if t.session_totals_only {
            ui.label("Prompts: session totals only (no per-prompt split)");
        } else {
            ui.label(format!("Prompts: {}", t.prompts));
        }
        match &t.effort {
            EffortStatus::CheckedFromLog => ui.label("Effort: checked from log"),
            EffortStatus::ConfirmedByTester => ui.label("Effort: confirmed by tester"),
            EffortStatus::NotChecked => ui.colored_label(status_warn(), "Effort: ⚠ not checked"),
            EffortStatus::Mismatch(m) => ui.colored_label(status_warn(), format!("Effort: ⚠ {m}")),
        };
        if t.warnings.is_empty() {
            pill(ui, "✓ no warnings", status_ok(), status_ok_bg());
        }
        for w in &t.warnings {
            ui.colored_label(status_warn(), format!("⚠ {w}"));
        }
    });
}

fn cell(ui: &mut egui::Ui, v: Option<u64>, warned: bool) {
    match v {
        Some(v) => ui.label(v.to_string()),
        None if warned => ui.colored_label(status_warn(), "⚠ not reported"),
        None => ui.label("not reported"),
    };
}

fn table_mine(ui: &mut egui::Ui, rows: &[PromptRow]) {
    egui::ScrollArea::horizontal().id_salt("table_mine").show(ui, |ui| {
        egui::Grid::new("analytics_table_mine").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            for h in ["Prompt", "Agent", "Input (fresh + cache write)", "Cached", "Output", "Thinking", "Subagent", "Context used", "Nudges", "Source", "Note"] {
                ui.label(RichText::new(h).family(font_bold()).color(warm_ink()));
            }
            ui.end_row();
            for r in rows {
                let w = r.run_warned;
                let u = &r.usage;
                ui.label(r.label());
                if w {
                    ui.label(RichText::new(r.agent_cell()).family(font_bold()).color(status_warn()));
                } else {
                    ui.label(RichText::new(r.agent_cell()).family(font_bold()).color(agent_accent(r.agent)));
                }
                cell(ui, r.fresh(), w);
                cell(ui, u.cached_input, w);
                cell(ui, u.output, w);
                cell(ui, u.thinking, w);
                ui.label(u.subagent.to_string());
                cell(ui, u.context_used, w);
                ui.label(r.nudges.to_string());
                badge(ui, r.source);
                ui.label(&r.note);
                ui.end_row();
            }
        });
    });
}

fn table_agg(ui: &mut egui::Ui, rows: &[AggRow]) {
    egui::ScrollArea::horizontal().id_salt("table_agg").show(ui, |ui| {
        egui::Grid::new("analytics_table_agg").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            for h in ["Prompt", "Agent", "Total: mean (min–max, n)", "Output", "Context used"] {
                ui.label(RichText::new(h).family(font_bold()).color(warm_ink()));
            }
            ui.end_row();
            for r in rows {
                ui.label(if r.prompt_no == 0 { "session total".to_string() } else { format!("Prompt {}", r.prompt_no) });
                ui.label(RichText::new(r.agent.label()).family(font_bold()).color(agent_accent(r.agent)));
                for v in [&r.total, &r.output, &r.context_used] {
                    ui.label(v.as_deref().unwrap_or("–"));
                }
                ui.end_row();
            }
        });
    });
}

fn prompt_axis(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 && v >= 0.0 {
        if v == 0.0 { "session".into() } else { format!("{}", v as u32) }
    } else {
        String::new()
    }
}

fn draw_tokens_chart(ui: &mut egui::Ui, pts: &[ChartPoint], agents: &[Agent]) {
    card_frame().show(ui, |ui| {
        section_subheading(ui, "Tokens per prompt (total)", accent_ag());
        ui.add_space(4.0);
        Plot::new("tokens_per_prompt")
            .height(240.0)
            .legend(Legend::default())
            .allow_scroll(false)
            .x_axis_formatter(|m, _| prompt_axis(m.value))
            .show(ui, |pu| {
                for (i, a) in agents.iter().enumerate() {
                    let off = if agents.len() == 1 { 0.0 } else if i == 0 { -0.2 } else { 0.2 };
                    let bars = pts
                        .iter()
                        .filter(|p| p.agent == *a)
                        .filter_map(|p| p.total.map(|t| Bar::new(p.prompt_no as f64 + off, t).width(0.38)))
                        .collect();
                    pu.bar_chart(BarChart::new(a.label(), bars).color(agent_color(*a)));
                }
            });
    });
}

fn draw_context_chart(ui: &mut egui::Ui, pts: &[ChartPoint], agents: &[Agent], settings: &Settings) {
    card_frame().show(ui, |ui| {
        section_subheading(ui, "Context used per prompt (% of window)", accent_claude());
        ui.add_space(4.0);
        let window_of = |a: Agent| match a {
            Agent::Claude => settings.claude_context_window,
            Agent::Antigravity => settings.google_context_window_fallback,
        };
        let unknown: Vec<&str> = agents.iter().filter(|a| window_of(**a) == 0).map(|a| a.label()).collect();
        if !unknown.is_empty() {
            ui.colored_label(status_warn(), format!("⚠ window unknown: {} (line skipped)", unknown.join(", ")));
        }
        let windows: Vec<(String, u64)> = agents.iter().map(|a| (a.label().to_string(), window_of(*a))).collect();
        Plot::new("context_per_prompt")
            .height(240.0)
            .legend(Legend::default())
            .allow_scroll(false)
            .include_y(0.0)
            .include_y(100.0)
            .y_axis_label("% of context window")
            .x_axis_formatter(|m, _| prompt_axis(m.value))
            .label_formatter(move |hover| match hover {
                HoverPosition::NearDataPoint { plot_name, position, .. } => {
                    let win = windows.iter().find(|w| w.0 == *plot_name).map(|w| w.1).unwrap_or(0);
                    Some(format!(
                        "{plot_name}\nPrompt {}\n{:.1}% = {:.0} tokens of {win}",
                        position.x.round(),
                        position.y,
                        position.y * win as f64 / 100.0
                    ))
                }
                HoverPosition::Elsewhere { position } => Some(format!("{:.1}%", position.y)),
            })
            .show(ui, |pu| {
                for a in agents {
                    let win = window_of(*a);
                    if win == 0 {
                        continue;
                    }
                    let mut v: Vec<[f64; 2]> = pts
                        .iter()
                        .filter(|p| p.agent == *a)
                        .filter_map(|p| p.context_used.map(|c| [p.prompt_no as f64, c * 100.0 / win as f64]))
                        .collect();
                    v.sort_by(|x, y| x[0].total_cmp(&y[0]));
                    let style = match a {
                        Agent::Antigravity => LineStyle::Solid,
                        Agent::Claude => LineStyle::Dashed { length: 8.0 },
                    };
                    pu.line(Line::new(a.label(), v).color(agent_color(*a)).width(2.5).style(style));
                }
            });
    });
}

fn charts_2d(ui: &mut egui::Ui, pts: &[ChartPoint], settings: &Settings) {
    let agents: Vec<Agent> = [Agent::Antigravity, Agent::Claude]
        .into_iter()
        .filter(|a| pts.iter().any(|p| p.agent == *a))
        .collect();
    if ui.available_width() >= 760.0 {
        ui.columns(2, |cols| {
            draw_tokens_chart(&mut cols[0], pts, &agents);
            draw_context_chart(&mut cols[1], pts, &agents, settings);
        });
    } else {
        draw_tokens_chart(ui, pts, &agents);
        ui.add_space(10.0);
        draw_context_chart(ui, pts, &agents, settings);
    }
}

fn start_sample_load(
    st: &mut AnalyticsState,
    ag_sessions: &[crate::core::model::SessionSummary],
    cc_sessions: &[crate::core::model::SessionSummary],
    ctx: &egui::Context,
) {
    let ag_picks: Vec<_> = ag_sessions
        .iter()
        .take(2)
        .map(|s| (s.title.clone(), s.first_prompt.clone(), s.path.clone()))
        .collect();
    let cc_picks: Vec<_> = cc_sessions
        .iter()
        .take(2)
        .map(|s| (s.title.clone(), s.first_prompt.clone(), s.path.clone()))
        .collect();
    let (tx, rx) = channel();
    st.sample_rx = Some(rx);
    st.sample_loaded = true;
    let ctx2 = ctx.clone();
    std::thread::spawn(move || {
        let mut logs = Vec::new();
        for (idx, (title, first_prompt, path)) in ag_picks.into_iter().enumerate() {
            let log = antigravity::read_session(&path);
            let label = session_display_label(idx + 1, &title, &first_prompt, &log.session_id);
            logs.push((label, log));
        }
        for (idx, (title, first_prompt, path)) in cc_picks.into_iter().enumerate() {
            let log = claude::read_session(&path);
            let label = session_display_label(idx + 1, &title, &first_prompt, &log.session_id);
            logs.push((label, log));
        }
        let _ = tx.send(logs);
        ctx2.request_repaint();
    });
}

fn session_display_label(num: usize, title: &str, first_prompt: &str, session_id: &str) -> String {
    let raw = [title, first_prompt, session_id]
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .unwrap_or("Session");
    let one: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let clipped = if one.chars().count() > 44 {
        format!("{}…", one.chars().take(44).collect::<String>())
    } else {
        one
    };
    format!("Recent #{num}: {clipped}")
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let ctx = ui.ctx().clone();
    ensure_sessions_loaded(&mut app.runs_state, &ctx);
    poll_runs_background(app);

    if let Some(rx) = &app.analytics_state.sample_rx {
        if let Ok(logs) = rx.try_recv() {
            app.analytics_state.sample_logs = logs;
            app.analytics_state.sample_rx = None;
        }
    }

    let App { settings, sets, comparisons, selected, analytics_state: st, runs_state, .. } = app;
    if !st.mode_picked && comparisons.is_empty() {
        st.mode = Mode::Sample;
    }
    if st.mode == Mode::Mine && selected.is_none_or(|i| i >= comparisons.len()) {
        *selected = default_selection(comparisons);
    }
    if st.mode == Mode::Sample
        && !st.sample_loaded
        && runs_state.list_rx.is_none()
        && (!runs_state.ag_sessions.is_empty() || !runs_state.cc_sessions.is_empty())
    {
        start_sample_load(st, &runs_state.ag_sessions, &runs_state.cc_sessions, &ctx);
    }

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            page_heading(
                ui,
                "Learning Analytics",
                Some("See how each agent uses tokens, cache, and context per step—not to declare a winner, but to build good habits in both."),
            );
            ui.add_space(12.0);
            if segmented_tab(ui, st.mode == Mode::Sample, "Sample (2 recent / agent)").clicked() {
                st.mode = Mode::Sample;
                st.mode_picked = true;
            }
            if segmented_tab(ui, st.mode == Mode::Mine, "My comparison").clicked() {
                st.mode = Mode::Mine;
                st.mode_picked = true;
            }
            if segmented_tab(ui, st.mode == Mode::AllTesters, "All testers").clicked() {
                st.mode = Mode::AllTesters;
                st.mode_picked = true;
            }
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);

        let (rows_m, rows_a, pts, chart, tiles, caption);
        let mut sample_tiles: Vec<(String, Tile)> = Vec::new();
        match st.mode {
            Mode::Sample => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Live sample from the 2 most recent local sessions of each agent.")
                            .family(font_semibold())
                            .color(muted_ink()),
                    );
                    let busy = runs_state.list_rx.is_some() || st.sample_rx.is_some();
                    if styled_button(ui, "↻ Refresh sample", ButtonTone::Secondary).clicked() && !busy {
                        st.sample_loaded = false;
                        start_sample_load(st, &runs_state.ag_sessions, &runs_state.cc_sessions, &ctx);
                    }
                    if busy {
                        ui.spinner();
                        ui.label(RichText::new("Loading recent sessions…").small().color(muted_ink()));
                    }
                });
                if st.sample_logs.is_empty() {
                    if runs_state.list_rx.is_none() && st.sample_rx.is_none() {
                        well_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("No local Antigravity or Claude Code sessions found yet. Run a session or check How-To.")
                                    .color(muted_ink()),
                            );
                        });
                    }
                    return;
                }
                let raw_logs: Vec<SessionLog> = st.sample_logs.iter().map(|(_, l)| l.clone()).collect();
                for (label, log) in &st.sample_logs {
                    let r = run_from_session_log(log, settings);
                    sample_tiles.push((label.clone(), tile(&r, settings)));
                }
                let agg = sample_aggregate(&raw_logs, settings);
                caption = format!(
                    "Sample built from {} Antigravity and {} Claude Code recent local session(s).",
                    raw_logs.iter().filter(|l| l.agent == Agent::Antigravity).count(),
                    raw_logs.iter().filter(|l| l.agent == Agent::Claude).count(),
                );
                tiles = vec![];
                rows_m = vec![];
                rows_a = rows_agg(&agg);
                pts = points_agg(&agg);
                chart = bars_agg(&agg, st.metric);
            }
            Mode::Mine => {
                if comparisons.is_empty() {
                    well_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("No saved comparisons yet. Switch to \"Sample (2 recent / agent)\" above or create one in Runs / Sessions.")
                                .color(muted_ink()),
                        );
                    });
                    return;
                }
                let Some(c) = selected.and_then(|i| comparisons.get(i)) else {
                    ui.label("No comparison selected. Pick or create one in the Runs tab.");
                    return;
                };
                ui.label(RichText::new(format!("Tester: {}   Prompt set: {}", c.tester, c.prompt_set)).family(font_bold()).color(warm_ink()));
                caption = mine_source_caption(c);
                tiles = c.runs.iter().map(|r| tile(r, settings)).collect::<Vec<_>>();
                rows_m = rows_mine(c);
                rows_a = vec![];
                pts = points_mine(c);
                chart = bars_mine(c, st.metric);
            }
            Mode::AllTesters => {
                if comparisons.is_empty() {
                    well_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label("No comparisons yet. Go to the Runs tab to import or paste your numbers.");
                    });
                    return;
                }
                if st.prompt_set.is_empty() {
                    st.prompt_set = sets.first().map(|s| s.id.clone()).unwrap_or_default();
                }
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Prompt set").selected_text(st.prompt_set.clone()).show_ui(ui, |ui| {
                        for s in sets.iter() {
                            ui.selectable_value(&mut st.prompt_set, s.id.clone(), &s.id);
                        }
                    });
                    ui.checkbox(&mut st.include_warned, "include runs with ⚠");
                });
                let agg = aggregate(comparisons, &st.prompt_set, st.include_warned);
                ui.label(format!(
                    "Comparisons: {} (testers: {}). Each comparison counts once; means across comparisons, min–max and n shown in the table.",
                    agg.comparisons, agg.distinct_testers
                ));
                if st.include_warned {
                    ui.colored_label(status_warn(), "⚠ Runs with warnings are included in these numbers.");
                }
                if agg.cells.is_empty() {
                    ui.label("No usable runs for this prompt set.");
                    return;
                }
                caption = source_summary(comparisons, &st.prompt_set, st.include_warned).line();
                tiles = vec![];
                rows_m = vec![];
                rows_a = rows_agg(&agg);
                pts = points_agg(&agg);
                chart = bars_agg(&agg, st.metric);
            }
        }

        if !sample_tiles.is_empty() {
            ui.add_space(6.0);
            ui.columns(2, |cols| {
                for (col, agent) in cols.iter_mut().zip([Agent::Antigravity, Agent::Claude]) {
                    let matching: Vec<&(String, Tile)> = sample_tiles
                        .iter()
                        .filter(|(_, t)| t.agent == agent)
                        .collect();
                    if matching.is_empty() {
                        agent_subcard_frame(agent, false).show(col, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!("No recent {} sessions found.", agent.label()))
                                    .family(font_bold())
                                    .color(agent_accent(agent)),
                            );
                        });
                    } else {
                        for (label, t) in matching {
                            tile_ui(col, t, Some(label));
                            col.add_space(8.0);
                        }
                    }
                }
            });
        }

        if !tiles.is_empty() {
            ui.columns(tiles.len(), |cols| {
                for (col, t) in cols.iter_mut().zip(&tiles) {
                    tile_ui(col, t, None);
                }
            });
        }
        ui.add_space(8.0);
        section_heading(ui, "Per prompt");
        if st.mode == Mode::AllTesters || st.mode == Mode::Sample {
            ui.label(&caption);
        }
        match st.mode {
            Mode::Mine => table_mine(ui, &rows_m),
            Mode::AllTesters | Mode::Sample => table_agg(ui, &rows_a),
        }
        ui.add_space(8.0);
        section_heading(ui, "Charts");
        ui.label(RichText::new(&caption).small());
        let partial = rows_m.iter().filter(|r| r.is_partial()).count();
        if partial > 0 {
            ui.label(RichText::new(format!("{partial} row(s) not reported (partial): input or output missing, so no total and left out of the totals.")).small().weak());
        }
        charts_2d(ui, &pts, settings);
        ui.add_space(8.0);
        section_heading(ui, "3D graph");
        ui.label(RichText::new(&caption).small());
        ui.horizontal(|ui| {
            for m in [Metric::Total, Metric::Output, Metric::ContextUsed] {
                if segmented_tab(ui, st.metric == m, m.label()).clicked() {
                    st.metric = m;
                }
            }
            ui.label(RichText::new("drag = rotate, scroll = zoom, hover = numbers").small().weak());
            if styled_button(ui, "Reset view", ButtonTone::Secondary).clicked() {
                st.camera = Camera::default();
            }
        });
        let tips = &chart.tips;
        plot3d_widget(ui, &mut st.camera, &chart.bars, |id| tips.get(&id).cloned().unwrap_or_default());
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in legend(st.mode, st.metric) {
                ui.label(RichText::new("■").color(kind_color(kind)));
                ui.label(name);
                ui.add_space(8.0);
            }
        });
    });
}
