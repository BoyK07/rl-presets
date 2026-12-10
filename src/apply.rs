use std::collections::BTreeSet;

use crate::accounts::Account;
use crate::backup;
use crate::env::{atomic_write, Env};
use crate::error::{Error, Result};
use crate::ini;
use crate::presets::Preset;
use crate::save::codec::Save;
use crate::save::tabs::{write_tab, Tab};

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Applied,
    Skipped(String),
}

#[derive(Debug, Clone)]
pub struct TabResult {
    pub tab: Tab,
    /// Save part for an account, or the ini part when `ini` is true.
    pub ini: bool,
    pub outcome: Outcome,
}

#[derive(Debug, Clone)]
pub struct AccountResult {
    /// Account id, or `None` for the global ini files.
    pub account: Option<String>,
    pub label: String,
    pub error: Option<String>,
    pub tabs: Vec<TabResult>,
}

/// Applies the chosen tabs to every account and the global ini files. The caller must make sure
/// the game is closed first.
pub fn apply_preset(env: &Env, preset: &Preset, accounts: &[Account], tabs: &[Tab]) -> Vec<AccountResult> {
    let tabs: Vec<Tab> = tabs.iter().copied().filter(|t| preset.tabs.contains_key(t)).collect();
    let mut results = Vec::new();
    for acc in accounts {
        let mut res = AccountResult { account: Some(acc.id.clone()), label: acc.display_name(), error: None, tabs: Vec::new() };
        if let Err(e) = apply_to_account(env, preset, acc, &tabs, &mut res) {
            res.error = Some(e.to_string());
        }
        results.push(res);
    }
    let ini_tabs: Vec<Tab> = tabs.iter().copied().filter(|t| t.ini().is_some()).collect();
    if !ini_tabs.is_empty() {
        let mut res = AccountResult { account: None, label: "Global ini files".into(), error: None, tabs: Vec::new() };
        apply_ini(env, preset, &ini_tabs, &mut res);
        results.push(res);
    }
    results
}

fn apply_to_account(env: &Env, preset: &Preset, acc: &Account, tabs: &[Tab], res: &mut AccountResult) -> Result<()> {
    let save_tabs: Vec<Tab> = tabs.iter().copied().filter(|t| !t.objects().is_empty()).collect();
    if save_tabs.is_empty() {
        return Ok(());
    }
    let raw = std::fs::read(&acc.path)?;
    let mut save = Save::from_file_bytes(&raw)?;
    if save.to_file_bytes() != raw {
        return Err(Error::other("this save does not round-trip exactly, refusing to rewrite it"));
    }
    let mut changed = false;
    for tab in save_tabs {
        let data = &preset.tabs[&tab];
        let outcome = match write_tab(&mut save, tab, &data.objects) {
            Ok(()) => {
                changed = true;
                Outcome::Applied
            }
            Err(e) => Outcome::Skipped(e.to_string()),
        };
        res.tabs.push(TabResult { tab, ini: false, outcome });
    }
    if !changed {
        return Ok(());
    }
    let bytes = save.to_file_bytes();
    // refuse to write anything the parser cannot read back identically
    if Save::from_file_bytes(&bytes)?.to_file_bytes() != bytes {
        return Err(Error::other("internal check failed: re-read save differs"));
    }
    backup::backup_file(env, &acc.id, &acc.path)?;
    atomic_write(&acc.path, &bytes)?;
    Ok(())
}

fn apply_ini(env: &Env, preset: &Preset, tabs: &[Tab], res: &mut AccountResult) {
    let mut backed_up: BTreeSet<&str> = BTreeSet::new();
    for &tab in tabs {
        let src = tab.ini().expect("ini tab");
        let result = (|| -> Result<()> {
            let lines = preset.tabs[&tab].ini.as_ref().ok_or_else(|| Error::other("preset has no ini data for this tab"))?;
            let path = env.config_file(src.file);
            let text = String::from_utf8(std::fs::read(&path)?).map_err(|_| Error::other(format!("{} is not valid UTF-8", src.file)))?;
            let new = ini::replace_section(&text, src.section, lines).ok_or_else(|| Error::other(format!("section [{}] not found in {}", src.section, src.file)))?;
            if backed_up.insert(src.file) {
                backup::backup_file(env, src.file, &path)?;
            }
            atomic_write(&path, new.as_bytes())
        })();
        let outcome = match result {
            Ok(()) => Outcome::Applied,
            Err(e) => Outcome::Skipped(e.to_string()),
        };
        res.tabs.push(TabResult { tab, ini: true, outcome });
    }
}

/// Restores the newest backup of an account's save.
pub fn restore_account(env: &Env, acc: &Account) -> Result<()> {
    backup::restore_latest(env, &acc.id, &acc.path).map(|_| ())
}

/// Restores the newest backup of a global ini file (`TAInput.ini`, `TASystemSettings.ini`).
pub fn restore_ini(env: &Env, file: &str) -> Result<()> {
    backup::restore_latest(env, file, &env.config_file(file)).map(|_| ())
}

/// Restores a chosen backup of an account save (the current state is backed up first).
pub fn restore_account_backup(env: &Env, acc: &Account, backup: &std::path::Path) -> Result<()> {
    backup::restore_from(env, &acc.id, &acc.path, backup)
}

/// Restores a chosen backup of a shared ini file (the current state is backed up first).
pub fn restore_ini_backup(env: &Env, file: &str, backup: &std::path::Path) -> Result<()> {
    backup::restore_from(env, file, &env.config_file(file), backup)
}
