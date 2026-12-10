//! Presets page: list, empty state, detail with tabs and the unsaved bar.

use eframe::egui::{self, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as ph;

use super::advanced;
use super::labels;
use super::settings::{self, Form};
use super::shell::{step_number, MENTAL_MODEL, STEPS};
use super::theme::*;
use super::widgets;
use crate::app::{App, Modal};
use crate::env;
use crate::presets;
use crate::save::tabs::{Tab, ALL_TABS};

enum Act {
    Apply,
    Duplicate,
    Delete,
    Rename(String),
    Save,
    Discard,
}

impl App {
    pub fn presets_page(&mut self, ui: &mut Ui) {
        if self.presets.is_empty() {
            self.empty_state(ui);
            return;
        }
        egui::Panel::left("preset_list").exact_size(300.0).resizable(false).show_separator_line(false).frame(egui::Frame::NONE).show(ui, |ui| self.preset_list(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(Margin { left: 24, right: 0, top: 0, bottom: 0 })).show(ui, |ui| self.detail(ui));
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.5 - 190.0).max(10.0));
            let (rect, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(20), alpha(ACCENT, 34));
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, ph::STACK, FontId::new(36.0, egui::FontFamily::Proportional), ACCENT_HOVER);
            ui.add_space(14.0);
            ui.label(bold("No presets yet", 22.0));
            ui.add_space(4.0);
            ui.allocate_ui(vec2(460.0, 60.0), |ui| {
                ui.add(egui::Label::new(muted(MENTAL_MODEL)).wrap());
            });
            ui.add_space(16.0);
            ui.allocate_ui(vec2(360.0, 90.0), |ui| {
                ui.vertical(|ui| {
                    for (n, t) in STEPS {
                        ui.horizontal(|ui| {
                            step_number(ui, n);
                            ui.label(*t);
                        });
                    }
                });
            });
            ui.add_space(18.0);
            if widgets::primary(ui, Some(ph::PLUS), "Create your first preset").clicked() {
                self.open_new(None);
            }
        });
    }

    fn preset_list(&mut self, ui: &mut Ui) {
        if widgets::button(ui, widgets::Kind::Primary, Some(ph::PLUS), "New preset", ui.available_width()).clicked() {
            self.open_new(None);
        }
        ui.add_space(8.0);
        let selected = self.ed.as_ref().map(|e| e.preset.id.clone());
        let mut pick = None;
        egui::ScrollArea::vertical().id_salt("preset_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.set_width(ui.available_width());
            for p in &self.presets {
                let is_sel = selected.as_deref() == Some(p.id.as_str());
                let (resp, _) = widgets::card(ui, is_sel, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.add(egui::Label::new(bold(&p.name, 15.0)).truncate());
                    if let Some(src) = &p.source {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(small_muted("from"));
                            ui.add(egui::Label::new(RichText::new(&src.name).size(12.0).color(TEXT)).truncate());
                            widgets::badge(ui, src.platform);
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.label(small_muted(env::format_date(p.created)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            for t in ALL_TABS.iter().rev().filter(|t| p.tabs.contains_key(t)) {
                                ui.label(RichText::new(labels::tab_icon(*t)).size(15.0).color(MUTED)).on_hover_text(labels::tab_label(*t));
                            }
                        });
                    });
                });
                if resp.clicked() {
                    pick = Some(p.id.clone());
                }
            }
        });
        if let Some(id) = pick {
            self.request_select(&id);
        }
    }

    fn detail(&mut self, ui: &mut Ui) {
        let Some(mut ed) = self.ed.take() else { return };
        let mut act: Option<Act> = None;
        let source = self.presets.iter().find(|p| p.id == ed.preset.id).and_then(|p| p.source.clone());

        // header: name + subline left, actions right
        ui.horizontal(|ui| {
            ui.set_min_height(54.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if let Some(text) = ed.renaming.as_mut() {
                    ui.horizontal(|ui| {
                        let r = ui.add(egui::TextEdit::singleline(text).font(FontId::new(20.0, semibold())).desired_width(280.0).margin(Margin::symmetric(8, 5)));
                        r.request_focus();
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if widgets::icon_button(ui, ph::CHECK, "Save name").clicked() || enter {
                            act = Some(Act::Rename(text.clone()));
                        }
                        if widgets::icon_button(ui, ph::X, "Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            act = Some(Act::Rename(String::new()));
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(bold(&ed.preset.name, 22.0)).truncate());
                        if widgets::icon_button(ui, ph::PENCIL_SIMPLE, "Rename").clicked() {
                            ed.renaming = Some(ed.preset.name.clone());
                        }
                    });
                }
                let date = env::format_date(ed.preset.created);
                let sub = match &source {
                    Some(s) => format!("Saved from {} on {date}", s.name),
                    None => format!("Saved on {date}"),
                };
                ui.label(muted(sub));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if widgets::icon_button_danger(ui, ph::TRASH, "Delete preset").clicked() {
                    act = Some(Act::Delete);
                }
                if widgets::icon_button(ui, ph::COPY, "Duplicate preset").clicked() {
                    act = Some(Act::Duplicate);
                }
                ui.add_space(4.0);
                let dirty = ed.dirty;
                let r = ui.add_enabled_ui(!dirty, |ui| widgets::primary(ui, Some(ph::ROCKET_LAUNCH), "Apply to accounts...")).inner;
                if r.clicked() {
                    act = Some(Act::Apply);
                }
                if dirty {
                    r.on_hover_text("Save or discard your changes first");
                }
            });
        });
        ui.add_space(6.0);

        self.tab_bar(ui, &mut ed);
        ui.add_space(14.0);

        if ed.dirty {
            egui::Panel::bottom("unsaved_bar").show_separator_line(false).frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 0 })).show(ui, |ui| {
                egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0, alpha(WARNING, 150))).corner_radius(CornerRadius::same(R_CARD)).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(ph::WARNING_CIRCLE).size(20.0).color(WARNING));
                        ui.label(bold("Unsaved changes", 14.0));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if widgets::primary(ui, Some(ph::FLOPPY_DISK), "Save").clicked() {
                                act = Some(Act::Save);
                            }
                            if widgets::secondary(ui, None, "Discard").clicked() {
                                act = Some(Act::Discard);
                            }
                        });
                    });
                });
            });
        }

        let tab = ed.tab;
        egui::ScrollArea::vertical().id_salt("detail_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let preset_id = ed.preset.id.clone();
            let mut changed = false;
            if let Some(data) = ed.preset.tabs.get_mut(&tab) {
                let mut form = Form { preset_id: &preset_id, edits: &mut ed.edits, adding: &mut ed.adding, changed: &mut changed };
                if tab == Tab::Input {
                    widgets::banner(ui, widgets::Tone::Info, "These settings live in a file shared by all accounts on this PC.", |_| {});
                    ui.add_space(12.0);
                    ui.label(bold("Mouse and keybind file", 15.0));
                    ui.add_space(2.0);
                    widgets::panel_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if let Some(lines) = data.ini.as_mut() {
                            advanced::ini_editor(ui, form.changed, lines, &format!("{preset_id}/main"));
                        }
                    });
                } else {
                    settings::tab_form(ui, &mut form, tab, data);
                    advanced::advanced(ui, &mut ed.edits, &mut changed, &preset_id, tab, data);
                }
            } else {
                ui.label(muted("This tab is not part of this preset."));
            }
            ui.add_space(12.0);
            if changed {
                ed.dirty = true;
            }
        });

        let id = ed.preset.id.clone();
        self.ed = Some(ed);
        match act {
            Some(Act::Apply) => self.open_apply(),
            Some(Act::Delete) => self.modal = Some(Modal::ConfirmDelete(id)),
            Some(Act::Duplicate) => self.duplicate_selected(),
            Some(Act::Save) => self.save_selected(),
            Some(Act::Discard) => self.select(&id),
            Some(Act::Rename(name)) => self.rename_selected(name),
            None => {}
        }
    }

    fn tab_bar(&mut self, ui: &mut Ui, ed: &mut crate::app::Editor) {
        let font = FontId::new(14.0, egui::FontFamily::Proportional);
        let full: f32 = ALL_TABS.iter().map(|t| ui.painter().layout_no_wrap(format!("{}  {}", labels::tab_icon(*t), labels::tab_label(*t)), font.clone(), TEXT).size().x + 32.0).sum();
        let compact = full > ui.available_width();
        let top = ui.cursor().left_top();
        let width = ui.available_width();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for t in ALL_TABS {
                let present = ed.preset.tabs.contains_key(&t);
                let active = ed.tab == t;
                let show_label = !compact || active;
                let text = if show_label { format!("{}  {}", labels::tab_icon(t), labels::tab_label(t)) } else { labels::tab_icon(t).to_string() };
                let color = if !present { alpha(MUTED, 90) } else if active { Color32::WHITE } else { MUTED };
                let galley = ui.painter().layout_no_wrap(text, FontId::new(14.0, if active { semibold() } else { egui::FontFamily::Proportional }), color);
                let w = galley.size().x + if show_label { 32.0 } else { 26.0 };
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
                let hot = resp.hovered() && present;
                let color = if hot && !active { TEXT } else { color };
                ui.painter().galley(egui::pos2(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0), galley, color);
                if active {
                    ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left() + 8.0, rect.bottom() - 2.0), egui::pos2(rect.right() - 8.0, rect.bottom())), CornerRadius::same(1), ACCENT);
                }
                let resp = if present { if compact { resp.on_hover_text(labels::tab_label(t)) } else { resp } } else { resp.on_hover_text("Not in this preset") };
                if resp.clicked() && present {
                    ed.tab = t;
                }
                if hot {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        });
        ui.painter().hline(top.x..=top.x + width, ui.min_rect().bottom(), Stroke::new(1.0, BORDER));
    }

    fn duplicate_selected(&mut self) {
        let Some(p) = self.presets.iter().find(|p| Some(&p.id) == self.ed.as_ref().map(|e| &e.preset.id)).cloned() else { return };
        match presets::duplicate(&self.env, &p) {
            Ok(n) => {
                self.refresh();
                self.select(&n.id);
                self.toast("Preset duplicated");
            }
            Err(e) => self.toast_error(e),
        }
    }

    fn save_selected(&mut self) {
        let Some(ed) = &mut self.ed else { return };
        match presets::store(&self.env, &ed.preset) {
            Ok(()) => {
                ed.dirty = false;
                self.presets = presets::list(&self.env);
                self.toast("Preset saved");
            }
            Err(e) => self.toast_error(e),
        }
    }

    fn rename_selected(&mut self, name: String) {
        let Some(ed) = &mut self.ed else { return };
        ed.renaming = None;
        if name.trim().is_empty() || name.trim() == ed.preset.name {
            return;
        }
        // rename the stored copy so unsaved edits are not written by accident
        let Some(mut stored) = self.presets.iter().find(|p| p.id == ed.preset.id).cloned() else { return };
        match presets::rename(&self.env, &mut stored, &name) {
            Ok(()) => {
                ed.preset.name = stored.name.clone();
                self.presets = presets::list(&self.env);
                self.toast("Preset renamed");
            }
            Err(e) => self.toast_error(e),
        }
    }

    pub fn delete_preset(&mut self, id: &str) {
        match presets::delete(&self.env, id) {
            Ok(()) => {
                self.ed = None;
                self.refresh();
                self.toast("Preset deleted");
            }
            Err(e) => self.toast_error(e),
        }
    }
}
