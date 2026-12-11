//! Application state and the frame loop. Screens live in `ui/`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use eframe::egui::{self, Margin};

use crate::accounts::{self, Account, SyncReport};
use crate::apply::{self, AccountResult};
use crate::backup::BackupEntry;
use crate::env::Env;
use crate::net::{FakeFetcher, HttpFetcher, NameFetcher, NoFetcher};
use crate::presets::{self, Preset};
use crate::process;
use crate::save::tabs::{Tab, ALL_TABS};
use crate::ui::theme::{self, BG, PANEL};
use crate::ui::wizard_apply::{ApplyWizard, Phase};
use crate::ui::wizard_new::NewWizard;

type SyncResult = (Vec<Account>, SyncReport);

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
    /// Result of the background game-process check, when one is running.
    poll_rx: Option<mpsc::Receiver<bool>>,
    pub help_open: bool,
    pub backups_focus: Option<String>,
    /// Backup listing per target, read once per visit to the Backups page and after every change.
    pub backups_cache: Option<Vec<(String, Vec<BackupEntry>)>>,
    pub fetcher: Arc<dyn NameFetcher>,
    /// Running name sync: result channel and whether to toast even when nothing changed.
    pub sync_rx: Option<(mpsc::Receiver<SyncResult>, bool)>,
    pub ctx: egui::Context,
    pub stats: crate::framestats::FrameStats,
    #[cfg(feature = "screenshot")]
    pub shot: crate::shot::Shot,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        theme::install(&cc.egui_ctx);
        let (env, fatal) = match Env::detect() {
            Ok(e) => (e, None),
            Err(e) => (Env::new(Default::default(), Default::default()), Some(e.to_string())),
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
            last_poll: Instant::now(),
            poll_rx: None,
            help_open: false,
            backups_focus: None,
            backups_cache: None,
            // dev override: `RLP_FAKE_STEAM=<id>=<name>;...` answers the Steam lookups without network
            fetcher: match std::env::var("RLP_FAKE_STEAM") {
                Ok(spec) => Arc::new(FakeFetcher::from_spec(&spec)),
                // dev runs with redirected roots never touch the network
                Err(_) if std::env::var_os("RLP_RL_ROOT").is_some() && std::env::var_os("RLP_DATA_DIR").is_some() => Arc::new(NoFetcher),
                Err(_) => Arc::new(HttpFetcher),
            },
            sync_rx: None,
            ctx: cc.egui_ctx.clone(),
            stats: crate::framestats::FrameStats::from_env(),
            #[cfg(feature = "screenshot")]
            shot: crate::shot::Shot::from_env(),
        };
        app.rl_now();
        if app.fatal.is_none() {
            app.refresh();
            app.apply_dev_scene();
            // screenshots stay deterministic: the `synced` scene runs its own sync
            if !cfg!(feature = "screenshot") || std::env::var_os("RLP_SCREENSHOT").is_none() {
                app.start_sync(false);
            }
        }
        app
    }

    pub fn refresh(&mut self) {
        self.backups_cache = None;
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

    pub fn syncing(&self) -> bool {
        self.sync_rx.is_some()
    }

    /// Re-reads all account names, Steam profiles included, on a background thread.
    /// `announce`: toast the result even when nothing changed (the button; the start-up sync stays quiet).
    pub fn start_sync(&mut self, announce: bool) {
        if self.syncing() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (env, fetcher, ctx) = (self.env.clone(), self.fetcher.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(accounts::sync_names(&env, fetcher.as_ref()));
            ctx.request_repaint();
        });
        self.sync_rx = Some((rx, announce));
    }

    pub fn poll_sync(&mut self) {
        let Some((rx, announce)) = &self.sync_rx else { return };
        let announce = *announce;
        match rx.try_recv() {
            Ok((accounts, report)) => {
                self.sync_rx = None;
                self.finish_sync(accounts, &report, announce);
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.sync_rx = None;
                if announce {
                    self.toast_error("Name sync failed.");
                }
            }
        }
    }

    fn finish_sync(&mut self, accounts: Vec<Account>, report: &SyncReport, announce: bool) {
        self.accounts = accounts;
        // an alias saved while the sync ran must not be rolled back in the list
        let file = accounts::AccountsFile::load(&self.env);
        for a in &mut self.accounts {
            a.alias = file.aliases.get(&a.id).cloned();
        }
        if announce || !report.updated.is_empty() {
            self.toast(sync_summary(report));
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
        self.poll_rx = None;
        self.rl_running = self.fake_rl || process::is_running(process::GAME_EXE);
        self.last_poll = Instant::now();
    }

    /// Re-checks every ~2 s. The process snapshot takes several ms, so it runs off the UI thread
    /// (a hitch there shows up as a stutter while scrolling).
    pub fn poll_rl(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.poll_rx {
            match rx.try_recv() {
                Ok(running) => {
                    self.rl_running = self.fake_rl || running;
                    self.poll_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.poll_rx = None,
            }
        }
        if self.poll_rx.is_none() && self.last_poll.elapsed() >= POLL {
            self.last_poll = Instant::now();
            if self.fake_rl {
                self.rl_running = true;
            } else {
                let (tx, rx) = mpsc::channel();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(process::is_running(process::GAME_EXE));
                    ctx.request_repaint();
                });
                self.poll_rx = Some(rx);
            }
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
        if scene == "synced" {
            let (accts, report) = accounts::sync_names(&self.env, self.fetcher.as_ref());
            self.finish_sync(accts, &report, true);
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
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let renderer = || {
            use eframe::glow::HasContext;
            frame.gl().map(|gl| unsafe { gl.get_parameter_string(eframe::glow::RENDERER) }).unwrap_or_default()
        };
        let stats_start = self.stats.begin(renderer);
        self.frame_ui(ui);
        self.stats.end(stats_start, frame.info().cpu_usage);
    }
}

impl App {
    fn frame_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if let Some(msg) = &self.fatal {
            ui.label(format!("Could not resolve the Documents or AppData folder: {msg}"));
            return;
        }
        self.poll_rl(&ctx);
        self.poll_sync();
        #[cfg(feature = "screenshot")]
        self.shot.tick(&ctx);

        egui::Panel::top("header").exact_size(56.0).resizable(false).frame(egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(20, 0))).show(ui, |ui| self.header(ui));
        egui::Panel::left("nav").exact_size(200.0).resizable(false).frame(egui::Frame::new().fill(PANEL).inner_margin(Margin::same(12))).show(ui, |ui| self.nav(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(Margin::same(24))).show(ui, |ui| match self.page {
            Page::Presets => self.presets_page(ui),
            Page::Accounts => self.accounts_page(ui),
            Page::Backups => self.backups_page(ui),
        });
        if self.page != Page::Backups {
            self.backups_cache = None;
        }

        if let Some(m) = self.modal.take() {
            self.modal = self.show_modal(&ctx, m);
        }
        self.show_help(&ctx);
        self.show_toasts(&ctx);
    }
}

/// "Names synced: 2 updated, 3 unchanged, 1 unknown" plus one `old -> new` line per change.
pub fn sync_summary(r: &SyncReport) -> String {
    let mut text = format!("Names synced: {} updated, {} unchanged, {} unknown", r.updated.len(), r.unchanged, r.unknown);
    for c in r.updated.iter().take(5) {
        text.push_str(&format!("\n{} -> {}", c.old.as_deref().unwrap_or("Unknown"), c.new));
    }
    if r.updated.len() > 5 {
        text.push_str(&format!("\nand {} more", r.updated.len() - 5));
    }
    text
}

pub fn tab_set(preset: &Preset) -> BTreeSet<Tab> {
    preset.tabs.keys().copied().collect()
}
