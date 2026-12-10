//! "Apply to accounts" wizard: accounts, settings, review, result.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use eframe::egui::{self, Margin, RichText, Ui};
use egui_phosphor::regular as ph;

use super::labels;
use super::modals::{self, footer};
use super::theme::*;
use super::widgets::{self, Tone};
use super::wizard_new::{global_note, tab_chips};
use crate::accounts::Account;
use crate::apply::{AccountResult, Outcome};
use crate::app::{App, Modal};
use crate::presets::Preset;
use crate::process;
use crate::save::tabs::{Tab, ALL_TABS};

const CLOSE_WAIT: Duration = Duration::from_secs(15);
const DANGER_TEXT: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x8A, 0x8A);
const KILL_WAIT: Duration = Duration::from_secs(5);

pub enum Phase {
    Edit,
    Closing(Instant),
    Stuck,
    Killing(Instant),
    Done(Vec<AccountResult>),
}

pub struct ApplyWizard {
    pub preset: Preset,
    pub step: usize,
    pub targets: BTreeSet<String>,
    pub tabs: BTreeSet<Tab>,
    pub phase: Phase,
}

impl ApplyWizard {
    pub fn new(preset: Preset, _accounts: &[Account]) -> ApplyWizard {
        let tabs = preset.tabs.keys().copied().collect();
        ApplyWizard { preset, step: 0, targets: BTreeSet::new(), tabs, phase: Phase::Edit }
    }

    fn present(&self) -> Vec<Tab> {
        ALL_TABS.iter().copied().filter(|t| self.preset.tabs.contains_key(t)).collect()
    }

    fn chosen(&self) -> Vec<Tab> {
        self.present().into_iter().filter(|t| self.tabs.contains(t)).collect()
    }

    /// Tabs that write into account saves (Video also has a global ini part).
    fn needs_accounts(tabs: &[Tab]) -> bool {
        tabs.iter().any(|t| !t.objects().is_empty())
    }
}

impl App {
    pub fn show_apply(&mut self, ctx: &egui::Context, mut w: ApplyWizard) -> Option<Modal> {
        self.advance_close(ctx, &mut w);
        let accounts = self.accounts.clone();
        let mut close = false;
        let mut apply = false;
        let mut start_close = false;
        let mut force = false;

        modals::dialog(ctx, 640.0, |ui| {
            if let Phase::Done(results) = &w.phase {
                result_view(ui, results, &accounts, &mut close);
                return;
            }
            ui.label(bold(format!("Apply \"{}\"", w.preset.name), 20.0));
            ui.add_space(10.0);
            widgets::steps(ui, &["Accounts", "Settings", "Review"], w.step);
            ui.add_space(16.0);
            ui.set_min_height(330.0);
            match w.step {
                0 => step_accounts(ui, &mut w, &accounts),
                1 => step_tabs(ui, &mut w),
                _ => step_review(ui, &w, &accounts, self.rl_running, &mut start_close, &mut force),
            }
            ui.add_space(8.0);
            let chosen = w.chosen();
            let needs = ApplyWizard::needs_accounts(&chosen);
            footer(ui, |ui| match w.step {
                0 => {
                    let ok = !w.targets.is_empty() || !ApplyWizard::needs_accounts(&w.present());
                    if ui.add_enabled_ui(ok, |ui| widgets::primary(ui, Some(ph::ARROW_RIGHT), "Next")).inner.clicked() {
                        w.step = 1;
                    }
                    if widgets::ghost(ui, None, "Cancel").clicked() {
                        close = true;
                    }
                }
                1 => {
                    if ui.add_enabled_ui(!w.tabs.is_empty(), |ui| widgets::primary(ui, Some(ph::ARROW_RIGHT), "Next")).inner.clicked() {
                        w.step = 2;
                    }
                    if widgets::secondary(ui, Some(ph::ARROW_LEFT), "Back").clicked() {
                        w.step = 0;
                    }
                    if widgets::ghost(ui, None, "Cancel").clicked() {
                        close = true;
                    }
                }
                _ => {
                    let ready = matches!(w.phase, Phase::Edit) && !self.rl_running && !chosen.is_empty() && (!needs || !w.targets.is_empty());
                    if ui.add_enabled_ui(ready, |ui| widgets::primary(ui, Some(ph::ROCKET_LAUNCH), "Apply")).inner.clicked() {
                        apply = true;
                    }
                    if widgets::secondary(ui, Some(ph::ARROW_LEFT), "Back").clicked() {
                        w.step = 1;
                    }
                    if widgets::ghost(ui, None, "Cancel").clicked() {
                        close = true;
                    }
                }
            });
        });

        if close || (ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !matches!(w.phase, Phase::Closing(_) | Phase::Killing(_))) {
            return None;
        }
        if start_close {
            process::request_close(process::GAME_EXE);
            w.phase = Phase::Closing(Instant::now());
        }
        if force {
            process::force_kill(process::GAME_EXE);
            w.phase = Phase::Killing(Instant::now());
        }
        if apply {
            self.rl_now();
            if self.rl_running {
                w.phase = Phase::Edit;
            } else {
                self.run_apply(&mut w);
            }
        }
        Some(Modal::Apply(w))
    }

    /// Drives the close / force-close waits.
    fn advance_close(&mut self, ctx: &egui::Context, w: &mut ApplyWizard) {
        let (since, limit) = match w.phase {
            Phase::Closing(s) => (s, CLOSE_WAIT),
            Phase::Killing(s) => (s, KILL_WAIT),
            _ => return,
        };
        ctx.request_repaint_after(Duration::from_millis(250));
        self.rl_now();
        if !self.rl_running {
            w.phase = Phase::Edit;
        } else if since.elapsed() > limit {
            w.phase = Phase::Stuck;
        }
    }
}

fn step_accounts(ui: &mut Ui, w: &mut ApplyWizard, accounts: &[Account]) {
    ui.horizontal(|ui| {
        ui.label(bold("Apply to which accounts?", 15.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let all = !accounts.is_empty() && accounts.iter().all(|a| w.targets.contains(&a.id));
            let label = if all { "Select none" } else { "Select all" };
            if ui.add(egui::Button::new(RichText::new(label).color(ACCENT_HOVER)).frame(false)).clicked() {
                if all {
                    w.targets.clear();
                } else {
                    w.targets = accounts.iter().map(|a| a.id.clone()).collect();
                }
            }
        });
    });
    ui.add_space(4.0);
    if !ApplyWizard::needs_accounts(&w.present()) {
        ui.add(egui::Label::new(muted("This preset only contains settings from shared files, so no account has to be chosen.")).wrap());
        return;
    }
    egui::ScrollArea::vertical().max_height(280.0).auto_shrink([false, true]).show(ui, |ui| {
        ui.set_max_width(ui.available_width() - 10.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        for a in accounts {
            let on = w.targets.contains(&a.id);
            let is_source = w.preset.source.as_ref().is_some_and(|s| s.id == a.id);
            if modals::account_row(ui, a, Some((on, false)), is_source).clicked() {
                if on {
                    w.targets.remove(&a.id);
                } else {
                    w.targets.insert(a.id.clone());
                }
            }
        }
        if accounts.is_empty() {
            ui.label(muted("No Rocket League saves were found on this PC."));
        }
    });
}

fn step_tabs(ui: &mut Ui, w: &mut ApplyWizard) {
    ui.label(bold("Which settings?", 15.0));
    ui.add_space(2.0);
    ui.label(muted("Only tabs that are part of this preset are listed."));
    ui.add_space(10.0);
    let present = w.present();
    tab_chips(ui, &mut w.tabs, &present);
    global_note(ui, &w.tabs, &present);
}

fn step_review(ui: &mut Ui, w: &ApplyWizard, accounts: &[Account], running: bool, start_close: &mut bool, force: &mut bool) {
    ui.label(bold("Review", 15.0));
    ui.add_space(8.0);
    let chosen = w.chosen();
    let names: Vec<String> = chosen.iter().map(|t| labels::tab_label(*t).to_string()).collect();
    let targets: Vec<String> = accounts.iter().filter(|a| w.targets.contains(&a.id)).map(labels::account_name).collect();
    let mut lines: Vec<String> = Vec::new();
    let with_accounts = ApplyWizard::needs_accounts(&chosen) && !targets.is_empty();
    if with_accounts {
        let n = targets.len();
        lines.push(format!("Copy {} to {} account{}: {}.", labels::join_and(&names), n, if n == 1 { "" } else { "s" }, targets.join(", ")));
        lines.push("A backup of each account is made first.".into());
    } else {
        lines.push(format!("Copy {} to the shared settings files of this PC.", labels::join_and(&names)));
        lines.push("A backup of each file is made first.".into());
    }
    widgets::panel_frame().inner_margin(Margin::symmetric(16, 14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.add(egui::Label::new(RichText::new(&lines[0]).size(15.0)).wrap());
        ui.label(muted(&lines[1]));
        if with_accounts && chosen.iter().any(|t| t.is_global()) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(ph::GLOBE).color(ACCENT_HOVER));
                ui.add(egui::Label::new(small_muted("Shared files (Video display part, Mouse & keybinds) change for all accounts on this PC.")).wrap());
            });
        }
    });
    ui.add_space(12.0);

    match &w.phase {
        Phase::Closing(_) | Phase::Killing(_) => {
            widgets::banner(ui, Tone::Warn, "Closing Rocket League. Waiting for the game to exit...", |ui| {
                ui.spinner();
            });
        }
        Phase::Stuck => {
            widgets::banner(ui, Tone::Error, "Rocket League did not close. Force closing loses anything the game has not saved yet.", |ui| {
                if widgets::danger(ui, Some(ph::POWER), "Force close").clicked() {
                    *force = true;
                }
            });
        }
        _ if running => {
            widgets::banner(ui, Tone::Warn, "Rocket League is running. It has to be closed first.", |ui| {
                if widgets::secondary(ui, None, "Close Rocket League").clicked() {
                    *start_close = true;
                }
            });
        }
        _ => {}
    }
}

fn result_view(ui: &mut Ui, results: &[AccountResult], accounts: &[Account], close: &mut bool) {
    let failed = results.iter().any(|r| r.error.is_some());
    ui.horizontal(|ui| {
        let (icon, color) = if failed { (ph::WARNING_CIRCLE, WARNING) } else { (ph::CHECK_CIRCLE, SUCCESS) };
        ui.label(RichText::new(icon).size(26.0).color(color));
        ui.label(bold(if failed { "Applied with problems" } else { "Preset applied" }, 20.0));
    });
    ui.add_space(12.0);
    egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
        ui.set_max_width(ui.available_width() - 10.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        for r in results {
            widgets::panel_frame().inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.horizontal(|ui| {
                    let ok = r.error.is_none() && r.tabs.iter().any(|t| t.outcome == Outcome::Applied);
                    let (icon, color) = if ok { (ph::CHECK_CIRCLE, SUCCESS) } else { (ph::X_CIRCLE, DANGER) };
                    ui.label(RichText::new(icon).size(18.0).color(color));
                    ui.label(bold(r.account.as_ref().and_then(|id| accounts.iter().find(|a| &a.id == id)).map_or_else(|| r.label.clone(), labels::account_name), 14.0));
                });
                if let Some(e) = &r.error {
                    ui.add(egui::Label::new(RichText::new(format!("Failed: {e}")).color(DANGER_TEXT)).wrap());
                }
                let applied: Vec<String> = r.tabs.iter().filter(|t| t.outcome == Outcome::Applied).map(|t| format!("{}{}", labels::tab_label(t.tab), if t.ini { " (shared file)" } else { "" })).collect();
                if !applied.is_empty() {
                    ui.horizontal_top(|ui| {
                        ui.add_space(26.0);
                        ui.label(RichText::new(ph::CHECK).color(SUCCESS));
                        ui.add(egui::Label::new(format!("Applied: {}", applied.join(", "))).wrap());
                    });
                }
                for t in &r.tabs {
                    if let Outcome::Skipped(why) = &t.outcome {
                        let part = if t.ini { " (shared file)" } else { "" };
                        ui.horizontal_top(|ui| {
                            ui.add_space(26.0);
                            ui.label(RichText::new(ph::WARNING).color(WARNING));
                            ui.add(egui::Label::new(format!("{}{part} skipped: {why}", labels::tab_label(t.tab))).wrap());
                        });
                    }
                }
                if r.error.is_none() && r.tabs.is_empty() {
                    ui.label(muted("Nothing to apply."));
                }
            });
        }
    });
    footer(ui, |ui| {
        if widgets::primary(ui, None, "Done").clicked() {
            *close = true;
        }
    });
}
