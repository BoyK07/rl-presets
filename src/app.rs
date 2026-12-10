//! Application state and the frame loop. Screens live in `ui/`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::{Duration, Instant};

use eframe::egui::{self, Margin};

use crate::accounts::{self, Account};
use crate::apply::{self, AccountResult};
use crate::backup::BackupEntry;
use crate::env::Env;
use crate::presets::{self, Preset};
use crate::process;
use crate::save::tabs::{Tab, ALL_TABS};
use crate::ui::theme::{self, BG, BORDER, PANEL};
use crate::ui::wizard_apply::{ApplyWizard, Phase};
use crate::ui::wizard_new::NewWizard;

const POLL: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Presets,
    Accounts,
    Backups,
}

pub struct Toast {
    pub text: String,
    pub error: bool,
    /// Set the first frame the toast is shown.
    pub born: Option<f64>,
}

/// Editable copy of the selected preset.
pub struct Editor {
    pub preset: Preset,
    pub dirty: bool,
    pub tab: Tab,
    pub renaming: Option<String>,
    pub edits: HashMap<String, String>,
    pub adding: HashSet<String>,
}

pub enum RestoreTarget {
    Account(String),
    Ini(String),
}

pub struct RestoreReq {
    pub key: String,
    pub target: RestoreTarget,
    pub label: String,
    pub entry: BackupEntry,
}

pub enum Modal {
    New(NewWizard),
    Apply(ApplyWizard),
    ConfirmDelete(String),
    ConfirmSwitch(String),
    Restore(RestoreReq),
    Alias { id: String, text: String },
}

pub struct App {
    pub env: Env,
    pub fatal: Option<String>,
    pub accounts: Vec<Account>,
    pub presets: Vec<Preset>,
    pub page: Page,
    pub ed: Option<Editor>,
    pub modal: Option<Modal>,
    pub toasts: Vec<Toast>,
    pub rl_running: bool,
    /// Dev override (`RLP_SCENE=apply3running`): pretend the game is running.
    pub fake_rl: bool,
    pub last_poll: Instant,
    pub help_open: bool,
    pub backups_focus: Option<String>,
    #[cfg(feature = "screenshot")]
    pub shot: crate::shot::Shot,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        theme::install(&cc.egui_ctx);
        let (env, fatal) = match Env::detect() {
            Ok(e) => (e, None),
            Err(e) => (Env { rl_root: Default::default(), app_data: Default::default() }, Some(e.to_string())),
        };
        let mut app = App {
            env,
            fatal,
            accounts: Vec::new(),
            presets: Vec::new(),
            page: Page::Presets,
            ed: None,
            modal: None,
            toasts: Vec::new(),
            rl_running: false,
            fake_rl: false,
            last_poll: Instant::now() - POLL,
            help_open: false,
            backups_focus: None,
            #[cfg(feature = "screenshot")]
            shot: crate::shot::Shot::from_env(),
        };
        if app.fatal.is_none() {
            app.refresh();
            app.apply_dev_scene();
        }
        app
    }

    pub fn refresh(&mut self) {
        self.accounts = accounts::scan(&self.env);
        self.presets = presets::list(&self.env);
        let sel = self.ed.as_ref().map(|e| e.preset.id.clone());
        if let Some(id) = sel {
            if !self.presets.iter().any(|p| p.id == id) {
                self.ed = None;
            }
        }
        if self.ed.is_none() {
            if let Some(first) = self.presets.first().map(|p| p.id.clone()) {
                self.select(&first);
            }
        }
    }

    pub fn select(&mut self, id: &str) {
        self.ed = self.presets.iter().find(|p| p.id == id).cloned().map(|preset| {
            let tab = ALL_TABS.iter().copied().find(|t| preset.tabs.contains_key(t)).unwrap_or(Tab::Camera);
            Editor { preset, dirty: false, tab, renaming: None, edits: HashMap::new(), adding: HashSet::new() }
        });
    }

    /// Switches preset; with unsaved edits it asks first.
    pub fn request_select(&mut self, id: &str) {
        if self.ed.as_ref().is_some_and(|e| e.preset.id == id) {
            return;
        }
        if self.ed.as_ref().is_some_and(|e| e.dirty) {
            self.modal = Some(Modal::ConfirmSwitch(id.to_string()));
        } else {
            self.select(id);
        }
    }

    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toasts.push(Toast { text: text.into(), error: false, born: None });
    }

    pub fn toast_error(&mut self, text: impl std::fmt::Display) {
        self.toasts.push(Toast { text: text.to_string(), error: true, born: None });
    }

    /// Checks the game process right now.
    pub fn rl_now(&mut self) {
        self.rl_running = self.fake_rl || process::is_running(process::GAME_EXE);
        self.last_poll = Instant::now();
    }

    /// Re-checks every ~2 s.
    pub fn poll_rl(&mut self, ctx: &egui::Context) {
        if self.last_poll.elapsed() >= POLL {
            self.rl_now();
        }
        ctx.request_repaint_after(POLL);
    }

    pub fn open_apply(&mut self) {
        let Some(ed) = &self.ed else { return };
        if ed.dirty {
            return;
        }
        self.modal = Some(Modal::Apply(ApplyWizard::new(ed.preset.clone(), &self.accounts)));
    }

    pub fn run_apply(&mut self, w: &mut ApplyWizard) {
        let accounts: Vec<Account> = self.accounts.iter().filter(|a| w.targets.contains(&a.id)).cloned().collect();
        let tabs: Vec<Tab> = ALL_TABS.iter().copied().filter(|t| w.tabs.contains(t) && w.preset.tabs.contains_key(t)).collect();
        let results: Vec<AccountResult> = apply::apply_preset(&self.env, &w.preset, &accounts, &tabs);
        self.refresh();
        w.phase = Phase::Done(results);
    }

    /// Dev-only: `RLP_PAGE` and `RLP_SCENE` jump straight to a screen for screenshots.
    fn apply_dev_scene(&mut self) {
        let page = std::env::var("RLP_PAGE").unwrap_or_default();
        let scene = std::env::var("RLP_SCENE").unwrap_or_default();
        self.page = match page.as_str() {
            "accounts" => Page::Accounts,
            "backups" => Page::Backups,
            _ => Page::Presets,
        };
        if let Ok(id) = std::env::var("RLP_PRESET") {
            self.select(&id);
        }
        let tab = match scene.as_str() {
            "audio" => Some(Tab::Audio),
            "gameplay" => Some(Tab::Gameplay),
            "controls" => Some(Tab::Controls),
            "chat" => Some(Tab::Chat),
            "video" => Some(Tab::Video),
            "input" => Some(Tab::Input),
            "camera" | "dirty" => Some(Tab::Camera),
            _ => None,
        };
        if let (Some(t), Some(ed)) = (tab, self.ed.as_mut()) {
            ed.tab = t;
        }
        if scene == "dirty" {
            if let Some(ed) = self.ed.as_mut() {
                if let Some(data) = ed.preset.tabs.get_mut(&Tab::Camera) {
                    if let Some(obj) = data.objects.first_mut() {
                        if let Some(p) = crate::schema::get_mut(&mut obj.props, &["Camera".to_string(), "FOV".to_string()]) {
                            p.value = crate::save::codec::Value::Float(105.0);
                            ed.dirty = true;
                        }
                    }
                }
            }
        }
        if self.page == Page::Backups && scene == "open" {
            self.backups_focus = crate::backup::keys(&self.env).into_iter().find(|k| k.starts_with("steam-"));
        }
        let first_account = self.accounts.first().map(|a| a.id.clone());
        match scene.as_str() {
            "new1" => self.modal = Some(Modal::New(NewWizard::new(None, &self.accounts))),
            "new2" => self.modal = Some(Modal::New(NewWizard::new(first_account, &self.accounts))),
            "apply1" | "apply2" | "apply3" | "apply3running" | "result" => {
                self.open_apply();
                if let Some(Modal::Apply(w)) = self.modal.as_mut() {
                    w.targets = self.accounts.iter().skip(1).take(2).map(|a| a.id.clone()).collect();
                    match scene.as_str() {
                        "apply1" => w.step = 0,
                        "apply2" => w.step = 1,
                        _ => w.step = 2,
                    }
                }
                if scene == "apply3running" {
                    self.fake_rl = true;
                }
                if scene == "result" {
                    if let Some(Modal::Apply(mut w)) = self.modal.take() {
                        self.run_apply(&mut w);
                        self.modal = Some(Modal::Apply(w));
                    }
                }
            }
            _ => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(msg) = &self.fatal {
            ui.label(format!("Could not resolve the Documents or AppData folder: {msg}"));
            return;
        }
        self.poll_rl(&ctx);
        #[cfg(feature = "screenshot")]
        self.shot.tick(&ctx);

        egui::Panel::top("header").exact_size(56.0).resizable(false).frame(egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(20, 0))).show(ui, |ui| self.header(ui));
        egui::Panel::left("nav").exact_size(200.0).resizable(false).frame(egui::Frame::new().fill(PANEL).inner_margin(Margin::same(12))).show(ui, |ui| self.nav(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(Margin::same(24))).show(ui, |ui| match self.page {
            Page::Presets => self.presets_page(ui),
            Page::Accounts => self.accounts_page(ui),
            Page::Backups => self.backups_page(ui),
        });

        if let Some(m) = self.modal.take() {
            self.modal = self.show_modal(&ctx, m);
        }
        self.show_help(&ctx);
        self.show_toasts(&ctx);
        let _ = BORDER;
    }
}

pub fn tab_set(preset: &Preset) -> BTreeSet<Tab> {
    preset.tabs.keys().copied().collect()
}
