//! Dialog frame, shared dialog pieces and the small confirm dialogs.

use eframe::egui::{self, vec2, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Ui};

use super::labels;
use super::theme::*;
use super::widgets;
use crate::accounts::{self, Account};
use crate::apply;
use crate::app::{App, Modal, RestoreReq, RestoreTarget};

/// Centered modal with the app's frame. Returns what the content closure returns.
pub fn dialog<R>(ctx: &egui::Context, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(24))
        .shadow(ctx.global_style().visuals.window_shadow);
    egui::Modal::new(egui::Id::NULL.with("app_modal")).frame(frame).backdrop_color(Color32::from_black_alpha(150)).show(ctx, |ui| {
        ui.set_width(width);
        add(ui)
    })
    .inner
}

/// Right-aligned button row under a thin rule. Buttons are added right to left.
pub fn footer(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(6.0);
    let y = ui.cursor().top();
    let r = ui.max_rect();
    ui.painter().hline(r.x_range(), y, Stroke::new(1.0, alpha(BORDER, 200)));
    ui.add_space(14.0);
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui)
    });
}

/// Account card. `check` is `Some((selected, radio))` for pickable rows.
pub fn account_row(ui: &mut Ui, a: &Account, check: Option<(bool, bool)>, source: bool) -> egui::Response {
    let selected = check.is_some_and(|c| c.0);
    let (resp, _) = widgets::card(ui, selected, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if let Some((on, radio)) = check {
                let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                widgets::mark(ui, rect, on, radio);
            }
            widgets::badge(ui, a.platform);
            let named = labels::named(a);
            match &named {
                Some(n) => ui.label(bold(n, 14.0)),
                None => ui.label(RichText::new(format!("Unknown player ({})", labels::short_id(a))).color(MUTED).family(semibold())),
            };
            if source {
                ui.label(muted("(source)"));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(small_muted(format!("Last played {}", labels::ago(a.modified))));
            });
        });
    });
    resp
}

/// Title, body and Cancel / confirm buttons. `Some(true)` = confirmed, `Some(false)` = cancelled.
fn confirm(ctx: &egui::Context, title: &str, body: &str, yes: &str, dangerous: bool) -> Option<bool> {
    let mut out = None;
    dialog(ctx, 420.0, |ui| {
        ui.label(bold(title, 18.0));
        ui.add_space(6.0);
        ui.add(egui::Label::new(muted(body)).wrap());
        ui.add_space(8.0);
        footer(ui, |ui| {
            let clicked = if dangerous { widgets::danger(ui, None, yes) } else { widgets::primary(ui, None, yes) };
            if clicked.clicked() {
                out = Some(true);
            }
            if widgets::secondary(ui, None, "Cancel").clicked() {
                out = Some(false);
            }
        });
    });
    if out.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        out = Some(false);
    }
    out
}

impl App {
    pub fn show_modal(&mut self, ctx: &egui::Context, modal: Modal) -> Option<Modal> {
        match modal {
            Modal::New(w) => self.show_new(ctx, w),
            Modal::Apply(w) => self.show_apply(ctx, w),
            Modal::ConfirmDelete(id) => {
                let name = self.presets.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                match confirm(ctx, "Delete preset", &format!("Delete \"{name}\"? This cannot be undone."), "Delete", true) {
                    Some(true) => {
                        self.delete_preset(&id);
                        None
                    }
                    Some(false) => None,
                    None => Some(Modal::ConfirmDelete(id)),
                }
            }
            Modal::ConfirmSwitch(id) => {
                let name = self.ed.as_ref().map(|e| e.preset.name.clone()).unwrap_or_default();
                match confirm(ctx, "Discard unsaved changes?", &format!("\"{name}\" has changes that are not saved. Switching presets discards them."), "Discard changes", true) {
                    Some(true) => {
                        self.select(&id);
                        None
                    }
                    Some(false) => None,
                    None => Some(Modal::ConfirmSwitch(id)),
                }
            }
            Modal::Restore(req) => {
                let body = format!("Replace the current {} with the backup from {}? A backup of the current state is made first.", req.label, req.entry.display_time());
                match confirm(ctx, "Restore backup", &body, "Restore", false) {
                    Some(true) => {
                        self.restore(&req);
                        None
                    }
                    Some(false) => None,
                    None => Some(Modal::Restore(req)),
                }
            }
            Modal::Alias { id, mut text } => {
                let mut save = false;
                let mut cancel = false;
                dialog(ctx, 400.0, |ui| {
                    ui.label(bold("Rename account", 18.0));
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(muted("This name is shown in the app instead of the detected one. Leave it empty to go back to the detected name.")).wrap());
                    ui.add_space(8.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 8)));
                    r.request_focus();
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        save = true;
                    }
                    footer(ui, |ui| {
                        if widgets::primary(ui, None, "Save").clicked() {
                            save = true;
                        }
                        if widgets::secondary(ui, None, "Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
                if cancel || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    return None;
                }
                if save {
                    match accounts::set_alias(&self.env, &id, &text) {
                        Ok(()) => self.refresh(),
                        Err(e) => self.toast_error(e),
                    }
                    return None;
                }
                Some(Modal::Alias { id, text })
            }
        }
    }

    fn restore(&mut self, req: &RestoreReq) {
        self.rl_now();
        if self.rl_running {
            self.toast_error("Close Rocket League before restoring a backup.");
            return;
        }
        let result = match &req.target {
            RestoreTarget::Account(id) => match self.account(id).cloned() {
                Some(acc) => apply::restore_account_backup(&self.env, &acc, &req.entry.path),
                None => Err(crate::error::Error::other("this account no longer has a save file")),
            },
            RestoreTarget::Ini(file) => apply::restore_ini_backup(&self.env, file, &req.entry.path),
        };
        match result {
            Ok(()) => {
                self.refresh();
                self.toast(format!("Restored the backup of {}", req.label));
            }
            Err(e) => self.toast_error(e),
        }
    }
}
