//! The Settings window (spec §5.1): tester name, context windows, extra accepted Google model ids.

use super::settings_data::SettingsDraft;
use super::theme::{
    card_frame, font_bold, page_heading, section_subheading, styled_button, styled_small_button,
    ButtonTone, accent_ag, muted_ink, status_err, status_ok, warm_ink,
};
use super::App;
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct SettingsState {
    /// `Some` while the modal window is open or embedded view is active.
    pub draft: Option<SettingsDraft>,
    pub error: Option<String>,
    pub saved_notice: bool,
}

pub fn open(app: &mut App) {
    app.settings_state.draft = Some(SettingsDraft::from_settings(&app.settings));
    app.settings_state.error = None;
    app.settings_state.saved_notice = false;
}

/// Render Settings directly inside the main viewport when selected in the sidebar.
pub fn show_embedded(ui: &mut egui::Ui, app: &mut App) {
    if app.settings_state.draft.is_none() {
        open(app);
    }
    let App { store, settings, settings_state: st, .. } = app;
    let Some(draft) = st.draft.as_mut() else { return };

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        page_heading(
            ui,
            "Settings",
            Some("Configure tester identity, context window sizes, and accepted Google model IDs."),
        );
        ui.add_space(10.0);

        let mut save = false;
        let mut reset = false;
        card_frame().show(ui, |ui| {
            ui.set_max_width(720.0);
            egui::Grid::new("settings_embedded_grid")
                .num_columns(2)
                .spacing([18.0, 10.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Tester name").family(font_bold()).color(warm_ink()));
                    ui.add(egui::TextEdit::singleline(&mut draft.tester).desired_width(260.0));
                    ui.end_row();

                    ui.label(RichText::new("Claude context window (tokens)").family(font_bold()).color(warm_ink()));
                    ui.add(egui::TextEdit::singleline(&mut draft.claude_context_window).desired_width(140.0));
                    ui.end_row();

                    ui.label(RichText::new("Google context window fallback (tokens)").family(font_bold()).color(warm_ink()));
                    ui.add(egui::TextEdit::singleline(&mut draft.google_context_window_fallback).desired_width(140.0));
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.label(
                RichText::new("The Google fallback is used only when the Antigravity log has no window size.")
                    .small()
                    .color(muted_ink()),
            );

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            section_subheading(ui, "Extra accepted Google model IDs", accent_ag());
            if draft.google_extra_ids.is_empty() {
                ui.label(
                    RichText::new("None. IDs are added when you answer \"Yes, remember it\" to the model question.")
                        .small()
                        .color(muted_ink()),
                );
            } else {
                let mut remove = None;
                for (i, id) in draft.google_extra_ids.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.monospace(id);
                        if styled_small_button(ui, "Remove", ButtonTone::Danger).clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    draft.remove_extra_id(i);
                }
            }

            ui.add_space(8.0);
            ui.label(
                RichText::new("Changes apply to comparisons created after saving.")
                    .small()
                    .color(muted_ink()),
            );
            if let Some(e) = &st.error {
                ui.colored_label(status_err(), e);
            } else if st.saved_notice {
                ui.colored_label(status_ok(), "✓ Settings saved.");
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                save = styled_button(ui, "Save settings", ButtonTone::Primary).clicked();
                reset = styled_button(ui, "Reset unsaved", ButtonTone::Secondary).clicked();
            });
        });

        if reset {
            *draft = SettingsDraft::from_settings(settings);
            st.error = None;
            st.saved_notice = false;
        } else if save {
            match draft.to_settings() {
                Err(e) => {
                    st.error = Some(e);
                    st.saved_notice = false;
                }
                Ok(new) => match store.save_settings(&new) {
                    Err(e) => {
                        st.error = Some(format!("Could not save settings: {e}"));
                        st.saved_notice = false;
                    }
                    Ok(()) => {
                        *settings = new;
                        st.error = None;
                        st.saved_notice = true;
                    }
                },
            }
        }
    });
}

pub fn show(ctx: &egui::Context, app: &mut App) {
    let App { store, settings, settings_state: st, .. } = app;
    let Some(draft) = st.draft.as_mut() else { return };
    let (mut save, mut cancel) = (false, false);
    egui::Window::new("Settings")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            egui::Grid::new("settings_grid").num_columns(2).show(ui, |ui| {
                ui.label("Tester name:");
                ui.add(egui::TextEdit::singleline(&mut draft.tester).desired_width(220.0));
                ui.end_row();
                ui.label("Claude context window (tokens):");
                ui.add(egui::TextEdit::singleline(&mut draft.claude_context_window).desired_width(120.0));
                ui.end_row();
                ui.label("Google context window fallback (tokens):");
                ui.add(egui::TextEdit::singleline(&mut draft.google_context_window_fallback).desired_width(120.0));
                ui.end_row();
            });
            ui.small("The Google fallback is used only when the Antigravity log has no window size.");
            ui.add_space(6.0);
            ui.strong("Extra accepted Google model ids");
            if draft.google_extra_ids.is_empty() {
                ui.label("None. Ids are added when you answer \"Yes, remember it\" to the model question.");
            }
            let mut remove = None;
            for (i, id) in draft.google_extra_ids.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.monospace(id);
                    if styled_small_button(ui, "Remove", ButtonTone::Danger).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                draft.remove_extra_id(i);
            }
            ui.small("Changes apply to comparisons created after saving.");
            if let Some(e) = &st.error {
                ui.colored_label(status_err(), e);
            }
            ui.horizontal(|ui| {
                save = styled_button(ui, "Save", ButtonTone::Primary).clicked();
                cancel = styled_button(ui, "Cancel", ButtonTone::Secondary).clicked();
            });
        });
    if cancel {
        st.draft = None;
        st.error = None;
    } else if save {
        match draft.to_settings() {
            Err(e) => st.error = Some(e),
            Ok(new) => match store.save_settings(&new) {
                Err(e) => st.error = Some(format!("Could not save settings: {e}")),
                Ok(()) => {
                    *settings = new;
                    st.draft = None;
                    st.error = None;
                }
            },
        }
    }
}
