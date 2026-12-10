use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Color32, RichText};

use crate::accounts::{self, Account};
use crate::apply::{self, AccountResult, Outcome};
use crate::env::Env;
use crate::presets::{self, Preset};
use crate::process;
use crate::save::codec::{Array, Prop, StructBody, Value};
use crate::save::tabs::{PresetObject, Tab, ALL_TABS};
use crate::schema;

const CLOSE_WAIT: Duration = Duration::from_secs(15);
const KILL_WAIT: Duration = Duration::from_secs(5);
const INI_FILES: [&str; 2] = ["TASystemSettings.ini", "TAInput.ini"];

#[derive(Clone)]
struct PendingApply {
    preset: Preset,
    accounts: Vec<Account>,
    tabs: Vec<Tab>,
}

enum Modal {
    Snapshot { account: String, name: String, tabs: BTreeSet<Tab> },
    Alias { id: String, text: String },
    ConfirmDelete(String),
    ConfirmRestoreAccount(String),
    ConfirmRestoreIni(&'static str),
    RlOpen(PendingApply),
    RlClosing(PendingApply, Instant),
    RlStuck(PendingApply),
    RlKilling(PendingApply, Instant),
    Results(Vec<AccountResult>),
    Message(String),
}

pub struct App {
    env: Option<Env>,
    accounts: Vec<Account>,
    presets: Vec<Preset>,
    selected: Option<String>,
    /// Editable copy of the selected preset.
    working: Option<Preset>,
    dirty: bool,
    rename_text: String,
    edits: HashMap<String, String>,
    target_accounts: BTreeSet<String>,
    apply_tabs: BTreeSet<Tab>,
    modal: Option<Modal>,
    status: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let env = Env::detect().ok();
        let mut app = App {
            env,
            accounts: Vec::new(),
            presets: Vec::new(),
            selected: None,
            working: None,
            dirty: false,
            rename_text: String::new(),
            edits: HashMap::new(),
            target_accounts: BTreeSet::new(),
            apply_tabs: BTreeSet::new(),
            modal: None,
            status: String::new(),
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        let Some(env) = &self.env else { return };
        self.accounts = accounts::scan(env);
        self.presets = presets::list(env);
        let ids: BTreeSet<String> = self.accounts.iter().map(|a| a.id.clone()).collect();
        self.target_accounts.retain(|a| ids.contains(a));
        if let Some(sel) = self.selected.clone() {
            if !self.presets.iter().any(|p| p.id == sel) {
                self.select(None);
            }
        }
    }

    fn select(&mut self, id: Option<String>) {
        self.selected = id;
        self.working = self.selected.as_ref().and_then(|id| self.presets.iter().find(|p| &p.id == id).cloned());
        self.dirty = false;
        self.edits.clear();
        self.rename_text = self.working.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        self.apply_tabs = self.working.as_ref().map(|p| p.tabs.keys().copied().collect()).unwrap_or_default();
    }

    fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    fn fail(&mut self, e: impl std::fmt::Display) {
        self.modal = Some(Modal::Message(e.to_string()));
    }

    // ------------------------------------------------------------ apply flow

    fn begin_apply(&mut self) {
        let Some(preset) = self.working.clone() else { return };
        let accounts: Vec<Account> = self.accounts.iter().filter(|a| self.target_accounts.contains(&a.id)).cloned().collect();
        let tabs: Vec<Tab> = ALL_TABS.iter().copied().filter(|t| self.apply_tabs.contains(t) && preset.tabs.contains_key(t)).collect();
        let pending = PendingApply { preset, accounts, tabs };
        if process::is_running(process::GAME_EXE) {
            self.modal = Some(Modal::RlOpen(pending));
        } else {
            self.run_apply(pending);
        }
    }

    fn run_apply(&mut self, p: PendingApply) {
        let Some(env) = &self.env else { return };
        let results = apply::apply_preset(env, &p.preset, &p.accounts, &p.tabs);
        self.refresh();
        self.modal = Some(Modal::Results(results));
    }

    // ------------------------------------------------------------ modals

    fn show_modal(&mut self, ctx: &egui::Context, modal: Modal) -> Option<Modal> {
        let id = egui::Id::NULL.with("app_modal");
        match modal {
            Modal::Snapshot { account, mut name, mut tabs } => {
                let acc_name = self.account(&account).map(|a| a.display_name()).unwrap_or_default();
                let mut action = 0; // 1 create, 2 cancel
                egui::Modal::new(id).show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.heading("New preset");
                    ui.label(format!("Snapshot of the settings of {acc_name}."));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut name).desired_width(260.0));
                    });
                    ui.add_space(6.0);
                    ui.label("Settings to include");
                    for t in ALL_TABS {
                        let mut on = tabs.contains(&t);
                        if ui.checkbox(&mut on, t.label()).changed() {
                            if on {
                                tabs.insert(t);
                            } else {
                                tabs.remove(&t);
                            }
                        }
                        if t.is_global() && on {
                            ui.label(RichText::new("   Global part is read from this PC's ini file.").weak().small());
                        }
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!name.trim().is_empty() && !tabs.is_empty(), egui::Button::new("Create")).clicked() {
                            action = 1;
                        }
                        if ui.button("Cancel").clicked() {
                            action = 2;
                        }
                    });
                });
                match action {
                    1 => {
                        self.create_preset(&account, &name, &tabs);
                        self.modal.take().or(None)
                    }
                    2 => None,
                    _ => Some(Modal::Snapshot { account, name, tabs }),
                }
            }
            Modal::Alias { id: acc, mut text } => {
                let mut action = 0;
                egui::Modal::new(id).show(ctx, |ui| {
                    ui.set_width(320.0);
                    ui.heading("Account alias");
                    ui.label("Shown instead of the detected name. Leave empty to remove.");
                    ui.add(egui::TextEdit::singleline(&mut text).desired_width(280.0));
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            action = 1;
                        }
                        if ui.button("Cancel").clicked() {
                            action = 2;
                        }
                    });
                });
                match action {
                    1 => {
                        if let Some(env) = &self.env {
                            if let Err(e) = accounts::set_alias(env, &acc, &text) {
                                return Some(Modal::Message(e.to_string()));
                            }
                        }
                        self.refresh();
                        None
                    }
                    2 => None,
                    _ => Some(Modal::Alias { id: acc, text }),
                }
            }
            Modal::ConfirmDelete(pid) => {
                let name = self.presets.iter().find(|p| p.id == pid).map(|p| p.name.clone()).unwrap_or_default();
                match confirm(ctx, id, "Delete preset", &format!("Delete preset \"{name}\"? This cannot be undone."), "Delete") {
                    Some(true) => {
                        if let Some(env) = &self.env {
                            if let Err(e) = presets::delete(env, &pid) {
                                return Some(Modal::Message(e.to_string()));
                            }
                        }
                        self.select(None);
                        self.refresh();
                        None
                    }
                    Some(false) => None,
                    None => Some(Modal::ConfirmDelete(pid)),
                }
            }
            Modal::ConfirmRestoreAccount(aid) => {
                let name = self.account(&aid).map(|a| a.display_name()).unwrap_or_default();
                match confirm(ctx, id, "Restore backup", &format!("Replace the current save of {name} with its newest backup?"), "Restore") {
                    Some(true) => {
                        if process::is_running(process::GAME_EXE) {
                            return Some(Modal::Message("Close Rocket League before restoring a backup.".into()));
                        }
                        let result = match (&self.env, self.account(&aid)) {
                            (Some(env), Some(acc)) => apply::restore_account(env, acc),
                            _ => Ok(()),
                        };
                        self.refresh();
                        Some(match result {
                            Ok(()) => Modal::Message(format!("Restored the newest backup of {name}.")),
                            Err(e) => Modal::Message(e.to_string()),
                        })
                    }
                    Some(false) => None,
                    None => Some(Modal::ConfirmRestoreAccount(aid)),
                }
            }
            Modal::ConfirmRestoreIni(file) => match confirm(ctx, id, "Restore backup", &format!("Replace {file} with its newest backup?"), "Restore") {
                Some(true) => {
                    if process::is_running(process::GAME_EXE) {
                        return Some(Modal::Message("Close Rocket League before restoring a backup.".into()));
                    }
                    let result = self.env.as_ref().map(|env| apply::restore_ini(env, file)).unwrap_or(Ok(()));
                    Some(match result {
                        Ok(()) => Modal::Message(format!("Restored the newest backup of {file}.")),
                        Err(e) => Modal::Message(e.to_string()),
                    })
                }
                Some(false) => None,
                None => Some(Modal::ConfirmRestoreIni(file)),
            },
            Modal::RlOpen(p) => match confirm(ctx, id, "Rocket League is open", "Rocket League is open. Close it?", "Close it") {
                Some(true) => {
                    process::request_close(process::GAME_EXE);
                    Some(Modal::RlClosing(p, Instant::now()))
                }
                Some(false) => None,
                None => Some(Modal::RlOpen(p)),
            },
            Modal::RlClosing(p, since) => {
                ctx.request_repaint_after(Duration::from_millis(250));
                if !process::is_running(process::GAME_EXE) {
                    self.run_apply(p);
                    return self.modal.take();
                }
                if since.elapsed() > CLOSE_WAIT {
                    return Some(Modal::RlStuck(p));
                }
                let mut cancel = false;
                egui::Modal::new(id).show(ctx, |ui| {
                    ui.heading("Closing Rocket League");
                    ui.label("Waiting for the game to exit...");
                    cancel = ui.button("Cancel").clicked();
                });
                if cancel {
                    None
                } else {
                    Some(Modal::RlClosing(p, since))
                }
            }
            Modal::RlStuck(p) => match confirm(
                ctx,
                id,
                "Rocket League did not close",
                "The game is still running. Force close it? Anything the game has not saved yet is lost.",
                "Force close",
            ) {
                Some(true) => {
                    process::force_kill(process::GAME_EXE);
                    Some(Modal::RlKilling(p, Instant::now()))
                }
                Some(false) => None,
                None => Some(Modal::RlStuck(p)),
            },
            Modal::RlKilling(p, since) => {
                ctx.request_repaint_after(Duration::from_millis(250));
                if !process::is_running(process::GAME_EXE) {
                    self.run_apply(p);
                    return self.modal.take();
                }
                if since.elapsed() > KILL_WAIT {
                    return Some(Modal::Message("Rocket League is still running. Nothing was changed.".into()));
                }
                egui::Modal::new(id).show(ctx, |ui| {
                    ui.label("Waiting for the game process to end...");
                });
                Some(Modal::RlKilling(p, since))
            }
            Modal::Results(results) => {
                let mut close = false;
                egui::Modal::new(id).show(ctx, |ui| {
                    ui.set_width(460.0);
                    ui.heading("Apply result");
                    egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                        for r in &results {
                            ui.label(RichText::new(&r.label).strong());
                            if let Some(e) = &r.error {
                                ui.colored_label(Color32::LIGHT_RED, format!("  Failed: {e}"));
                            }
                            for t in &r.tabs {
                                let part = if t.ini { " (ini)" } else { "" };
                                match &t.outcome {
                                    Outcome::Applied => ui.colored_label(Color32::LIGHT_GREEN, format!("  {}{part}: applied", t.tab.label())),
                                    Outcome::Skipped(why) => ui.colored_label(Color32::YELLOW, format!("  {}{part}: skipped, {why}", t.tab.label())),
                                };
                            }
                            if r.error.is_none() && r.tabs.is_empty() {
                                ui.label("  Nothing to apply.");
                            }
                            ui.add_space(4.0);
                        }
                    });
                    close = ui.button("Close").clicked();
                });
                if close {
                    None
                } else {
                    Some(Modal::Results(results))
                }
            }
            Modal::Message(text) => {
                let mut close = false;
                egui::Modal::new(id).show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.label(&text);
                    close = ui.button("OK").clicked();
                });
                if close {
                    None
                } else {
                    Some(Modal::Message(text))
                }
            }
        }
    }

    fn create_preset(&mut self, account: &str, name: &str, tabs: &BTreeSet<Tab>) {
        let (Some(env), Some(acc)) = (&self.env, self.account(account)) else { return };
        let tabs_vec: Vec<Tab> = tabs.iter().copied().collect();
        let result = presets::snapshot(env, &acc.path, &tabs_vec).and_then(|(data, warnings)| {
            if data.is_empty() {
                return Err(crate::error::Error::other(format!("Nothing could be read. {}", warnings.join(" "))));
            }
            presets::create(env, name, data).map(|p| (p, warnings))
        });
        match result {
            Ok((p, warnings)) => {
                self.refresh();
                self.select(Some(p.id));
                self.modal = if warnings.is_empty() { None } else { Some(Modal::Message(format!("Preset created, but some parts were skipped:\n{}", warnings.join("\n")))) };
            }
            Err(e) => self.fail(e),
        }
    }

    // ------------------------------------------------------------ panels

    fn accounts_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Accounts");
            if ui.small_button("Refresh").clicked() {
                self.refresh();
            }
        });
        if self.accounts.is_empty() {
            ui.label("No Rocket League saves found.");
        }
        let mut snapshot_of = None;
        let mut alias_of = None;
        let mut restore_of = None;
        egui::ScrollArea::vertical().id_salt("accounts").max_height(ui.available_height() - 90.0).show(ui, |ui| {
            for a in &self.accounts {
                ui.group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let mut on = self.target_accounts.contains(&a.id);
                        if ui.checkbox(&mut on, "").on_hover_text("Apply presets to this account").changed() {
                            if on {
                                self.target_accounts.insert(a.id.clone());
                            } else {
                                self.target_accounts.remove(&a.id);
                            }
                        }
                        let badge = match a.platform {
                            crate::env::Platform::Steam => RichText::new(" Steam ").background_color(Color32::from_rgb(40, 70, 110)),
                            crate::env::Platform::Epic => RichText::new(" Epic ").background_color(Color32::from_rgb(70, 70, 70)),
                        };
                        ui.label(badge);
                        ui.label(RichText::new(a.display_name()).strong());
                    });
                    ui.label(RichText::new(format!("Last saved {}", ago(a.modified))).weak().small());
                    ui.horizontal(|ui| {
                        if ui.small_button("Snapshot").on_hover_text("Create a preset from this account").clicked() {
                            snapshot_of = Some(a.id.clone());
                        }
                        if ui.small_button("Alias").clicked() {
                            alias_of = Some((a.id.clone(), a.alias.clone().unwrap_or_default()));
                        }
                        if ui.small_button("Restore backup").clicked() {
                            restore_of = Some(a.id.clone());
                        }
                    });
                });
            }
        });
        ui.separator();
        ui.label(RichText::new("Global ini backups").small());
        ui.horizontal_wrapped(|ui| {
            for f in INI_FILES {
                if ui.small_button(format!("Restore {f}")).clicked() {
                    self.modal = Some(Modal::ConfirmRestoreIni(f));
                }
            }
        });
        if let Some(id) = snapshot_of {
            let name = self.account(&id).map(|a| format!("{} settings", a.display_name())).unwrap_or_default();
            self.modal = Some(Modal::Snapshot { account: id, name, tabs: ALL_TABS.into_iter().collect() });
        }
        if let Some((id, text)) = alias_of {
            self.modal = Some(Modal::Alias { id, text });
        }
        if let Some(id) = restore_of {
            self.modal = Some(Modal::ConfirmRestoreAccount(id));
        }
    }

    fn presets_list(&mut self, ui: &mut egui::Ui) {
        ui.heading("Presets");
        if self.presets.is_empty() {
            ui.label("No presets yet. Use Snapshot on an account.");
        }
        let mut pick = None;
        if self.dirty {
            ui.label(RichText::new("Save or discard changes to switch.").small().weak());
        }
        ui.add_enabled_ui(!self.dirty, |ui| egui::ScrollArea::vertical().id_salt("presets").show(ui, |ui| {
            for p in &self.presets {
                let sel = self.selected.as_deref() == Some(&p.id);
                if ui.selectable_label(sel, &p.name).clicked() && !sel {
                    pick = Some(p.id.clone());
                }
            }
        }));
        if let Some(id) = pick {
            self.select(Some(id));
        }
    }

    fn detail(&mut self, ui: &mut egui::Ui) {
        let Some(preset) = self.working.as_mut() else {
            ui.label("Select a preset.");
            return;
        };
        let (mut delete, mut duplicate, mut rename, mut discard, mut save) = (false, false, false, false, false);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.rename_text).desired_width(220.0));
            rename = ui.add_enabled(!self.dirty, egui::Button::new("Rename")).clicked();
            duplicate = ui.add_enabled(!self.dirty, egui::Button::new("Duplicate")).clicked();
            delete = ui.button("Delete").clicked();
        });
        if self.dirty {
            ui.horizontal(|ui| {
                ui.colored_label(Color32::YELLOW, "Unsaved changes");
                save = ui.button("Save changes").clicked();
                discard = ui.button("Discard").clicked();
            });
        }
        ui.separator();
        let mut changed = false;
        egui::ScrollArea::vertical().id_salt("detail").show(ui, |ui| {
            let key = preset.id.clone();
            for (tab, data) in preset.tabs.iter_mut() {
                egui::CollapsingHeader::new(RichText::new(tab.label()).strong()).id_salt((&key, *tab)).show(ui, |ui| {
                    if tab.is_global() {
                        ui.label(RichText::new("Applies to all accounts on this PC.").italics());
                    }
                    for (oi, obj) in data.objects.iter_mut().enumerate() {
                        draw_object(ui, &mut self.edits, &mut changed, &format!("{key}/{tab:?}/{oi}"), obj);
                    }
                    if let Some(lines) = &mut data.ini {
                        draw_ini(ui, &mut changed, lines, &format!("{key}/{tab:?}"));
                    }
                });
            }
        });
        self.dirty |= changed;
        let Some(env) = self.env.clone() else { return };
        let preset = preset.clone();
        if save {
            match presets::store(&env, &preset) {
                Ok(()) => {
                    self.dirty = false;
                    self.presets = presets::list(&env);
                }
                Err(e) => self.fail(e),
            }
        }
        if discard {
            let id = self.selected.clone();
            self.select(id);
        }
        if rename {
            let mut p = preset.clone();
            match presets::rename(&env, &mut p, &self.rename_text) {
                Ok(()) => {
                    // rename stored the whole working copy, so unsaved edits are saved too
                    self.dirty = false;
                    self.refresh();
                    self.select(Some(p.id));
                }
                Err(e) => self.fail(e),
            }
        }
        if duplicate {
            match presets::duplicate(&env, &preset) {
                Ok(p) => {
                    self.refresh();
                    self.select(Some(p.id));
                }
                Err(e) => self.fail(e),
            }
        }
        if delete {
            self.modal = Some(Modal::ConfirmDelete(preset.id.clone()));
        }
    }

    fn apply_bar(&mut self, ui: &mut egui::Ui) {
        let Some(preset) = &self.working else {
            ui.label("Apply: select a preset first.");
            return;
        };
        let present: Vec<Tab> = ALL_TABS.iter().copied().filter(|t| preset.tabs.contains_key(t)).collect();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Apply \"{}\" to the checked accounts:", preset.name)).strong());
            let mut all = present.iter().all(|t| self.apply_tabs.contains(t));
            if ui.checkbox(&mut all, "All").changed() {
                if all {
                    self.apply_tabs.extend(present.iter().copied());
                } else {
                    self.apply_tabs.clear();
                }
            }
            for t in &present {
                let mut on = self.apply_tabs.contains(t);
                if ui.checkbox(&mut on, t.label()).changed() {
                    if on {
                        self.apply_tabs.insert(*t);
                    } else {
                        self.apply_tabs.remove(t);
                    }
                }
            }
        });
        let chosen: Vec<Tab> = present.iter().copied().filter(|t| self.apply_tabs.contains(t)).collect();
        let needs_account = chosen.iter().any(|t| !t.objects().is_empty());
        let has_global = chosen.iter().any(|t| t.is_global());
        let can = !chosen.is_empty() && (!needs_account || !self.target_accounts.is_empty()) && !self.dirty;
        ui.horizontal(|ui| {
            if ui.add_enabled(can, egui::Button::new("Apply")).clicked() {
                self.begin_apply();
            }
            if self.dirty {
                ui.label("Save or discard your changes first.");
            } else if needs_account && self.target_accounts.is_empty() {
                ui.label("Check at least one account.");
            }
            if has_global {
                ui.label(RichText::new("Video and ini parts change shared files for all accounts on this PC.").weak().small());
            }
        });
    }
}

fn confirm(ctx: &egui::Context, id: egui::Id, title: &str, text: &str, yes: &str) -> Option<bool> {
    let mut out = None;
    egui::Modal::new(id).show(ctx, |ui| {
        ui.set_width(360.0);
        ui.heading(title);
        ui.label(text);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(yes).clicked() {
                out = Some(true);
            }
            if ui.button("Cancel").clicked() {
                out = Some(false);
            }
        });
    });
    out
}

fn ago(t: SystemTime) -> String {
    let secs = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        _ => format!("{} days ago", secs / 86_400),
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.env.is_none() {
            ui.label("Could not resolve the Documents or AppData folder.");
            return;
        }
        let ctx = ui.ctx().clone();
        egui::Panel::left("accounts_panel").default_size(300.0).min_size(240.0).show(ui, |ui| self.accounts_panel(ui));
        egui::Panel::bottom("apply_panel").show(ui, |ui| self.apply_bar(ui));
        egui::Panel::left("presets_panel").default_size(190.0).min_size(140.0).show(ui, |ui| self.presets_list(ui));
        egui::CentralPanel::default().show(ui, |ui| self.detail(ui));
        if let Some(m) = self.modal.take() {
            self.modal = self.show_modal(&ctx, m);
        }
        let _ = &self.status;
    }
}

// ---------------------------------------------------------------- property editor

fn draw_object(ui: &mut egui::Ui, edits: &mut HashMap<String, String>, changed: &mut bool, key: &str, obj: &mut PresetObject) {
    ui.label(RichText::new(&obj.suffix).weak());
    egui::Grid::new(format!("grid/{key}")).num_columns(2).striped(true).show(ui, |ui| {
        draw_props(ui, edits, changed, key, "", &mut obj.props);
    });
    let absent: Vec<&schema::Entry> = schema::entries().iter().filter(|e| e.obj == obj.suffix && !schema::exists(&obj.props, &e.path)).collect();
    if absent.is_empty() {
        return;
    }
    let mut to_set = None;
    egui::CollapsingHeader::new(format!("Game default, not stored ({})", absent.len())).id_salt(format!("absent/{key}")).show(ui, |ui| {
        egui::Grid::new(format!("absent_grid/{key}")).num_columns(3).striped(true).show(ui, |ui| {
            for e in &absent {
                let k = format!("new/{key}/{}", e.label());
                ui.label(e.label());
                let buf = edits.entry(k.clone()).or_default();
                let valid = buf.is_empty() || schema::parse_value(e, buf).is_some();
                let hint = match (e.kind.as_str(), &e.enum_name) {
                    ("enum", Some(n)) => format!("{n} value"),
                    (k, _) => k.to_string(),
                };
                let mut te = egui::TextEdit::singleline(buf).desired_width(160.0).hint_text(hint);
                if !valid {
                    te = te.text_color(Color32::LIGHT_RED);
                }
                ui.add(te);
                let parsed = schema::parse_value(e, buf);
                if ui.add_enabled(parsed.is_some(), egui::Button::new("Set value")).clicked() {
                    to_set = parsed.map(|v| ((*e).clone(), v, k));
                }
                ui.end_row();
            }
        });
    });
    if let Some((e, v, k)) = to_set {
        schema::insert(&mut obj.props, &e, v);
        edits.remove(&k);
        *changed = true;
    }
}

fn draw_props(ui: &mut egui::Ui, edits: &mut HashMap<String, String>, changed: &mut bool, key: &str, prefix: &str, props: &mut [Prop]) {
    for p in props.iter_mut() {
        let label = if p.index != 0 { format!("{prefix}{}[{}]", p.name, p.index) } else { format!("{prefix}{}", p.name) };
        let k = format!("{key}/{label}");
        if let Value::Struct { body: StructBody::Props(inner), .. } = &mut p.value {
            draw_props(ui, edits, changed, key, &format!("{label}."), inner);
            continue;
        }
        ui.label(&label);
        let before = *changed;
        match &mut p.value {
            Value::Bool(b) => {
                if ui.checkbox(b, "").changed() {
                    *changed = true;
                }
            }
            Value::Int(v) => {
                if let Some(n) = edit_text(ui, edits, &k, v.to_string(), |s| s.trim().parse::<i32>().ok()) {
                    *v = n;
                    *changed = true;
                }
            }
            Value::QWord(v) => {
                if let Some(n) = edit_text(ui, edits, &k, v.to_string(), |s| s.trim().parse::<u64>().ok()) {
                    *v = n;
                    *changed = true;
                }
            }
            Value::Float(v) => {
                if let Some(n) = edit_text(ui, edits, &k, v.to_string(), |s| s.trim().parse::<f32>().ok().filter(|f| f.is_finite())) {
                    *v = n;
                    *changed = true;
                }
            }
            Value::Str(Some(s)) | Value::Name(Some(s)) => {
                if let Some(n) = edit_text(ui, edits, &k, s.clone(), |t| Some(t.to_string())) {
                    *s = n;
                    *changed = true;
                }
            }
            Value::Str(None) | Value::Name(None) => {
                ui.label("(null)");
            }
            Value::Byte { enum_name, byte, text } => {
                if enum_name == "None" {
                    if let Some(n) = edit_text(ui, edits, &k, byte.to_string(), |s| s.trim().parse::<u8>().ok()) {
                        *byte = n;
                        *changed = true;
                    }
                } else if let Some(t) = text {
                    if let Some(n) = edit_text(ui, edits, &k, t.clone(), |s| (!s.trim().is_empty()).then(|| s.trim().to_string())) {
                        *t = n;
                        *changed = true;
                    }
                }
            }
            Value::Object(i) => {
                ui.label(format!("object #{i}"));
            }
            Value::Struct { body: StructBody::Raw(b), .. } => {
                ui.label(format!("raw, {} bytes", b.len()));
            }
            Value::Struct { .. } => {}
            Value::Array(a) => draw_array(ui, &k, a),
        }
        if *changed && !before {
            p.size = None;
        }
        ui.end_row();
    }
}

fn edit_text<T>(ui: &mut egui::Ui, edits: &mut HashMap<String, String>, key: &str, shown: String, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
    let buf = edits.entry(key.to_string()).or_insert(shown);
    let valid = parse(buf).is_some();
    let mut te = egui::TextEdit::singleline(buf).desired_width(200.0);
    if !valid {
        te = te.text_color(Color32::LIGHT_RED);
    }
    let r = ui.add(te);
    if r.changed() {
        return parse(buf);
    }
    None
}

fn draw_array(ui: &mut egui::Ui, key: &str, a: &mut Array) {
    if a.is_empty() {
        ui.label("[] (empty)");
        return;
    }
    egui::CollapsingHeader::new(format!("{} items (view only)", a.len())).id_salt(key).show(ui, |ui| match a {
        Array::Int(v) => {
            ui.monospace(v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "));
        }
        Array::Byte(v) => {
            ui.monospace(v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "));
        }
        Array::QWord(v) => {
            ui.monospace(v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "));
        }
        Array::Str(v) => {
            for s in v {
                ui.monospace(s.as_deref().unwrap_or("(null)"));
            }
        }
        Array::Struct(items) => {
            for (i, props) in items.iter().take(400).enumerate() {
                ui.monospace(format!("{i}: {}", summarize(props)));
            }
        }
        Array::StructClass(items) => {
            for (i, (class, props)) in items.iter().take(400).enumerate() {
                ui.monospace(format!("{i}: {class} {}", summarize(props)));
            }
        }
        Array::Raw { bytes, .. } => {
            ui.label(format!("raw, {} bytes", bytes.len()));
        }
        Array::Empty => {}
    });
}

fn summarize(props: &[Prop]) -> String {
    props.iter().map(|p| format!("{}={}", p.name, short(&p.value))).collect::<Vec<_>>().join(", ")
}

fn short(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Int(i) | Value::Object(i) => i.to_string(),
        Value::QWord(q) => q.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Str(s) | Value::Name(s) => s.clone().unwrap_or_default(),
        Value::Byte { enum_name, byte, text } => {
            if enum_name == "None" {
                byte.to_string()
            } else {
                text.clone().unwrap_or_default()
            }
        }
        Value::Struct { body: StructBody::Props(p), .. } => format!("{{{}}}", summarize(p)),
        Value::Struct { .. } => "raw".into(),
        Value::Array(a) => format!("[{} items]", a.len()),
    }
}

fn draw_ini(ui: &mut egui::Ui, changed: &mut bool, lines: &mut [String], key: &str) {
    ui.label(format!("{} lines. Edit a line directly; applying replaces only this section of the file.", lines.len()));
    let row_h = ui.text_style_height(&egui::TextStyle::Monospace) + 6.0;
    egui::ScrollArea::vertical().id_salt(format!("ini/{key}")).max_height(320.0).auto_shrink([false, true]).show_rows(ui, row_h, lines.len(), |ui, range| {
        for i in range {
            let r = ui.add(egui::TextEdit::singleline(&mut lines[i]).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
            if r.changed() {
                *changed = true;
            }
        }
    });
}
