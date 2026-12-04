//! Dual-theme palette (Warm Paper & OLED Dark), typography, and reusable styled UI primitives.

use crate::core::model::Agent;
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, RichText, Stroke};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    WarmPaper,
    OledDark,
}

static IS_DARK: AtomicBool = AtomicBool::new(false);

pub fn is_dark() -> bool {
    IS_DARK.load(Ordering::Relaxed)
}

pub fn current_mode() -> ThemeMode {
    if is_dark() {
        ThemeMode::OledDark
    } else {
        ThemeMode::WarmPaper
    }
}

// ── Cream / Paper Palette ───────────────────────────────────────────────────
pub const CREAM_BG: Color32 = Color32::from_rgb(246, 242, 233); // #F6F2E9 warm paper canvas
pub const SIDEBAR_BG: Color32 = Color32::from_rgb(239, 233, 221); // #EFE9DD warm sand sidebar
pub const PAPER_SURFACE: Color32 = Color32::from_rgb(253, 250, 244); // #FDFAF4 crisp card surface
pub const PAPER_ALT: Color32 = Color32::from_rgb(241, 236, 225); // #F1ECE1 subtle zebra / code well
pub const STONE_BORDER: Color32 = Color32::from_rgb(214, 205, 190); // #D6CDBE soft stone border
pub const STONE_BORDER_STRONG: Color32 = Color32::from_rgb(184, 173, 156);

pub const WARM_INK: Color32 = Color32::from_rgb(36, 32, 26); // #24201A high-contrast espresso ink
pub const MUTED_INK: Color32 = Color32::from_rgb(108, 99, 86); // #6C6356 secondary label

// ── Agent & Semantic Accents ────────────────────────────────────────────────
pub const ACCENT_AG: Color32 = Color32::from_rgb(44, 95, 168); // #2C5FA8 Antigravity cobalt
pub const ACCENT_AG_SOFT: Color32 = Color32::from_rgb(220, 233, 252); // #DCE9FC Antigravity soft tint
pub const ACCENT_AG_SURFACE: Color32 = Color32::from_rgb(238, 244, 253); // #EEF4FD Antigravity panel surface
pub const ACCENT_AG_BORDER: Color32 = Color32::from_rgb(142, 177, 226); // #8EB1E2 Antigravity border

pub const ACCENT_CLAUDE: Color32 = Color32::from_rgb(198, 93, 59); // #C65D3B Claude terracotta
pub const ACCENT_CLAUDE_SOFT: Color32 = Color32::from_rgb(249, 229, 221); // #F9E5DD Claude soft tint
pub const ACCENT_CLAUDE_SURFACE: Color32 = Color32::from_rgb(253, 242, 237); // #FDF2ED Claude panel surface
pub const ACCENT_CLAUDE_BORDER: Color32 = Color32::from_rgb(224, 159, 136); // #E09F88 Claude border

pub const STATUS_OK: Color32 = Color32::from_rgb(38, 128, 78);
pub const STATUS_OK_BG: Color32 = Color32::from_rgb(225, 244, 232);
pub const STATUS_WARN: Color32 = Color32::from_rgb(168, 102, 12);
pub const STATUS_WARN_BG: Color32 = Color32::from_rgb(253, 241, 214);
pub const STATUS_ERR: Color32 = Color32::from_rgb(180, 48, 48);
pub const STATUS_ERR_BG: Color32 = Color32::from_rgb(250, 226, 226);

pub const BANNER_BG: Color32 = Color32::from_rgb(250, 236, 198);
pub const BANNER_BORDER: Color32 = Color32::from_rgb(218, 184, 104);

pub const WARM_SHADOW: egui::Shadow = egui::Shadow {
    offset: [0, 3],
    blur: 12,
    spread: 0,
    color: Color32::from_black_alpha(20),
};

pub const SUBTLE_SHADOW: egui::Shadow = egui::Shadow {
    offset: [0, 2],
    blur: 6,
    spread: 0,
    color: Color32::from_black_alpha(14),
};

pub const POPUP_SHADOW: egui::Shadow = egui::Shadow {
    offset: [0, 5],
    blur: 16,
    spread: 0,
    color: Color32::from_black_alpha(26),
};

pub fn cream_bg() -> Color32 {
    if is_dark() { Color32::from_rgb(15, 23, 42) } else { CREAM_BG }
}
pub fn sidebar_bg() -> Color32 {
    if is_dark() { Color32::from_rgb(22, 31, 51) } else { SIDEBAR_BG }
}
pub fn paper_surface() -> Color32 {
    if is_dark() { Color32::from_rgb(27, 35, 54) } else { PAPER_SURFACE }
}
pub fn paper_alt() -> Color32 {
    if is_dark() { Color32::from_rgb(36, 46, 68) } else { PAPER_ALT }
}
pub fn stone_border() -> Color32 {
    if is_dark() { Color32::from_rgb(51, 65, 85) } else { STONE_BORDER }
}
pub fn stone_border_strong() -> Color32 {
    if is_dark() { Color32::from_rgb(71, 85, 105) } else { STONE_BORDER_STRONG }
}
pub fn warm_ink() -> Color32 {
    if is_dark() { Color32::from_rgb(248, 250, 252) } else { WARM_INK }
}
pub fn muted_ink() -> Color32 {
    if is_dark() { Color32::from_rgb(148, 163, 184) } else { MUTED_INK }
}
pub fn banner_bg() -> Color32 {
    if is_dark() { Color32::from_rgb(48, 39, 20) } else { BANNER_BG }
}
pub fn banner_border() -> Color32 {
    if is_dark() { Color32::from_rgb(161, 118, 34) } else { BANNER_BORDER }
}
pub fn accent_ag() -> Color32 {
    if is_dark() { Color32::from_rgb(96, 165, 250) } else { ACCENT_AG }
}
pub fn accent_ag_soft() -> Color32 {
    if is_dark() { Color32::from_rgb(30, 58, 105) } else { ACCENT_AG_SOFT }
}
pub fn accent_ag_surface() -> Color32 {
    if is_dark() { Color32::from_rgb(22, 38, 68) } else { ACCENT_AG_SURFACE }
}
pub fn accent_ag_border() -> Color32 {
    if is_dark() { Color32::from_rgb(59, 130, 246) } else { ACCENT_AG_BORDER }
}
pub fn accent_claude() -> Color32 {
    if is_dark() { Color32::from_rgb(251, 146, 60) } else { ACCENT_CLAUDE }
}
pub fn accent_claude_soft() -> Color32 {
    if is_dark() { Color32::from_rgb(92, 42, 22) } else { ACCENT_CLAUDE_SOFT }
}
pub fn accent_claude_surface() -> Color32 {
    if is_dark() { Color32::from_rgb(54, 29, 24) } else { ACCENT_CLAUDE_SURFACE }
}
pub fn accent_claude_border() -> Color32 {
    if is_dark() { Color32::from_rgb(234, 88, 12) } else { ACCENT_CLAUDE_BORDER }
}
pub fn status_ok() -> Color32 {
    if is_dark() { Color32::from_rgb(74, 222, 128) } else { STATUS_OK }
}
pub fn status_ok_bg() -> Color32 {
    if is_dark() { Color32::from_rgb(20, 62, 38) } else { STATUS_OK_BG }
}
pub fn status_warn() -> Color32 {
    if is_dark() { Color32::from_rgb(251, 191, 36) } else { STATUS_WARN }
}
pub fn status_warn_bg() -> Color32 {
    if is_dark() { Color32::from_rgb(66, 48, 18) } else { STATUS_WARN_BG }
}
pub fn status_err() -> Color32 {
    if is_dark() { Color32::from_rgb(248, 113, 113) } else { STATUS_ERR }
}
pub fn status_err_bg() -> Color32 {
    if is_dark() { Color32::from_rgb(72, 26, 30) } else { STATUS_ERR_BG }
}

pub fn agent_accent(agent: Agent) -> Color32 {
    match agent {
        Agent::Antigravity => accent_ag(),
        Agent::Claude => accent_claude(),
    }
}

pub fn agent_soft_bg(agent: Agent) -> Color32 {
    match agent {
        Agent::Antigravity => accent_ag_soft(),
        Agent::Claude => accent_claude_soft(),
    }
}

pub fn agent_surface_bg(agent: Agent) -> Color32 {
    match agent {
        Agent::Antigravity => accent_ag_surface(),
        Agent::Claude => accent_claude_surface(),
    }
}

pub fn agent_border_color(agent: Agent) -> Color32 {
    match agent {
        Agent::Antigravity => accent_ag_border(),
        Agent::Claude => accent_claude_border(),
    }
}

// ── Typography (Noto Sans with real SemiBold / Bold / ExtraBold weights) ────

pub fn font_semibold() -> FontFamily {
    FontFamily::Name("SemiBold".into())
}

pub fn font_bold() -> FontFamily {
    FontFamily::Name("Bold".into())
}

pub fn font_extrabold() -> FontFamily {
    FontFamily::Name("ExtraBold".into())
}

pub fn bold_text(text: impl Into<String>) -> RichText {
    RichText::new(text).family(font_bold()).color(warm_ink())
}

pub fn extrabold_text(text: impl Into<String>) -> RichText {
    RichText::new(text).family(font_extrabold()).color(warm_ink())
}

pub fn semibold_text(text: impl Into<String>) -> RichText {
    RichText::new(text).family(font_semibold()).color(warm_ink())
}

fn load_font_bytes(candidates: &[&str]) -> Option<Vec<u8>> {
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}

fn build_font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let regular_name = load_font_bytes(&[
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ])
    .map(|bytes| {
        fonts
            .font_data
            .insert("ui_regular".into(), Arc::new(FontData::from_owned(bytes)));
        "ui_regular".to_owned()
    });

    let semibold_name = load_font_bytes(&[
        "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Medium.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ])
    .map(|bytes| {
        fonts
            .font_data
            .insert("ui_semibold".into(), Arc::new(FontData::from_owned(bytes)));
        "ui_semibold".to_owned()
    });

    let bold_name = load_font_bytes(&[
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ])
    .map(|bytes| {
        fonts
            .font_data
            .insert("ui_bold".into(), Arc::new(FontData::from_owned(bytes)));
        "ui_bold".to_owned()
    });

    let extrabold_name = load_font_bytes(&[
        "/usr/share/fonts/truetype/noto/NotoSans-ExtraBold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Black.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ])
    .map(|bytes| {
        fonts
            .font_data
            .insert("ui_extrabold".into(), Arc::new(FontData::from_owned(bytes)));
        "ui_extrabold".to_owned()
    });

    let mono_name = load_font_bytes(&[
        "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ])
    .map(|bytes| {
        fonts
            .font_data
            .insert("ui_mono".into(), Arc::new(FontData::from_owned(bytes)));
        "ui_mono".to_owned()
    });

    let mut prop_list = Vec::new();
    if let Some(n) = &regular_name {
        prop_list.push(n.clone());
    }
    prop_list.extend(default_prop.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, prop_list);

    let mut mono_list = Vec::new();
    if let Some(n) = &mono_name {
        mono_list.push(n.clone());
    }
    mono_list.extend(default_mono.iter().cloned());
    fonts.families.insert(FontFamily::Monospace, mono_list);

    let make_weight_list = |primary: Option<String>, fallback: Option<&String>| {
        let mut list = Vec::new();
        if let Some(p) = primary {
            list.push(p);
        } else if let Some(fb) = fallback {
            list.push(fb.clone());
        }
        list.extend(default_prop.iter().cloned());
        list
    };

    fonts.families.insert(
        font_semibold(),
        make_weight_list(semibold_name, regular_name.as_ref()),
    );
    fonts.families.insert(
        font_bold(),
        make_weight_list(bold_name.clone(), regular_name.as_ref()),
    );
    fonts.families.insert(
        font_extrabold(),
        make_weight_list(extrabold_name, bold_name.as_ref().or(regular_name.as_ref())),
    );

    fonts
}

static FONT_DEFS: OnceLock<FontDefinitions> = OnceLock::new();

/// Apply the Warm Paper or OLED Dark theme visuals and typography to the egui context.
pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let dark = mode == ThemeMode::OledDark;
    IS_DARK.store(dark, Ordering::Relaxed);

    let font_defs = FONT_DEFS.get_or_init(build_font_definitions);
    ctx.set_fonts(font_defs.clone());

    let mut visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.dark_mode = dark;
    visuals.panel_fill = cream_bg();
    visuals.window_fill = paper_surface();
    visuals.extreme_bg_color = paper_alt();
    visuals.faint_bg_color = if dark {
        Color32::from_rgb(24, 34, 56)
    } else {
        Color32::from_rgb(248, 244, 236)
    };
    visuals.override_text_color = Some(warm_ink());
    visuals.warn_fg_color = status_warn();
    visuals.error_fg_color = status_err();

    visuals.window_stroke = Stroke::new(1.0, stone_border());
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.window_shadow = POPUP_SHADOW;
    visuals.popup_shadow = POPUP_SHADOW;

    visuals.selection.bg_fill = if dark {
        Color32::from_rgb(37, 58, 99)
    } else {
        Color32::from_rgb(224, 214, 196)
    };
    visuals.selection.stroke = Stroke::new(1.0, accent_ag());

    let r_sm = CornerRadius::same(9);
    visuals.widgets.noninteractive.bg_fill = paper_surface();
    visuals.widgets.noninteractive.weak_bg_fill = cream_bg();
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, stone_border());
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, warm_ink());
    visuals.widgets.noninteractive.corner_radius = r_sm;

    visuals.widgets.inactive.bg_fill = paper_surface();
    visuals.widgets.inactive.weak_bg_fill = paper_alt();
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, stone_border());
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, warm_ink());
    visuals.widgets.inactive.corner_radius = r_sm;

    visuals.widgets.hovered.bg_fill = if dark {
        Color32::from_rgb(44, 56, 82)
    } else {
        Color32::from_rgb(243, 237, 224)
    };
    visuals.widgets.hovered.weak_bg_fill = if dark {
        Color32::from_rgb(51, 65, 94)
    } else {
        Color32::from_rgb(236, 228, 213)
    };
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, stone_border_strong());
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, warm_ink());
    visuals.widgets.hovered.corner_radius = r_sm;

    visuals.widgets.active.bg_fill = if dark {
        Color32::from_rgb(56, 71, 102)
    } else {
        Color32::from_rgb(232, 223, 206)
    };
    visuals.widgets.active.weak_bg_fill = if dark {
        Color32::from_rgb(48, 62, 90)
    } else {
        Color32::from_rgb(226, 216, 198)
    };
    visuals.widgets.active.bg_stroke = Stroke::new(1.2, accent_ag());
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, warm_ink());
    visuals.widgets.active.corner_radius = r_sm;

    visuals.widgets.open.bg_fill = paper_alt();
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, stone_border_strong());
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, warm_ink());
    visuals.widgets.open.corner_radius = r_sm;

    let egui_theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(egui_theme);
    ctx.set_visuals_of(egui_theme, visuals);

    ctx.style_mut_of(egui_theme, |style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.indent = 16.0;
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::proportional(13.0),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::proportional(15.0),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(14.5, font_semibold()),
        );
        style.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::monospace(14.0),
        );
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(22.0, font_extrabold()),
        );
    });
}

/// Apply the Cream / Paper visuals and typography to the egui context.
pub fn apply_cream_theme(ctx: &egui::Context) {
    apply_theme(ctx, ThemeMode::WarmPaper);
}

/// Standard paper card frame with soft stone border and warm depth shadow.
pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(paper_surface())
        .stroke(Stroke::new(1.0, stone_border()))
        .corner_radius(CornerRadius::same(14))
        .shadow(WARM_SHADOW)
        .inner_margin(Margin::same(16))
}

/// Agent-themed card frame colored in Antigravity cobalt or Claude terracotta.
pub fn agent_card_frame(agent: Agent) -> egui::Frame {
    egui::Frame::new()
        .fill(agent_surface_bg(agent))
        .stroke(Stroke::new(1.5, agent_border_color(agent)))
        .corner_radius(CornerRadius::same(14))
        .shadow(WARM_SHADOW)
        .inner_margin(Margin::same(16))
}

/// Tinted header banner inside an Antigravity or Claude Code card.
pub fn agent_header_frame(agent: Agent) -> egui::Frame {
    egui::Frame::new()
        .fill(agent_soft_bg(agent))
        .stroke(Stroke::new(1.0, agent_accent(agent).gamma_multiply(0.30)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
}

/// Compact nested surface frame for session items or inner panels.
pub fn subcard_frame(selected: bool, accent: Color32) -> egui::Frame {
    let selected_bg = if is_dark() {
        Color32::from_rgb(38, 49, 74)
    } else {
        Color32::from_rgb(245, 241, 232)
    };
    let (fill, stroke, shadow) = if selected {
        (selected_bg, Stroke::new(1.6, accent), WARM_SHADOW)
    } else {
        (paper_surface(), Stroke::new(1.0, stone_border()), SUBTLE_SHADOW)
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(11))
        .shadow(shadow)
        .inner_margin(Margin::symmetric(12, 9))
}

/// Agent-colored nested surface frame for session cards inside agent panels.
pub fn agent_subcard_frame(agent: Agent, selected: bool) -> egui::Frame {
    let accent = agent_accent(agent);
    let (fill, stroke, shadow) = if selected {
        (agent_soft_bg(agent), Stroke::new(1.8, accent), WARM_SHADOW)
    } else {
        (paper_surface(), Stroke::new(1.0, agent_border_color(agent).gamma_multiply(0.75)), SUBTLE_SHADOW)
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(11))
        .shadow(shadow)
        .inner_margin(Margin::symmetric(12, 9))
}

/// Recessed paper well frame for code blocks, empty states, and summary strips.
pub fn well_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(paper_alt())
        .stroke(Stroke::new(0.8, stone_border()))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
}

/// Verification / status pill badge.
pub fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(0.9, fg.gamma_multiply(0.40)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().family(font_bold()).color(fg));
        });
}

/// Prominent page-level header with ExtraBold title, accent rule, and optional subtitle.
pub fn page_heading(ui: &mut egui::Ui, title: &str, subtitle: Option<&str>) {
    ui.vertical(|ui| {
        ui.label(RichText::new(title).size(24.0).family(font_extrabold()).color(warm_ink()));
        if let Some(sub) = subtitle {
            ui.add_space(2.0);
            ui.label(RichText::new(sub).size(14.5).color(muted_ink()));
        }
    });
}

/// Designed section heading with a colored left accent bar and ExtraBold typography.
pub fn section_heading(ui: &mut egui::Ui, text: &str) {
    section_heading_accent(ui, text, accent_ag());
}

/// Designed section heading with a custom accent bar color.
pub fn section_heading_accent(ui: &mut egui::Ui, text: &str, accent: Color32) {
    ui.horizontal(|ui| {
        let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(4.5, 20.0), egui::Sense::hover());
        ui.painter().rect_filled(bar_rect, CornerRadius::same(3), accent);
        ui.add_space(2.0);
        ui.label(RichText::new(text).size(18.5).family(font_extrabold()).color(warm_ink()));
    });
}

/// Styled compact subheading with an accent dot and Bold typography.
pub fn section_subheading(ui: &mut egui::Ui, text: &str, accent: Color32) {
    ui.horizontal(|ui| {
        let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 14.0), egui::Sense::hover());
        ui.painter().circle_filled(dot_rect.center(), 3.5, accent);
        ui.label(RichText::new(text).size(15.5).family(font_bold()).color(warm_ink()));
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonTone {
    /// Antigravity cobalt primary action.
    Primary,
    /// Claude terracotta accent action.
    WarmAccent,
    /// Soft cobalt tint for secondary blue actions.
    SoftBlue,
    /// Soft terracotta tint for secondary warm actions.
    SoftWarm,
    /// Warm sand / oatmeal neutral button.
    Secondary,
    /// Soft emerald confirmation / success button.
    Success,
    /// Soft crimson destructive / remove button.
    Danger,
}

impl ButtonTone {
    fn colors(self) -> (Color32, Color32, Color32) {
        // (fill, text_color, stroke_color)
        let sec_bg = if is_dark() {
            Color32::from_rgb(44, 56, 82)
        } else {
            Color32::from_rgb(233, 225, 210)
        };
        match self {
            ButtonTone::Primary => (accent_ag(), if is_dark() { Color32::from_rgb(15, 23, 42) } else { Color32::WHITE }, accent_ag()),
            ButtonTone::WarmAccent => (accent_claude(), if is_dark() { Color32::from_rgb(15, 23, 42) } else { Color32::WHITE }, accent_claude()),
            ButtonTone::SoftBlue => (accent_ag_soft(), accent_ag(), accent_ag().gamma_multiply(0.45)),
            ButtonTone::SoftWarm => (accent_claude_soft(), accent_claude(), accent_claude().gamma_multiply(0.45)),
            ButtonTone::Secondary => (sec_bg, warm_ink(), stone_border_strong()),
            ButtonTone::Success => (status_ok_bg(), status_ok(), status_ok().gamma_multiply(0.45)),
            ButtonTone::Danger => (status_err_bg(), status_err(), status_err().gamma_multiply(0.45)),
        }
    }
}

pub fn styled_button(ui: &mut egui::Ui, text: &str, tone: ButtonTone) -> egui::Response {
    styled_button_enabled(ui, true, text, tone)
}

pub fn styled_button_enabled(
    ui: &mut egui::Ui,
    enabled: bool,
    text: &str,
    tone: ButtonTone,
) -> egui::Response {
    let (fill, fg, stroke) = tone.colors();
    let btn = egui::Button::new(RichText::new(text).family(font_bold()).color(fg))
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke))
        .corner_radius(CornerRadius::same(9));
    ui.add_enabled(enabled, btn)
}

pub fn styled_small_button(ui: &mut egui::Ui, text: &str, tone: ButtonTone) -> egui::Response {
    let (fill, fg, stroke) = tone.colors();
    let btn = egui::Button::new(RichText::new(text).small().family(font_bold()).color(fg))
        .fill(fill)
        .stroke(Stroke::new(1.0, stroke))
        .corner_radius(CornerRadius::same(8))
        .min_size(egui::vec2(0.0, 24.0));
    ui.add(btn)
}

pub fn segmented_tab(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    let (fill, fg, stroke) = if selected {
        (accent_ag_soft(), accent_ag(), Stroke::new(1.5, accent_ag()))
    } else {
        (paper_alt(), muted_ink(), Stroke::new(1.0, stone_border()))
    };
    let family = if selected { font_bold() } else { font_semibold() };
    let btn = egui::Button::new(RichText::new(label).family(family).color(fg))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(10));
    ui.add(btn)
}
