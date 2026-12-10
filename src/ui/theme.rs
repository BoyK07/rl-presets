//! Palette, fonts and egui style.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Stroke, TextStyle, Vec2};

pub const BG: Color32 = Color32::from_rgb(0x0F, 0x14, 0x20);
pub const PANEL: Color32 = Color32::from_rgb(0x14, 0x1B, 0x28);
pub const CARD: Color32 = Color32::from_rgb(0x1B, 0x24, 0x34);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x21, 0x2C, 0x40);
pub const BORDER: Color32 = Color32::from_rgb(0x2A, 0x35, 0x50);
pub const TEXT: Color32 = Color32::from_rgb(0xE6, 0xEA, 0xF2);
pub const MUTED: Color32 = Color32::from_rgb(0x8A, 0x94, 0xA8);
pub const ACCENT: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x5B, 0x9B, 0xFF);
pub const SUCCESS: Color32 = Color32::from_rgb(0x22, 0xC5, 0x5E);
pub const WARNING: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const DANGER: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
pub const INPUT_BG: Color32 = Color32::from_rgb(0x0B, 0x10, 0x1A);

pub const R_CARD: u8 = 10;
pub const R_CTL: u8 = 8;
pub const PILL: u8 = 255;

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn section_style() -> TextStyle {
    TextStyle::Name("Section".into())
}

/// Semibold text at an explicit size.
pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(semibold()).size(size)
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED)
}

pub fn small_muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED).size(12.0)
}

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("inter".into(), FontData::from_static(include_bytes!("../../assets/fonts/Inter-Regular.ttf")).into());
    fonts.font_data.insert("inter-semibold".into(), FontData::from_static(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")).into());
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".into());
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    // the bundled Inter is subset to Latin text (full Inter has private-use glyphs that shadow Phosphor icons)
    let mut semi: Vec<String> = fonts.families[&FontFamily::Proportional].clone();
    semi.retain(|n| n != "inter");
    semi.insert(0, "inter-semibold".into());
    fonts.families.insert(semibold(), semi);
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::new(22.0, semibold())),
            (section_style(), FontId::new(16.0, semibold())),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();

        let v = &mut style.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(R_CTL);
        v.extreme_bg_color = INPUT_BG;
        v.faint_bg_color = alpha(CARD, 120);
        v.weak_text_color = Some(MUTED);
        v.hyperlink_color = ACCENT_HOVER;
        v.selection.bg_fill = alpha(ACCENT, 140);
        v.selection.stroke = Stroke::new(1.0, ACCENT_HOVER);
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Circle;
        v.window_shadow = egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(120) };
        v.popup_shadow = v.window_shadow;

        let r = CornerRadius::same(R_CTL);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = PANEL;
        w.noninteractive.weak_bg_fill = PANEL;
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        w.noninteractive.corner_radius = r;
        w.inactive.bg_fill = Color32::from_rgb(0x2D, 0x3A, 0x57);
        w.inactive.weak_bg_fill = Color32::from_rgb(0x23, 0x2E, 0x44);
        w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = Color32::from_rgb(0x3A, 0x4A, 0x6E);
        w.hovered.weak_bg_fill = Color32::from_rgb(0x2B, 0x38, 0x52);
        w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x3D, 0x4B, 0x6E));
        w.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        w.hovered.corner_radius = r;
        w.hovered.expansion = 0.0;
        w.active.bg_fill = ACCENT;
        w.active.weak_bg_fill = Color32::from_rgb(0x32, 0x42, 0x63);
        w.active.bg_stroke = Stroke::new(1.0, ACCENT);
        w.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        w.active.corner_radius = r;
        w.active.expansion = 0.0;
        w.open.bg_fill = CARD_HOVER;
        w.open.weak_bg_fill = CARD_HOVER;
        w.open.bg_stroke = Stroke::new(1.0, BORDER);
        w.open.fg_stroke = Stroke::new(1.0, TEXT);
        w.open.corner_radius = r;

        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(8.0, 8.0);
        s.button_padding = Vec2::new(14.0, 6.0);
        s.interact_size = Vec2::new(40.0, 32.0);
        s.slider_width = 190.0;
        s.slider_rail_height = 5.0;
        s.combo_width = 190.0;
        s.window_margin = Margin::same(24);
        s.menu_margin = Margin::same(6);
        s.indent = 14.0;
        s.scroll.bar_width = 8.0;
        s.scroll.floating = true;
    });
}
