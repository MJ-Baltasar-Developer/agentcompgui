//! Modernized, structured How-To tutorial tab.

use super::branding::agent_logo_widget;
use super::theme::{
    agent_accent, agent_card_frame, agent_header_frame, card_frame, font_bold,
    font_extrabold, font_semibold, page_heading, pill, section_heading, section_heading_accent,
    section_subheading, styled_small_button, well_frame, ButtonTone, accent_ag, accent_ag_soft,
    accent_claude, accent_claude_soft, banner_bg, banner_border, muted_ink, paper_alt,
    paper_surface, status_err, status_err_bg, status_ok, status_ok_bg, status_warn,
    status_warn_bg, stone_border, warm_ink,
};
use super::{App, Tab};
use crate::core::model::Agent;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let mut next_tab: Option<Tab> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // ── Hero Header ──────────────────────────────────────────────────
            ui.horizontal_wrapped(|ui| {
                page_heading(
                    ui,
                    "Dual-Agent Onboarding Guide",
                    Some("For developers who know one agent and are trying the other—cross-agent translation, starter exercises, and context-hygiene tips."),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if styled_small_button(ui, "Open Runs / Sessions →", ButtonTone::SoftWarm).clicked() {
                        next_tab = Some(Tab::Runs);
                    }
                    if styled_small_button(ui, "Open Prompts →", ButtonTone::SoftBlue).clicked() {
                        next_tab = Some(Tab::Prompts);
                    }
                    if styled_small_button(ui, "Skip to Dashboard", ButtonTone::Secondary).clicked() {
                        next_tab = Some(Tab::Dashboard);
                    }
                });
            });
            ui.add_space(10.0);

            // ── 0. Cross-Agent Quick Translation ─────────────────────────────
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_heading(ui, "Cross-Agent Quick Translation");
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    agent_card_frame(Agent::Antigravity).show(&mut cols[0], |ui| {
                        ui.set_width(ui.available_width());
                        section_subheading(ui, "Coming from Claude Code → Antigravity", accent_ag());
                        ui.add_space(4.0);
                        for (from, to) in [
                            ("CLAUDE.md", "Workspace Rules & Skills"),
                            ("/plan", "Planning Artifacts & Step Checklist"),
                            ("/compact (100k–150k)", "Start fresh chat / handoff summary"),
                            ("Explore / test subagents", "Antigravity subagents"),
                        ] {
                            ui.label(RichText::new(format!("• {from}  →  {to}")).small().color(warm_ink()));
                        }
                    });
                    agent_card_frame(Agent::Claude).show(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        section_subheading(ui, "Coming from Antigravity → Claude Code", accent_claude());
                        ui.add_space(4.0);
                        for (from, to) in [
                            ("Skills & Workflows", "CLAUDE.md + Plugins"),
                            ("Artifacts & Previews", "Plan mode (Shift+Tab) + Markdown plans"),
                            ("agy CLI / Antigravity IDE", "claude CLI / VS Code extension"),
                            ("Model selector", "/model & /effort"),
                        ] {
                            ui.label(RichText::new(format!("• {from}  →  {to}")).small().color(warm_ink()));
                        }
                    });
                });
            });
            ui.add_space(10.0);

            // ── 1. Accepted Models ───────────────────────────────────────────
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_heading(ui, "1. Accepted Models");
                ui.add_space(6.0);

                ui.columns(2, |cols| {
                    model_target_card(
                        &mut cols[0],
                        Agent::Antigravity,
                        "Gemini 4 Neon / Hydrogen / Carbon",
                        "Plus any extra Google model IDs configured in Settings.",
                    );
                    model_target_card(
                        &mut cols[1],
                        Agent::Claude,
                        "Claude Opus 5.5 / Sonnet 5.5 / Haiku 5.5",
                        "Use the desktop VS Code extension or Claude Code CLI for local log capture.",
                    );
                });

                ui.add_space(8.0);
                callout_box(
                    ui,
                    paper_alt(),
                    stone_border(),
                    "Note on other models & accounts",
                    "A run on any other model is flagged in the Runs tab, not discarded. Account type (Claude Teams, Google enterprise) does not affect log reading, but it may limit which models you can pick.",
                    warm_ink(),
                );
            });
            ui.add_space(10.0);

            // ── 2. Supported Installs ────────────────────────────────────────
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_heading(ui, "2. Supported Installs");
                ui.add_space(4.0);
                ui.label(
                    RichText::new("The app reads logs that exist only on this computer, so the web apps cannot be measured.")
                        .color(muted_ink()),
                );
                ui.add_space(8.0);

                well_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::Grid::new("howto_installs_grid")
                        .striped(true)
                        .spacing([24.0, 8.0])
                        .show(ui, |ui| {
                            for h in ["Agent", "Install", "Supported"] {
                                ui.label(RichText::new(h).family(font_bold()).color(warm_ink()));
                            }
                            ui.end_row();

                            let rows = [
                                (Some(Agent::Antigravity), "Antigravity", "Desktop IDE (~/.gemini/antigravity)", "Yes", status_ok(), status_ok_bg()),
                                (Some(Agent::Antigravity), "Antigravity", "CLI (~/.gemini/antigravity-cli)", "Yes (best effort)", status_warn(), status_warn_bg()),
                                (Some(Agent::Claude), "Claude Code", "VS Code extension", "Yes", status_ok(), status_ok_bg()),
                                (Some(Agent::Claude), "Claude Code", "CLI", "Yes", status_ok(), status_ok_bg()),
                                (Some(Agent::Antigravity), "Antigravity", "Web version", "No", status_err(), status_err_bg()),
                                (Some(Agent::Claude), "Claude", "claude.ai in the browser", "No", status_err(), status_err_bg()),
                            ];

                            for (agent, name, install, status, fg, bg) in rows {
                                let name_col = agent.map(agent_accent).unwrap_or(warm_ink());
                                ui.label(RichText::new(name).family(font_bold()).color(name_col));
                                ui.label(RichText::new(install).color(warm_ink()));
                                pill(ui, status, fg, bg);
                                ui.end_row();
                            }
                        });
                });

                ui.add_space(8.0);
                callout_box(
                    ui,
                    accent_ag_soft(),
                    accent_ag().gamma_multiply(0.45),
                    "Recommended pairing for fairness",
                    "Antigravity IDE vs the Claude Code VS Code extension (both editor-based).",
                    accent_ag(),
                );
            });
            ui.add_space(10.0);

            // ── 3. Procedures (Side-by-Side) ─────────────────────────────────
            ui.columns(2, |cols| {
                card_frame().show(&mut cols[0], |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        section_heading_accent(ui, "3A. SlotBook Procedure", accent_ag());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if styled_small_button(ui, "Go to Prompts →", ButtonTone::SoftBlue).clicked() {
                                next_tab = Some(Tab::Prompts);
                            }
                        });
                    });
                    ui.add_space(8.0);

                    tutorial_step(
                        ui, 1, accent_ag(), accent_ag_soft(),
                        "Prepare clean workspaces",
                        "Create a NEW, EMPTY folder for each agent (one for Antigravity, one for Claude Code) and open it in that agent.",
                    );
                    tutorial_step(
                        ui, 2, accent_ag(), accent_ag_soft(),
                        "Start fresh conversations",
                        "Start a NEW conversation in each agent so no prior context leaks into the run.",
                    );
                    tutorial_step(
                        ui, 3, accent_ag(), accent_ag_soft(),
                        "Paste prompts 1 to 7 in order",
                        "On the Prompts tab choose the SlotBook set and paste prompts 1 to 7 in order, the same text into both agents. Use the Copy button on each card.",
                    );
                    tutorial_step(
                        ui, 4, accent_ag(), accent_ag_soft(),
                        "Keep nudges minimal",
                        "Do not add any extra guidance. Short nudges like \"continue\" are fine; the app folds them into the prompt they follow.",
                    );
                    tutorial_step(
                        ui, 5, accent_ag(), accent_ag_soft(),
                        "Import both sessions",
                        "Do the same in both agents, then go to the Runs / Sessions tab to import and compare the sessions.",
                    );
                });

                card_frame().show(&mut cols[1], |ui| {
                    ui.set_width(ui.available_width());
                    section_heading_accent(ui, "3B. Onboarding Starter Procedure", accent_claude());
                    ui.add_space(8.0);

                    tutorial_step(
                        ui, 1, accent_claude(), accent_claude_soft(),
                        "Pick a practice repository",
                        "Use any small repository you know well and make one fresh clone for each agent.",
                    );
                    tutorial_step(
                        ui, 2, accent_claude(), accent_claude_soft(),
                        "Isolate on a throwaway branch",
                        "Step 3 of the set edits files, so work on a throwaway branch in each clone.",
                    );
                    tutorial_step(
                        ui, 3, accent_claude(), accent_claude_soft(),
                        "Paste prompts 1 to 4 in order",
                        "On the Prompts tab choose the Dual-Agent Onboarding Starter set and paste prompts 1 to 4, the same text into both agents.",
                    );

                    ui.add_space(6.0);
                    callout_box(
                        ui,
                        status_err_bg(),
                        status_err().gamma_multiply(0.55),
                        "Safety Rule",
                        "Never push or deploy anything from these practice runs.",
                        status_err(),
                    );
                });
            });
            ui.add_space(10.0);

            // ── 4. Importing a Run ───────────────────────────────────────────
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    section_heading(ui, "4. Importing a Run & Badges");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if styled_small_button(ui, "Open Settings →", ButtonTone::Secondary).clicked() {
                            next_tab = Some(Tab::Settings);
                        }
                        if styled_small_button(ui, "Open Runs / Sessions →", ButtonTone::SoftBlue).clicked() {
                            next_tab = Some(Tab::Runs);
                        }
                    });
                });
                ui.add_space(8.0);

                tutorial_step(
                    ui, 1, accent_ag(), accent_ag_soft(),
                    "Pick sessions in Runs / Sessions",
                    "Open the Runs tab and pick the Antigravity session and the Claude Code session you just ran.",
                );
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(32.0);
                    ui.label(RichText::new("Badge legend:").family(font_bold()).color(warm_ink()));
                    pill(ui, "auto", status_ok(), status_ok_bg());
                    ui.label(RichText::new("Numbers read from local logs").small().color(muted_ink()));
                    ui.add_space(8.0);
                    pill(ui, "pasted", accent_ag(), accent_ag_soft());
                    ui.label(RichText::new("Numbers typed in manually").small().color(muted_ink()));
                });
                ui.add_space(6.0);
                tutorial_step(
                    ui, 2, accent_ag(), accent_ag_soft(),
                    "Fallback if logs are missing",
                    "If the logs are missing or unreadable, use the paste fallback described in Section 5 below.",
                );
                tutorial_step(
                    ui, 3, accent_ag(), accent_ag_soft(),
                    "Configure Settings",
                    "Open Settings in the left sidebar to set your tester name, the context windows, and any extra Google model IDs you accepted (each can be removed there).",
                );
            });
            ui.add_space(10.0);

            // ── 5. Paste Fallback ────────────────────────────────────────────
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_heading_accent(ui, "5. Paste Fallback (UNVERIFIED — Tester to Confirm)", status_warn());
                ui.add_space(6.0);

                callout_box(
                    ui,
                    banner_bg(),
                    banner_border(),
                    "Unverified UI wording",
                    "The screens below could not be driven by the builder, so the exact menu wording is unverified. Tell us what you actually saw.",
                    status_warn(),
                );
                ui.add_space(8.0);

                ui.columns(2, |cols| {
                    agent_card_frame(Agent::Claude).show(&mut cols[0], |ui| {
                        ui.set_width(ui.available_width());
                        agent_header_frame(Agent::Claude).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                agent_logo_widget(ui, Agent::Claude, 22.0);
                                ui.label(
                                    RichText::new("Claude Code (CLI or VS Code panel)")
                                        .size(15.5)
                                        .family(font_extrabold())
                                        .color(accent_claude()),
                                );
                            });
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("After each prompt, run:")
                                .family(font_bold())
                                .color(warm_ink()),
                        );
                        ui.horizontal_wrapped(|ui| {
                            cmd_pill(ui, "/context");
                            ui.label(RichText::new("Note total tokens in use and window size.").small().color(warm_ink()));
                        });
                        ui.horizontal_wrapped(|ui| {
                            cmd_pill(ui, "/cost");
                            cmd_pill(ui, "/usage");
                            ui.label(RichText::new("(if available) Note any token counts shown.").small().color(warm_ink()));
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("⚠ Teams-account behaviour is unverified: if /cost shows only money or \"included in plan\", use only /context and the session totals, and say so in the note. Paste exactly what the screen shows (running totals); do not do arithmetic.")
                                .small()
                                .color(status_warn()),
                        );
                    });

                    agent_card_frame(Agent::Antigravity).show(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        agent_header_frame(Agent::Antigravity).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                agent_logo_widget(ui, Agent::Antigravity, 22.0);
                                ui.label(
                                    RichText::new("Antigravity (IDE & CLI)")
                                        .size(15.5)
                                        .family(font_extrabold())
                                        .color(accent_ag()),
                                );
                            });
                        });
                        ui.add_space(6.0);
                        ui.label(RichText::new("Desktop IDE:").family(font_bold()).color(warm_ink()));
                        ui.label(
                            RichText::new("Look for a usage or context indicator in the conversation view/agent panel (exact menu unverified). If a panel shows input, output and context after a prompt, paste those. If nothing shows tokens, use \"session totals only\" and rely on the auto numbers from the local database.")
                                .small()
                                .color(warm_ink()),
                        );
                        ui.add_space(4.0);
                        ui.label(RichText::new("Antigravity CLI (agy):").family(font_bold()).color(warm_ink()));
                        ui.horizontal_wrapped(|ui| {
                            cmd_pill(ui, "/status");
                            ui.label(
                                RichText::new("Binary contains \"Remaining AI Credits\" and \"Set the reasoning effort\" / \"Effort set to %s\", though exact output was not checked.")
                                    .small()
                                    .color(warm_ink()),
                            );
                        });
                    });
                });

                ui.add_space(8.0);
                well_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    section_subheading(ui, "Rules for Pasted Numbers", accent_ag());
                    ui.add_space(4.0);
                    rule_row(
                        ui,
                        "Running totals vs per-prompt",
                        "Paste exactly what the screen shows after each prompt (running totals). The app subtracts each row from the next and shows a ⚠ if a total goes down. If your screen shows per-prompt values, tick \"these are per-prompt numbers\".",
                    );
                    rule_row(
                        ui,
                        "Model & effort confirmation",
                        "Every pasted number keeps the \"pasted\" badge and says nothing about the model or effort. A pasted run shows two ⚠ until you tick \"I ran this on Medium\" and \"I ran this on Gemini 4 Neon\" (Antigravity) or \"I ran this on Claude Opus 5.5\" (Claude Code) in the Runs tab. Tick them only if true.",
                    );
                    rule_row(
                        ui,
                        "Partial rows",
                        "Fill in both input and output for a row. A row with only one of them has no total: it shows \"not reported (partial)\" and is left out of the totals.",
                    );
                });
            });
        });

    if let Some(tab) = next_tab {
        app.tab = tab;
    }
}

fn model_target_card(ui: &mut egui::Ui, agent: Agent, model: &str, desc: &str) {
    let accent = agent_accent(agent);
    agent_card_frame(agent).show(ui, |ui| {
        ui.set_width(ui.available_width());
        agent_header_frame(agent).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                agent_logo_widget(ui, agent, 26.0);
                ui.label(
                    RichText::new(agent.label())
                        .size(17.0)
                        .family(font_extrabold())
                        .color(accent),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill(ui, model, accent, paper_surface());
                });
            });
        });
        ui.add_space(6.0);
        ui.label(RichText::new(desc).small().color(warm_ink()));
    });
}

fn tutorial_step(
    ui: &mut egui::Ui,
    num: u8,
    accent: Color32,
    soft_bg: Color32,
    title: &str,
    body: &str,
) {
    ui.horizontal_top(|ui| {
        egui::Frame::new()
            .fill(soft_bg)
            .stroke(Stroke::new(1.0, accent.gamma_multiply(0.5)))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!("{num}"))
                        .small()
                        .family(font_extrabold())
                        .color(accent),
                );
            });
        ui.vertical(|ui| {
            ui.label(RichText::new(title).family(font_bold()).color(warm_ink()));
            ui.label(RichText::new(body).small().color(muted_ink()));
        });
    });
    ui.add_space(5.0);
}

fn callout_box(
    ui: &mut egui::Ui,
    bg: Color32,
    border: Color32,
    title: &str,
    body: &str,
    title_color: Color32,
) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{title}:")).family(font_bold()).color(title_color));
                ui.label(RichText::new(body).color(warm_ink()));
            });
        });
}

fn cmd_pill(ui: &mut egui::Ui, cmd: &str) {
    egui::Frame::new()
        .fill(paper_surface())
        .stroke(Stroke::new(1.0, stone_border()))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(cmd).small().monospace().family(font_semibold()).color(warm_ink()));
        });
}

fn rule_row(ui: &mut egui::Ui, title: &str, body: &str) {
    ui.horizontal_top(|ui| {
        ui.label(RichText::new("•").family(font_bold()).color(accent_ag()));
        ui.vertical(|ui| {
            ui.label(RichText::new(title).family(font_bold()).color(warm_ink()));
            ui.label(RichText::new(body).small().color(muted_ink()));
        });
    });
    ui.add_space(3.0);
}
