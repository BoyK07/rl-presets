//! Header bar, navigation rail, help popover and toasts.

use eframe::egui::{self, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as ph;

use super::theme::*;
use super::widgets;
use crate::app::{App, Page};

impl App {
    pub fn header(&mut self, ui: &mut Ui) {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(8), ACCENT);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, ph::ROCKET_LAUNCH, FontId::new(18.0, egui::FontFamily::Proportional), Color32::WHITE);
            ui.label(bold("RL Presets", 17.0));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let help = widgets::icon_button(ui, ph::QUESTION, "How it works");
                if help.clicked() {
                    self.help_open = !self.help_open;
                }
                if widgets::icon_button(ui, ph::ARROWS_CLOCKWISE, "Refresh accounts and presets").clicked() {
                    self.refresh();
                    self.rl_now();
                }
                ui.add_space(6.0);
                if self.rl_running {
                    widgets::status_pill(ui, WARNING, "Rocket League running");
                } else {
                    widgets::status_pill(ui, SUCCESS, "Rocket League closed");
                }
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::NULL.with("help_btn"), help.rect));
            });
        });
    }

    pub fn nav(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.add_space(8.0);
        for (page, icon, label) in [(Page::Presets, ph::STACK, "Presets"), (Page::Accounts, ph::USERS, "Accounts"), (Page::Backups, ph::CLOCK_COUNTER_CLOCKWISE, "Backups")] {
            let active = self.page == page;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            if active || resp.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(R_CTL), if active { alpha(ACCENT, 38) } else { CARD_HOVER });
            }
            if active {
                let bar = egui::Rect::from_min_size(rect.left_top() + vec2(0.0, 8.0), vec2(3.0, rect.height() - 16.0));
                ui.painter().rect_filled(bar, CornerRadius::same(2), ACCENT);
            }
            let fg = if active { Color32::WHITE } else if resp.hovered() { TEXT } else { MUTED };
            ui.painter().text(rect.left_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, icon, FontId::new(19.0, egui::FontFamily::Proportional), if active { ACCENT_HOVER } else { fg });
            ui.painter().text(rect.left_center() + vec2(46.0, 0.0), Align2::LEFT_CENTER, label, FontId::new(14.0, if active { semibold() } else { egui::FontFamily::Proportional }), fg);
            if resp.clicked() {
                self.page = page;
            }
        }
    }

    pub fn show_help(&mut self, ctx: &egui::Context) {
        if !self.help_open {
            return;
        }
        let btn: Option<egui::Rect> = ctx.data(|d| d.get_temp(egui::Id::NULL.with("help_btn")));
        let anchor = btn.map(|r| r.right_bottom() + vec2(0.0, 10.0)).unwrap_or(egui::pos2(900.0, 60.0));
        let resp = egui::Area::new(egui::Id::NULL.with("help_area")).order(egui::Order::Foreground).pivot(Align2::RIGHT_TOP).fixed_pos(anchor).show(ctx, |ui| {
            egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0, BORDER)).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::same(18)).shadow(ctx.global_style().visuals.popup_shadow).show(ui, |ui| {
                ui.set_width(340.0);
                ui.label(bold("How it works", 16.0));
                ui.add_space(4.0);
                ui.label(muted(MENTAL_MODEL));
                ui.add_space(10.0);
                for (n, t) in STEPS {
                    ui.horizontal(|ui| {
                        step_number(ui, n);
                        ui.add(egui::Label::new(*t).wrap());
                    });
                }
            });
        });
        let pressed_outside = ctx.input(|i| i.pointer.any_pressed()) && ctx.pointer_interact_pos().is_some_and(|p| !resp.response.rect.contains(p) && !btn.is_some_and(|b| b.contains(p)));
        if pressed_outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.help_open = false;
        }
    }

    pub fn show_toasts(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        for t in &mut self.toasts {
            t.born.get_or_insert(now);
        }
        self.toasts.retain(|t| t.error || now - t.born.unwrap_or(now) < 4.0);
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        let mut dismiss = None;
        egui::Area::new(egui::Id::NULL.with("toasts")).order(egui::Order::Tooltip).anchor(Align2::RIGHT_BOTTOM, vec2(-20.0, -20.0)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (i, t) in self.toasts.iter().enumerate() {
                let (color, icon) = if t.error { (DANGER, ph::X_CIRCLE) } else { (SUCCESS, ph::CHECK_CIRCLE) };
                egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0, alpha(color, 140))).corner_radius(CornerRadius::same(R_CTL)).inner_margin(egui::Margin::symmetric(14, 10)).shadow(ctx.global_style().visuals.popup_shadow).show(ui, |ui| {
                    ui.set_max_width(380.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.label(RichText::new(icon).size(18.0).color(color));
                        ui.add(egui::Label::new(&t.text).wrap());
                        if t.error && widgets::icon_button(ui, ph::X, "Dismiss").clicked() {
                            dismiss = Some(i);
                        }
                    });
                });
            }
        });
        if let Some(i) = dismiss {
            self.toasts.remove(i);
        }
    }
}

pub const MENTAL_MODEL: &str = "A preset is a saved copy of your Rocket League settings. Save one from any account, tweak it if you want, then apply it to one or more accounts, choosing which settings tabs to copy.";

pub const STEPS: &[(usize, &str)] = &[(1, "Save settings from an account."), (2, "Tweak values if you like."), (3, "Apply to accounts, choosing which tabs.")];

/// Accent numbered dot used in the empty state and help.
pub fn step_number(ui: &mut Ui, n: &usize) {
    let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 11.0, alpha(ACCENT, 50));
    ui.painter().circle_stroke(rect.center(), 11.0, Stroke::new(1.0, alpha(ACCENT, 140)));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, n.to_string(), FontId::new(12.0, semibold()), ACCENT_HOVER);
}
