//! Accounts page.

use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_phosphor::regular as ph;

use super::labels;
use super::theme::*;
use super::widgets;
use crate::app::{App, Modal, Page};

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(bold(title, 22.0));
    ui.label(muted(subtitle));
    ui.add_space(16.0);
}

impl App {
    pub fn accounts_page(&mut self, ui: &mut Ui) {
        let mut sync = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(bold("Accounts", 22.0));
                ui.label(muted("Rocket League accounts found on this PC. Settings are saved per account."));
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if self.syncing() {
                    ui.add_enabled_ui(false, |ui| widgets::secondary(ui, Some(ph::ARROWS_CLOCKWISE), "Syncing..."));
                    ui.add(egui::Spinner::new().size(18.0).color(ACCENT));
                } else if widgets::secondary(ui, Some(ph::ARROWS_CLOCKWISE), "Sync names").on_hover_text("Look up the current name of every account again. Your own names are kept.").clicked() {
                    sync = true;
                }
            });
        });
        ui.add_space(16.0);
        if sync {
            self.start_sync(true);
        }
        if self.accounts.is_empty() {
            widgets::banner(ui, widgets::Tone::Info, "No Rocket League saves found. Start the game once, then press refresh.", |_| {});
            return;
        }
        let mut save_as = None;
        let mut backups_of = None;
        let mut rename = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            for a in &self.accounts {
                egui::Frame::new().fill(CARD).stroke(egui::Stroke::new(1.0, BORDER)).corner_radius(egui::CornerRadius::same(R_CARD)).inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        widgets::badge(ui, a.platform);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                match labels::named(a) {
                                    Some(n) => ui.label(bold(n, 15.0)),
                                    None => ui.label(RichText::new("Unknown player").family(semibold()).size(15.0).color(MUTED)),
                                };
                                if widgets::icon_button(ui, ph::PENCIL_SIMPLE, "Rename account").clicked() {
                                    rename = Some((a.id.clone(), a.alias.clone().unwrap_or_default()));
                                }
                            });
                            if let Some(src) = labels::name_source(a) {
                                ui.label(small_muted(src));
                            }
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(labels::short_id(a)).monospace().size(12.0).color(MUTED));
                                ui.label(small_muted(format!("  Last played {}", labels::ago(a.modified))));
                            });
                            if labels::named(a).is_none() {
                                ui.label(small_muted("Name unknown. Start the game on this account once, or give it a name."));
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if widgets::secondary(ui, Some(ph::CLOCK_COUNTER_CLOCKWISE), "Backups").clicked() {
                                backups_of = Some(a.id.clone());
                            }
                            if widgets::secondary(ui, Some(ph::FLOPPY_DISK), "Save as preset").clicked() {
                                save_as = Some(a.id.clone());
                            }
                        });
                    });
                });
            }
        });
        if let Some(id) = save_as {
            self.open_new(Some(id));
        }
        if let Some(id) = backups_of {
            self.backups_focus = Some(id);
            self.page = Page::Backups;
        }
        if let Some((id, text)) = rename {
            self.modal = Some(Modal::Alias { id, text });
        }
    }
}
