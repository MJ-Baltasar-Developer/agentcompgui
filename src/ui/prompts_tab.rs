use super::theme::{
    card_frame, page_heading, section_heading, segmented_tab, styled_button, well_frame,
    ButtonTone, status_err, status_ok,
};
use super::App;
use crate::core::prompts::LibPrompt;
use eframe::egui;
use std::time::Duration;

const COPIED_FOR: Duration = Duration::from_secs(2);
const COPY_FAILED: &str = "Copy failed — select the text and copy manually";

#[derive(Clone)]
enum CopyState {
    Copied(String, f64),
    Failed(String),
}

fn copy_to_clipboard(app: &mut App, text: &str) -> bool {
    if app.clipboard.is_none() {
        app.clipboard = arboard::Clipboard::new().ok();
    }
    app.clipboard
        .as_mut()
        .is_some_and(|c| c.set_text(text.to_owned()).is_ok())
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let state_id = egui::Id::unique("prompts_copy_state");
    let mut state: Option<CopyState> = ui.data(|d| d.get_temp(state_id));
    let now = ui.input(|i| i.time);

    // Selected set lives in egui memory so App keeps its specified shape.
    let set_id = egui::Id::unique("prompts_selected_set");
    let mut set_ix: usize = ui.data(|d| d.get_temp(set_id)).unwrap_or(0);
    if set_ix >= app.sets.len() {
        set_ix = 0;
    }

    page_heading(
        ui,
        "Starter Exercises & Prompts",
        Some("Run the same guided exercise in both agents to learn how they differ in context growth, caching, and prompting."),
    );
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for (i, s) in app.sets.iter().enumerate() {
            if segmented_tab(ui, set_ix == i, &s.name).clicked() {
                set_ix = i;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(set_id, set_ix));
    let Some(set) = app.sets.get(set_ix) else {
        ui.label("No prompt sets available.");
        return;
    };
    ui.add_space(4.0);
    ui.label(&set.intro);
    ui.separator();

    let mut copy_request: Option<(String, String)> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for p in &set.prompts {
            let key = format!("{}#{}", set.id, p.no);
            card(ui, p, &key, &state, now, &mut copy_request);
            ui.add_space(8.0);
        }
    });

    if let Some((key, text)) = copy_request {
        state = Some(if copy_to_clipboard(app, &text) {
            CopyState::Copied(key, now)
        } else {
            CopyState::Failed(key)
        });
    }
    if let Some(CopyState::Copied(_, t)) = &state {
        if now - t < COPIED_FOR.as_secs_f64() {
            ui.request_repaint_after(Duration::from_millis(250));
        } else {
            state = None;
        }
    }
    ui.data_mut(|d| match state {
        Some(s) => {
            d.insert_temp(state_id, s);
        }
        None => d.remove::<CopyState>(state_id),
    });
}

fn card(
    ui: &mut egui::Ui,
    p: &LibPrompt,
    key: &str,
    state: &Option<CopyState>,
    now: f64,
    copy_request: &mut Option<(String, String)>,
) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            section_heading(ui, &format!("{}. {}", p.no, p.title));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if styled_button(ui, "Copy", ButtonTone::Primary).clicked() {
                    *copy_request = Some((key.to_owned(), p.text.clone()));
                }
                match state {
                    Some(CopyState::Copied(k, t)) if k == key && now - t < COPIED_FOR.as_secs_f64() => {
                        ui.colored_label(status_ok(), "Copied ✓");
                    }
                    Some(CopyState::Failed(k)) if k == key => {
                        ui.colored_label(status_err(), COPY_FAILED);
                    }
                    _ => {}
                }
            });
        });
        well_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(egui::RichText::new(&p.text).monospace())
                    .selectable(true)
                    .wrap(),
            );
        });
        egui::CollapsingHeader::new("What a good result looks like")
            .id_salt(format!("good-{key}"))
            .show(ui, |ui| {
                for item in &p.good_result {
                    ui.label(format!("☐ {item}"));
                }
            });
    });
}
