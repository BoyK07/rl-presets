//! Reusable painted widgets: buttons, badges, pills, toggle, chips, cards, banners.

use eframe::egui::{self, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder};
use egui_phosphor::regular as ph;

use super::theme::*;
use crate::env::Platform;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

struct Look {
    fill: Color32,
    stroke: Stroke,
    text: Color32,
}

fn look(kind: Kind, hovered: bool, down: bool, enabled: bool) -> Look {
    let l = match (kind, hovered, down) {
        (Kind::Primary, _, true) => Look { fill: Color32::from_rgb(0x2F, 0x6F, 0xDB), stroke: Stroke::NONE, text: Color32::WHITE },
        (Kind::Primary, true, _) => Look { fill: ACCENT_HOVER, stroke: Stroke::NONE, text: Color32::WHITE },
        (Kind::Primary, ..) => Look { fill: ACCENT, stroke: Stroke::NONE, text: Color32::WHITE },
        (Kind::Secondary, _, true) => Look { fill: Color32::from_rgb(0x32, 0x42, 0x63), stroke: Stroke::new(1.0, BORDER), text: TEXT },
        (Kind::Secondary, true, _) => Look { fill: Color32::from_rgb(0x2B, 0x38, 0x52), stroke: Stroke::new(1.0, Color32::from_rgb(0x3D, 0x4B, 0x6E)), text: Color32::WHITE },
        (Kind::Secondary, ..) => Look { fill: Color32::from_rgb(0x23, 0x2E, 0x44), stroke: Stroke::new(1.0, BORDER), text: TEXT },
        (Kind::Danger, true, _) => Look { fill: alpha(DANGER, 40), stroke: Stroke::new(1.0, DANGER), text: Color32::from_rgb(0xFF, 0x8A, 0x8A) },
        (Kind::Danger, ..) => Look { fill: Color32::TRANSPARENT, stroke: Stroke::new(1.0, alpha(DANGER, 170)), text: Color32::from_rgb(0xFF, 0x7A, 0x7A) },
        (Kind::Ghost, true, _) => Look { fill: CARD_HOVER, stroke: Stroke::NONE, text: Color32::WHITE },
        (Kind::Ghost, ..) => Look { fill: Color32::TRANSPARENT, stroke: Stroke::NONE, text: MUTED },
    };
    if enabled {
        l
    } else {
        Look { fill: if kind == Kind::Primary { alpha(ACCENT, 70) } else { alpha(l.fill, 90) }, stroke: Stroke::new(l.stroke.width, alpha(l.stroke.color, 60)), text: alpha(l.text, 110) }
    }
}

/// Button with optional icon. `min_w` of 0 sizes to the content.
pub fn button(ui: &mut Ui, kind: Kind, icon: Option<&str>, label: &str, min_w: f32) -> Response {
    let enabled = ui.is_enabled();
    let font = FontId::new(14.0, super::theme::semibold());
    let text = match (icon, label.is_empty()) {
        (Some(i), false) => format!("{i}  {label}"),
        (Some(i), true) => i.to_string(),
        (None, _) => label.to_string(),
    };
    let galley = ui.painter().layout_no_wrap(text, font, Color32::WHITE);
    let w = (galley.size().x + 28.0).max(min_w);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), if enabled { Sense::click() } else { Sense::hover() });
    let l = look(kind, resp.hovered(), resp.is_pointer_button_down_on(), enabled);
    let radius = CornerRadius::same(R_CTL);
    ui.painter().rect(rect, radius, l.fill, l.stroke, StrokeKind::Inside);
    let pos = rect.center() - galley.size() / 2.0;
    ui.painter().galley(pos, galley, l.text);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn primary(ui: &mut Ui, icon: Option<&str>, label: &str) -> Response {
    button(ui, Kind::Primary, icon, label, 0.0)
}

pub fn secondary(ui: &mut Ui, icon: Option<&str>, label: &str) -> Response {
    button(ui, Kind::Secondary, icon, label, 0.0)
}

pub fn danger(ui: &mut Ui, icon: Option<&str>, label: &str) -> Response {
    button(ui, Kind::Danger, icon, label, 0.0)
}

pub fn ghost(ui: &mut Ui, icon: Option<&str>, label: &str) -> Response {
    button(ui, Kind::Ghost, icon, label, 0.0)
}

/// Square icon-only button with a tooltip.
pub fn icon_button(ui: &mut Ui, icon: &str, tip: &str) -> Response {
    icon_button_kind(ui, icon, tip, false)
}

pub fn icon_button_danger(ui: &mut Ui, icon: &str, tip: &str) -> Response {
    icon_button_kind(ui, icon, tip, true)
}

fn icon_button_kind(ui: &mut Ui, icon: &str, tip: &str, danger: bool) -> Response {
    let enabled = ui.is_enabled();
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), if enabled { Sense::click() } else { Sense::hover() });
    let hot = resp.hovered() && enabled;
    let (fill, fg) = match (hot, danger) {
        (true, true) => (alpha(DANGER, 40), Color32::from_rgb(0xFF, 0x8A, 0x8A)),
        (true, false) => (CARD_HOVER, Color32::WHITE),
        _ => (Color32::TRANSPARENT, if enabled { MUTED } else { alpha(MUTED, 90) }),
    };
    ui.painter().rect_filled(rect, CornerRadius::same(R_CTL), fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::new(18.0, egui::FontFamily::Proportional), fg);
    if hot {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tip)
}

/// Small uppercase platform badge.
pub fn badge(ui: &mut Ui, platform: Platform) -> Response {
    let (bg, fg) = match platform {
        Platform::Steam => (Color32::from_rgb(0x1B, 0x28, 0x38), Color32::from_rgb(0x66, 0xC0, 0xF4)),
        Platform::Epic => (Color32::from_rgb(0x2B, 0x2B, 0x2B), Color32::from_rgb(0xF2, 0xF2, 0xF2)),
    };
    tag_min(ui, &platform.label().to_uppercase(), bg, fg, 54.0)
}

pub fn tag(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) -> Response {
    tag_min(ui, text, bg, fg, 0.0)
}

fn tag_min(ui: &mut Ui, text: &str, bg: Color32, fg: Color32, min_w: f32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::new(11.0, semibold()), fg);
    let size = vec2((galley.size().x + 14.0).max(min_w), galley.size().y + 6.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    resp
}

/// Rounded status pill with a leading dot.
pub fn status_pill(ui: &mut Ui, dot: Color32, text: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::new(13.0, egui::FontFamily::Proportional), TEXT);
    let size = vec2(galley.size().x + 38.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(PILL), alpha(dot, 28), Stroke::new(1.0, alpha(dot, 90)), StrokeKind::Inside);
    ui.painter().circle_filled(rect.left_center() + vec2(15.0, 0.0), 4.0, dot);
    ui.painter().galley(rect.left_center() + vec2(26.0, -galley.size().y / 2.0), galley, TEXT);
    resp
}

/// Neutral pill, e.g. "Game default".
pub fn pill(ui: &mut Ui, text: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::new(12.0, egui::FontFamily::Proportional), MUTED);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(18.0, 8.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(PILL), Color32::from_rgb(0x17, 0x20, 0x30), Stroke::new(1.0, BORDER), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, MUTED);
    resp
}

/// Switch-style toggle. Returns the response, `changed()` is set on click.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let off = Color32::from_rgb(0x3A, 0x46, 0x62);
    let fill = off.lerp_to_gamma(ACCENT, t);
    let fill = if resp.hovered() { fill.lerp_to_gamma(Color32::WHITE, 0.08) } else { fill };
    ui.painter().rect_filled(rect, CornerRadius::same(PILL), fill);
    let x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 8.0, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Selectable tab chip with an icon. Returns true when clicked.
pub fn chip(ui: &mut Ui, icon: &str, label: &str, on: bool, globe: bool) -> Response {
    let font = FontId::new(13.0, egui::FontFamily::Proportional);
    let text = format!("{icon}  {label}");
    let color = if on { Color32::WHITE } else { MUTED };
    let galley = ui.painter().layout_no_wrap(text, font.clone(), color);
    let globe_w = if globe { 22.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 28.0 + globe_w, 32.0), Sense::click());
    let (fill, stroke) = if on {
        (alpha(ACCENT, if resp.hovered() { 70 } else { 50 }), Stroke::new(1.0, ACCENT))
    } else {
        (if resp.hovered() { CARD_HOVER } else { CARD }, Stroke::new(1.0, BORDER))
    };
    ui.painter().rect(rect, CornerRadius::same(PILL), fill, stroke, StrokeKind::Inside);
    ui.painter().galley(egui::pos2(rect.left() + 14.0, rect.center().y - galley.size().y / 2.0), galley, color);
    if globe {
        ui.painter().text(egui::pos2(rect.right() - 20.0, rect.center().y), Align2::CENTER_CENTER, ph::GLOBE, FontId::new(14.0, egui::FontFamily::Proportional), if on { ACCENT_HOVER } else { MUTED });
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Clickable card. `selected` gets an accent border. Content is laid out top-down.
pub fn card<R>(ui: &mut Ui, selected: bool, add: impl FnOnce(&mut Ui) -> R) -> (Response, R) {
    let bg = ui.painter().add(Shape::Noop);
    let out = ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
    });
    let rect = out.response.rect;
    let hovered = out.response.hovered();
    let (fill, stroke) = match (selected, hovered) {
        (true, _) => (CARD_HOVER, Stroke::new(1.5, ACCENT)),
        (false, true) => (CARD_HOVER, Stroke::new(1.0, Color32::from_rgb(0x3D, 0x4B, 0x6E))),
        (false, false) => (CARD, Stroke::new(1.0, BORDER)),
    };
    ui.painter().set(bg, egui::epaint::RectShape::new(rect, CornerRadius::same(R_CARD), fill, stroke, StrokeKind::Inside));
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (out.response, out.inner.inner)
}

/// Static panel (not clickable).
pub fn panel_frame() -> egui::Frame {
    egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0, BORDER)).corner_radius(CornerRadius::same(R_CARD)).inner_margin(egui::Margin::symmetric(16, 8))
}

#[derive(Clone, Copy)]
pub enum Tone {
    Info,
    Warn,
    Error,
}

/// Tinted banner with an icon, wrapped text and right-aligned actions.
pub fn banner(ui: &mut Ui, tone: Tone, text: &str, actions: impl FnOnce(&mut Ui)) {
    let (color, icon) = match tone {
        Tone::Info => (ACCENT_HOVER, ph::INFO),
        Tone::Warn => (WARNING, ph::WARNING),
        Tone::Error => (DANGER, ph::WARNING_CIRCLE),
    };
    egui::Frame::new()
        .fill(alpha(color, 26))
        .stroke(Stroke::new(1.0, alpha(color, 90)))
        .corner_radius(CornerRadius::same(R_CTL))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(icon).size(18.0).color(color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    actions(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
                    });
                });
            });
        });
}

/// Step indicator: numbered circles joined by lines.
pub fn steps(ui: &mut Ui, labels: &[&str], current: usize) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (i, l) in labels.iter().enumerate() {
            let state = i.cmp(&current);
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            match state {
                std::cmp::Ordering::Less => {
                    ui.painter().circle_filled(rect.center(), 12.0, alpha(SUCCESS, 40));
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, ph::CHECK, FontId::new(14.0, egui::FontFamily::Proportional), SUCCESS);
                }
                std::cmp::Ordering::Equal => {
                    ui.painter().circle_filled(rect.center(), 12.0, ACCENT);
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, (i + 1).to_string(), FontId::new(13.0, semibold()), Color32::WHITE);
                }
                std::cmp::Ordering::Greater => {
                    ui.painter().circle_stroke(rect.center(), 11.5, Stroke::new(1.0, BORDER));
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, (i + 1).to_string(), FontId::new(13.0, egui::FontFamily::Proportional), MUTED);
                }
            }
            let color = if state == std::cmp::Ordering::Greater { MUTED } else { TEXT };
            ui.label(RichText::new(*l).color(color).family(if state == std::cmp::Ordering::Equal { semibold() } else { egui::FontFamily::Proportional }));
            if i + 1 < labels.len() {
                let (r, _) = ui.allocate_exact_size(vec2(32.0, 24.0), Sense::hover());
                ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, BORDER));
            }
        }
    });
}

/// Draws a thin horizontal rule across `rect`'s width at `y`.
pub fn rule(ui: &Ui, rect: Rect, y: f32) {
    ui.painter().hline(rect.x_range(), y, Stroke::new(1.0, alpha(BORDER, 160)));
}

/// Check box drawn as a rounded square (multi-select) or a ring (single select).
pub fn mark(ui: &mut Ui, rect: Rect, on: bool, radio: bool) {
    let radius = CornerRadius::same(if radio { 255 } else { 5 });
    if on {
        ui.painter().rect_filled(rect, radius, ACCENT);
        let icon = if radio { ph::CIRCLE } else { ph::CHECK };
        let size = if radio { 8.0 } else { 14.0 };
        let glyph = if radio { ph::CIRCLE } else { icon };
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::new(size, egui::FontFamily::Proportional), Color32::WHITE);
    } else {
        ui.painter().rect_stroke(rect, radius, Stroke::new(1.5, Color32::from_rgb(0x4A, 0x57, 0x75)), StrokeKind::Inside);
    }
}
