use agentcompgui::ui::{branding, theme, App};
use std::sync::Arc;

fn main() -> eframe::Result {
    branding::ensure_linux_desktop_icon();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_app_id("agentcompgui")
            .with_inner_size([1440.0, 920.0])
            .with_min_inner_size([960.0, 640.0])
            .with_maximized(true)
            .with_icon(Arc::new(branding::hybrid_app_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "AgentCompGUI",
        options,
        Box::new(|cc| {
            theme::apply_cream_theme(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
}
