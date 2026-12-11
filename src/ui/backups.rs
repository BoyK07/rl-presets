//! Backups page: per account and for the shared ini files, newest first.

use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_phosphor::regular as ph;

use super::accounts::page_header;
use super::labels;
use super::theme::*;
use super::widgets;
use crate::app::{App, Modal, RestoreReq, RestoreTarget};
use crate::backup::{self, BackupEntry};

const INI_FILES: [&str; 2] = ["TASystemSettings.ini", "TAInput.ini"];

struct Group {
    key: String,
    title: String,
    target: RestoreTarget,
    entries: Vec<BackupEntry>,
}

impl App {
    pub fn backups_page(&mut self, ui: &mut Ui) {
        page_header(ui, "Backups", "A backup is made automatically before every apply or restore. The newest 20 are kept per target.");
        let mut account_groups: Vec<Group> = Vec::new();
        let mut ini_groups: Vec<Group> = Vec::new();
        let env = &self.env;
        let listing = self.backups_cache.get_or_insert_with(|| backup::keys(env).into_iter().map(|k| (k.clone(), backup::entries(env, &k))).collect()).clone();
        for (key, entries) in listing {
            if entries.is_empty() {
                continue;
            }
            if INI_FILES.contains(&key.as_str()) {
                ini_groups.push(Group { title: key.clone(), target: RestoreTarget::Ini(key.clone()), key, entries });
            } else {
                let title = self.account(&key).map(labels::account_name).unwrap_or_else(|| format!("Removed account ({})", key.rsplit('-').next().unwrap_or(&key).chars().take(8).collect::<String>()));
                let target = RestoreTarget::Account(key.clone());
                account_groups.push(Group { key, title, target, entries });
            }
        }
        if account_groups.is_empty() && ini_groups.is_empty() {
            widgets::banner(ui, widgets::Tone::Info, "No backups yet. They appear here after the first apply.", |_| {});
            return;
        }
        let focus = self.backups_focus.take();
        let mut restore: Option<RestoreReq> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            for g in &account_groups {
                let platform = self.account(&g.key).map(|a| a.platform);
                group_card(ui, g, platform, focus.as_deref() == Some(g.key.as_str()), &mut restore);
            }
            if !ini_groups.is_empty() {
                ui.add_space(8.0);
                ui.label(bold("Shared settings files", 16.0));
                ui.label(small_muted("These files are shared by all accounts on this PC."));
                ui.add_space(2.0);
                for g in &ini_groups {
                    group_card(ui, g, None, false, &mut restore);
                }
            }
        });
        if let Some(r) = restore {
            self.modal = Some(Modal::Restore(r));
        }
    }
}

fn group_card(ui: &mut Ui, g: &Group, platform: Option<crate::env::Platform>, open: bool, restore: &mut Option<RestoreReq>) {
    egui::Frame::new().fill(CARD).stroke(egui::Stroke::new(1.0, BORDER)).corner_radius(egui::CornerRadius::same(R_CARD)).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut header = egui::CollapsingHeader::new(RichText::new(format!("{}   {} backups", g.title, g.entries.len())).family(semibold()).size(14.0)).id_salt(("backup_group", &g.key)).default_open(g.key.is_empty() || open);
        if open {
            header = header.open(Some(true));
        }
        header.show(ui, |ui| {
            if let Some(p) = platform {
                ui.horizontal(|ui| {
                    widgets::badge(ui, p);
                });
            }
            ui.add_space(4.0);
            for (i, e) in g.entries.iter().enumerate() {
                if i > 0 {
                    let y = ui.cursor().top();
                    let r = ui.max_rect();
                    ui.painter().hline(r.x_range(), y, egui::Stroke::new(1.0, alpha(BORDER, 140)));
                }
                ui.horizontal(|ui| {
                    ui.set_min_height(40.0);
                    ui.label(RichText::new(ph::CLOCK).color(MUTED));
                    ui.label(e.display_time());
                    if i == 0 {
                        widgets::tag(ui, "NEWEST", alpha(SUCCESS, 30), SUCCESS);
                    }
                    ui.label(small_muted(labels::human_size(e.size)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::secondary(ui, Some(ph::ARROW_COUNTER_CLOCKWISE), "Restore").clicked() {
                            let target = match &g.target {
                                RestoreTarget::Account(id) => RestoreTarget::Account(id.clone()),
                                RestoreTarget::Ini(f) => RestoreTarget::Ini(f.clone()),
                            };
                            *restore = Some(RestoreReq { key: g.key.clone(), target, label: g.title.clone(), entry: e.clone() });
                        }
                    });
                });
            }
        });
    });
}
