//! App shell: collapsible left-hand sidebar navigation, cream theme, and main viewport.

pub mod analytics_data;
pub mod analytics_tab;
pub mod branding;
pub mod dashboard_tab;
pub mod dual_workspace;
pub mod howto_tab;
pub mod plot3d_widget;
pub mod prompts_tab;
pub mod runs_logic;
pub mod runs_tab;
pub mod settings_data;
pub mod settings_window;
pub mod theme;

use crate::core::model::Comparison;
use crate::core::prompts::{self, PromptSet};
use crate::core::store::{claude_context_window_from_catalog, Settings, Store};
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

pub const BANNER: &str = "Run Antigravity on \"Gemini 4 Neon / Hydrogen / Carbon\" and Claude Code on \"Opus 5.5 / Sonnet 5.5 / Haiku 5.5\". Use the desktop IDE / VS Code / CLI, not the web apps.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Runs,
    Analytics,
    Prompts,
    HowTo,
    Settings,
}

impl Tab {
    fn nav_items() -> &'static [(Tab, &'static str, &'static str)] {
        &[
            (Tab::Dashboard, "⊞", "Dashboard"),
            (Tab::Runs, "⇄", "Runs / Sessions"),
            (Tab::Analytics, "◔", "Analytics"),
            (Tab::Prompts, "☰", "Prompts"),
            (Tab::HowTo, "?", "How-To"),
            (Tab::Settings, "⚙", "Settings"),
        ]
    }
}

pub struct App {
    pub tab: Tab,
    pub sidebar_collapsed: bool,
    pub store: Store,
    pub settings: Settings,
    pub sets: Vec<PromptSet>,
    pub comparisons: Vec<Comparison>,
    pub selected: Option<usize>,
    pub runs_state: runs_tab::RunsState,
    pub analytics_state: analytics_tab::AnalyticsState,
    /// Held for the app's lifetime so clipboard ownership survives (X11/Wayland).
    pub clipboard: Option<arboard::Clipboard>,
    /// Current UI scale factor (adjustable via sidebar or Ctrl+Plus/Minus/0).
    pub ui_scale: f32,
    /// Applied once on the first frame so the cream theme is active even in test harnesses.
    theme_applied: bool,
    /// Saved comparison files that could not be loaded (shown on the Runs tab).
    pub load_errors: Vec<String>,
    pub settings_state: settings_window::SettingsState,
}

impl App {
    pub fn new() -> App {
        let store = Store::new(Store::default_base());
        let had_settings = store.base.join("settings.json").exists();
        let mut settings = store.load_settings();
        if !had_settings {
            // Session-only default from Claude Code's local catalog; not saved.
            if let Some(w) = dirs::home_dir()
                .and_then(|h| claude_context_window_from_catalog(&h))
            {
                settings.claude_context_window = w;
            }
        }
        let (comparisons, load_errors) = store.load_all();
        App {
            tab: match std::env::var("AGENTCOMPGUI_TAB").as_deref() {
                Ok("runs") => Tab::Runs,
                Ok("analytics") => Tab::Analytics,
                Ok("prompts") => Tab::Prompts,
                Ok("howto") => Tab::HowTo,
                Ok("settings") => Tab::Settings,
                _ => Tab::Dashboard,
            },
            sidebar_collapsed: false,
            store,
            settings,
            sets: prompts::load_builtin(),
            comparisons,
            selected: None,
            runs_state: Default::default(),
            analytics_state: Default::default(),
            clipboard: None,
            ui_scale: std::env::var("AGENTCOMPGUI_ZOOM")
                .ok()
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|z| (0.5..=3.0).contains(z))
                .unwrap_or(1.0),
            theme_applied: false,
            load_errors,
            settings_state: Default::default(),
        }
    }
}

impl Default for App {
    fn default() -> Self {
        App::new()
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.theme_applied {
            let mode = if self.settings.dark_mode {
                theme::ThemeMode::OledDark
            } else {
                theme::ThemeMode::WarmPaper
            };
            theme::apply_theme(ui.ctx(), mode);
            ui.ctx().set_zoom_factor(self.ui_scale);
            self.theme_applied = true;
        }
        // Keyboard zoom shortcuts: Ctrl+= / Ctrl+- / Ctrl+0
        let (zoom_in, zoom_out, zoom_reset) = ui.input(|i| {
            let ctrl = i.modifiers.command || i.modifiers.ctrl;
            (
                ctrl && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)),
                ctrl && i.key_pressed(egui::Key::Minus),
                ctrl && i.key_pressed(egui::Key::Num0),
            )
        });
        if zoom_in {
            self.ui_scale = (self.ui_scale + 0.1).min(2.0);
            ui.ctx().set_zoom_factor(self.ui_scale);
        } else if zoom_out {
            self.ui_scale = (self.ui_scale - 0.1).max(0.8);
            ui.ctx().set_zoom_factor(self.ui_scale);
        } else if zoom_reset {
            self.ui_scale = 1.0;
            ui.ctx().set_zoom_factor(self.ui_scale);
        }

        let sidebar_width = if self.sidebar_collapsed { 68.0 } else { 264.0 };
        let sidebar_frame = egui::Frame::new()
            .fill(theme::sidebar_bg())
            .stroke(Stroke::new(1.0, theme::stone_border()))
            .shadow(egui::Shadow {
                offset: [2, 0],
                blur: 10,
                spread: 0,
                color: egui::Color32::from_rgba_unmultiplied(36, 32, 26, 16),
            })
            .inner_margin(Margin::symmetric(12, 12));

        egui::Panel::left("nav_sidebar")
            .resizable(false)
            .exact_size(sidebar_width)
            .frame(sidebar_frame)
            .show(ui, |ui| {
                // Brand header + collapse toggle
                ui.horizontal(|ui| {
                    branding::hybrid_logo_widget(ui, 32.0);
                    if !self.sidebar_collapsed {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("AgentComp")
                                    .family(theme::font_extrabold())
                                    .size(16.0)
                                    .color(theme::warm_ink()),
                            );
                            ui.label(
                                RichText::new("Dual-Agent Starter")
                                    .small()
                                    .family(theme::font_semibold())
                                    .color(theme::muted_ink()),
                            );
                        });
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let icon = if self.sidebar_collapsed { "»" } else { "«" };
                        let tip = if self.sidebar_collapsed { "Expand sidebar" } else { "Collapse sidebar" };
                        if theme::styled_small_button(ui, icon, theme::ButtonTone::Secondary)
                            .on_hover_text(tip)
                            .clicked()
                        {
                            self.sidebar_collapsed = !self.sidebar_collapsed;
                        }
                    });
                });

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                // Navigation items
                for &(tab, icon, label) in Tab::nav_items() {
                    let active = self.tab == tab;
                    let (fill, stroke, shadow, text_col) = if active {
                        (
                            theme::paper_surface(),
                            Stroke::new(1.3, theme::accent_ag()),
                            theme::SUBTLE_SHADOW,
                            theme::warm_ink(),
                        )
                    } else {
                        (
                            egui::Color32::TRANSPARENT,
                            Stroke::NONE,
                            egui::Shadow::NONE,
                            theme::muted_ink(),
                        )
                    };

                    let btn_frame = egui::Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .shadow(shadow)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(10, 8));

                    let resp = btn_frame
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(icon)
                                        .size(15.0)
                                        .family(theme::font_bold())
                                        .color(if active { theme::accent_ag() } else { text_col }),
                                );
                                if !self.sidebar_collapsed {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(label)
                                            .size(14.0)
                                            .family(if active { theme::font_bold() } else { theme::font_semibold() })
                                            .color(text_col),
                                    );
                                }
                            });
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_text(label);

                    if resp.clicked() {
                        if tab == Tab::Settings && self.tab != Tab::Settings {
                            settings_window::open(self);
                        }
                        self.tab = tab;
                    }
                    ui.add_space(4.0);
                }

                // Bottom model-requirement reminder card, UI scale pill, and theme toggle
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    if self.sidebar_collapsed {
                        ui.label(RichText::new("⚠").size(16.0).color(theme::status_warn()))
                            .on_hover_text(BANNER);
                        ui.add_space(6.0);
                        let theme_icon = if self.settings.dark_mode { "☀" } else { "☾" };
                        let theme_tip = if self.settings.dark_mode {
                            "Switch to Warm Paper theme"
                        } else {
                            "Switch to OLED Dark theme"
                        };
                        if theme::styled_small_button(ui, theme_icon, theme::ButtonTone::Secondary)
                            .on_hover_text(theme_tip)
                            .clicked()
                        {
                            self.settings.dark_mode = !self.settings.dark_mode;
                            let mode = if self.settings.dark_mode {
                                theme::ThemeMode::OledDark
                            } else {
                                theme::ThemeMode::WarmPaper
                            };
                            theme::apply_theme(ui.ctx(), mode);
                            let _ = self.store.save_settings(&self.settings);
                        }
                    } else {
                        // Content-hugging Accepted Models box (never stretches vertically)
                        egui::Frame::new()
                            .fill(theme::banner_bg())
                            .stroke(Stroke::new(1.0, theme::banner_border()))
                            .corner_radius(CornerRadius::same(10))
                            .shadow(theme::SUBTLE_SHADOW)
                            .inner_margin(Margin::symmetric(11, 9))
                            .show(ui, |ui| {
                                ui.set_max_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(
                                    RichText::new("Accepted Models")
                                        .size(12.5)
                                        .family(theme::font_bold())
                                        .color(theme::warm_ink()),
                                );
                                for (agent_name, color, models) in [
                                    ("Antigravity:", theme::accent_ag(), " Gemini 4 Neon / Hydrogen / Carbon"),
                                    ("Claude Code:", theme::accent_claude(), " Opus 5.5 / Sonnet 5.5 / Haiku 5.5"),
                                ] {
                                    let mut job = egui::text::LayoutJob::default();
                                    job.append(
                                        "• ",
                                        0.0,
                                        egui::TextFormat {
                                            font_id: egui::FontId::proportional(12.0),
                                            color: theme::warm_ink(),
                                            ..Default::default()
                                        },
                                    );
                                    job.append(
                                        agent_name,
                                        0.0,
                                        egui::TextFormat {
                                            font_id: egui::FontId::new(12.0, theme::font_bold()),
                                            color,
                                            ..Default::default()
                                        },
                                    );
                                    job.append(
                                        models,
                                        0.0,
                                        egui::TextFormat {
                                            font_id: egui::FontId::proportional(12.0),
                                            color: theme::warm_ink(),
                                            ..Default::default()
                                        },
                                    );
                                    ui.add(egui::Label::new(job).wrap());
                                }
                            });

                        ui.add_space(6.0);

                        // Clean segmented UI Scale control
                        egui::Frame::new()
                            .fill(theme::paper_surface())
                            .stroke(Stroke::new(1.0, theme::stone_border()))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("UI Scale")
                                            .size(12.5)
                                            .family(theme::font_bold())
                                            .color(theme::muted_ink()),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        if theme::styled_small_button(ui, "+", theme::ButtonTone::Secondary)
                                            .on_hover_text("Zoom in (Ctrl +)")
                                            .clicked()
                                        {
                                            self.ui_scale = (self.ui_scale + 0.1).min(2.0);
                                            ui.ctx().set_zoom_factor(self.ui_scale);
                                        }
                                        if theme::styled_small_button(
                                            ui,
                                            &format!("{}%", (self.ui_scale * 100.0).round() as i32),
                                            theme::ButtonTone::SoftBlue,
                                        )
                                        .on_hover_text("Reset zoom (Ctrl 0)")
                                        .clicked()
                                        {
                                            self.ui_scale = 1.0;
                                            ui.ctx().set_zoom_factor(self.ui_scale);
                                        }
                                        if theme::styled_small_button(ui, "−", theme::ButtonTone::Secondary)
                                            .on_hover_text("Zoom out (Ctrl -)")
                                            .clicked()
                                        {
                                            self.ui_scale = (self.ui_scale - 0.1).max(0.8);
                                            ui.ctx().set_zoom_factor(self.ui_scale);
                                        }
                                    });
                                });
                            });

                        ui.add_space(6.0);

                        // Theme toggle row (Warm Paper <-> OLED Dark)
                        egui::Frame::new()
                            .fill(theme::paper_surface())
                            .stroke(Stroke::new(1.0, theme::stone_border()))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Theme")
                                            .size(12.5)
                                            .family(theme::font_bold())
                                            .color(theme::muted_ink()),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let label = if self.settings.dark_mode { "OLED Dark" } else { "Warm Paper" };
                                        let tone = if self.settings.dark_mode {
                                            theme::ButtonTone::SoftBlue
                                        } else {
                                            theme::ButtonTone::SoftWarm
                                        };
                                        if theme::styled_small_button(ui, label, tone)
                                            .on_hover_text("Toggle between Warm Paper and OLED Dark themes")
                                            .clicked()
                                        {
                                            self.settings.dark_mode = !self.settings.dark_mode;
                                            let mode = if self.settings.dark_mode {
                                                theme::ThemeMode::OledDark
                                            } else {
                                                theme::ThemeMode::WarmPaper
                                            };
                                            theme::apply_theme(ui.ctx(), mode);
                                            let _ = self.store.save_settings(&self.settings);
                                        }
                                    });
                                });
                            });
                    }
                });
            });

        let main_frame = egui::Frame::new()
            .fill(theme::cream_bg())
            .inner_margin(Margin::same(18));

        egui::CentralPanel::default()
            .frame(main_frame)
            .show(ui, |ui| match self.tab {
                Tab::Dashboard => dashboard_tab::show(ui, self),
                Tab::Runs => runs_tab::show(ui, self),
                Tab::Analytics => analytics_tab::show(ui, self),
                Tab::Prompts => prompts_tab::show(ui, self),
                Tab::HowTo => howto_tab::show(ui, self),
                Tab::Settings => settings_window::show_embedded(ui, self),
            });
    }
}
