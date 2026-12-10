//! "New preset" wizard: copy settings from an account, then name it and pick tabs.

use std::collections::BTreeSet;

use eframe::egui::{self, Margin, Ui};
use egui_phosphor::regular as ph;

use super::labels;
use super::modals::{self, footer};
use super::theme::*;
use super::widgets;
use crate::accounts::Account;
use crate::app::{App, Modal};
use crate::env;
use crate::presets::{self, Source};
use crate::save::tabs::{Tab, ALL_TABS};

pub struct NewWizard {
    pub step: usize,
    pub account: Option<String>,
    pub name: String,
    pub name_touched: bool,
    pub tabs: BTreeSet<Tab>,
}

impl NewWizard {
    pub fn new(account: Option<String>, accounts: &[Account]) -> NewWizard {
        let mut w = NewWizard { step: 0, account: None, name: String::new(), name_touched: false, tabs: ALL_TABS.into_iter().collect() };
        if let Some(id) = account {
            w.pick(&id, accounts);
            w.step = 1;
        }
        w
    }

    fn pick(&mut self, id: &str, accounts: &[Account]) {
        self.account = Some(id.to_string());
        if !self.name_touched {
            if let Some(a) = accounts.iter().find(|a| a.id == id) {
                self.name = format!("{} {}", labels::account_name(a), env::format_date(now()));
            }
        }
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Rows of tab chips with All / None links. `only` limits the chips to some tabs.
pub fn tab_chips(ui: &mut Ui, tabs: &mut BTreeSet<Tab>, only: &[Tab]) {
    ui.horizontal(|ui| {
        ui.label(muted("Select:"));
        if ui.add(egui::Button::new(egui::RichText::new("All").color(ACCENT_HOVER)).frame(false)).clicked() {
            tabs.extend(only.iter().copied());
        }
        if ui.add(egui::Button::new(egui::RichText::new("None").color(ACCENT_HOVER)).frame(false)).clicked() {
            tabs.retain(|t| !only.contains(t));
        }
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        for &t in only {
            let on = tabs.contains(&t);
            if widgets::chip(ui, labels::tab_icon(t), labels::tab_label(t), on, t.is_global()).clicked() {
                if on {
                    tabs.remove(&t);
                } else {
                    tabs.insert(t);
                }
            }
        }
    });
}

pub fn global_note(ui: &mut Ui, tabs: &BTreeSet<Tab>, only: &[Tab]) {
    if only.iter().any(|t| t.is_global() && tabs.contains(t)) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(ph::GLOBE).color(ACCENT_HOVER));
            ui.add(egui::Label::new(small_muted("Video (display file) and Mouse & keybinds live in files shared by all accounts on this PC.")).wrap());
        });
    }
}

impl App {
    pub fn open_new(&mut self, account: Option<String>) {
        self.modal = Some(Modal::New(NewWizard::new(account, &self.accounts)));
    }

    pub fn show_new(&mut self, ctx: &egui::Context, mut w: NewWizard) -> Option<Modal> {
        let mut create = false;
        let mut cancel = false;
        let accounts = self.accounts.clone();
        modals::dialog(ctx, 600.0, |ui| {
            ui.label(bold("New preset", 20.0));
            ui.add_space(10.0);
            widgets::steps(ui, &["Copy settings from", "Name and tabs"], w.step);
            ui.add_space(16.0);
            ui.set_min_height(300.0);
            if w.step == 0 {
                ui.label(muted("Pick the account whose current settings you want to save."));
                ui.add_space(8.0);
                if accounts.is_empty() {
                    ui.label(muted("No Rocket League saves were found on this PC."));
                }
                egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 10.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for a in &accounts {
                        let selected = w.account.as_deref() == Some(a.id.as_str());
                        if modals::account_row(ui, a, Some((selected, true)), false).clicked() {
                            w.pick(&a.id, &accounts);
                        }
                    }
                });
            } else {
                let acc_name = accounts.iter().find(|a| Some(&a.id) == w.account.as_ref()).map(labels::account_name).unwrap_or_default();
                ui.label(muted(format!("Copying settings from {acc_name}.")));
                ui.add_space(10.0);
                ui.label(bold("Name", 14.0));
                let r = ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 8)));
                if r.changed() {
                    w.name_touched = true;
                }
                ui.add_space(14.0);
                ui.label(bold("Settings to include", 14.0));
                ui.add_space(4.0);
                tab_chips(ui, &mut w.tabs, &ALL_TABS);
                global_note(ui, &w.tabs, &ALL_TABS);
            }
            ui.add_space(8.0);
            footer(ui, |ui| {
                if w.step == 0 {
                    if widgets::primary(ui, Some(ph::ARROW_RIGHT), "Next").clicked() && w.account.is_some() {
                        w.step = 1;
                    }
                } else {
                    let ok = !w.name.trim().is_empty() && !w.tabs.is_empty();
                    if ui.add_enabled_ui(ok, |ui| widgets::primary(ui, Some(ph::CHECK), "Create preset")).inner.clicked() {
                        create = true;
                    }
                    if widgets::secondary(ui, Some(ph::ARROW_LEFT), "Back").clicked() {
                        w.step = 0;
                    }
                }
                if widgets::ghost(ui, None, "Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        if w.step == 0 && w.account.is_none() {
            // keep "Next" honest: nothing to do until an account is picked
        }
        if cancel || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return None;
        }
        if create {
            return self.create_preset(&w);
        }
        Some(Modal::New(w))
    }

    fn create_preset(&mut self, w: &NewWizard) -> Option<Modal> {
        let acc = self.account(w.account.as_deref()?)?.clone();
        let tabs: Vec<Tab> = w.tabs.iter().copied().collect();
        let result = presets::snapshot(&self.env, &acc.path, &tabs).and_then(|(data, warnings)| {
            if data.is_empty() {
                return Err(crate::error::Error::other(format!("Nothing could be read. {}", warnings.join(" "))));
            }
            let source = Source { id: acc.id.clone(), name: labels::account_name(&acc), platform: acc.platform };
            presets::create_from(&self.env, &w.name, data, Some(source)).map(|p| (p, warnings))
        });
        match result {
            Ok((p, warnings)) => {
                self.refresh();
                self.select(&p.id);
                self.page = crate::app::Page::Presets;
                if warnings.is_empty() {
                    self.toast("Preset created");
                } else {
                    self.toast(format!("Preset created. Skipped: {}", warnings.join("; ")));
                }
            }
            Err(e) => self.toast_error(e),
        }
        None
    }
}
