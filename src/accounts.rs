use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::env::{Env, Platform};
use crate::error::Result;
use crate::names::{parse_loginusers, parse_tcno};
use crate::net::NameFetcher;
use crate::save::codec::Save;
use crate::save::tabs::profile_name;

/// Where an account's detected name came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NameSource {
    GameLog,
    TcNo,
    SteamProfile,
    SteamLogin,
    SaveFile,
}

#[derive(Debug, Clone)]
pub struct Account {
    /// Stable key such as `steam-7656...` or `epic-<hex>`; also the backup folder name.
    pub id: String,
    pub platform: Platform,
    pub raw_id: String,
    pub path: PathBuf,
    pub modified: SystemTime,
    pub detected_name: Option<String>,
    pub name_source: Option<NameSource>,
    /// Unix time the name was last seen in a game log (only for `NameSource::GameLog`).
    pub name_seen: u64,
    pub alias: Option<String>,
}

impl Account {
    pub fn display_name(&self) -> String {
        if let Some(a) = self.alias.as_ref().filter(|a| !a.trim().is_empty()) {
            return a.clone();
        }
        if let Some(n) = &self.detected_name {
            return n.clone();
        }
        let short: String = self.raw_id.chars().take(8).collect();
        format!("{short}...")
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct KnownName {
    pub name: String,
    /// Modification time (unix seconds) of the save the name was read from (`SaveFile` only).
    #[serde(default)]
    pub mtime: u64,
    /// `None` in files written by older versions: Epic names were log-derived, Steam ones came from the save.
    #[serde(default)]
    pub source: Option<NameSource>,
    /// Log time (unix seconds) of the newest log mention; RL keeps only a handful of logs, so it is stored.
    #[serde(default)]
    pub seen: u64,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct AccountsFile {
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
    #[serde(default)]
    pub names: BTreeMap<String, KnownName>,
}

/// Serializes read-modify-write cycles of `accounts.json` (the sync thread and the UI thread both write it).
static FILE_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

impl AccountsFile {
    pub fn load(env: &Env) -> AccountsFile {
        let path = env.accounts_file();
        match std::fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
                // keep the unreadable file instead of overwriting the aliases in it
                let _ = std::fs::rename(&path, path.with_extension("json.bad"));
                AccountsFile::default()
            }),
            Err(_) => AccountsFile::default(),
        }
    }

    pub fn store(&self, env: &Env) -> Result<()> {
        std::fs::create_dir_all(&env.app_data)?;
        crate::env::atomic_write(&env.accounts_file(), &serde_json::to_vec_pretty(self)?)
    }
}

fn is_steam_id(stem: &str) -> bool {
    stem.len() >= 15 && stem.chars().all(|c| c.is_ascii_digit())
}

fn is_epic_id(stem: &str) -> bool {
    stem.len() == 32 && stem.chars().all(|c| c.is_ascii_hexdigit())
}

fn unix(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Extracts `-epicusername=` / `-epicuserid=` pairs and `SaveFileName=(...\<id>.save)` from one log.
pub fn parse_epic_log(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut last_user: Option<String> = None;
    for line in text.lines() {
        let user = arg_value(line, "-epicusername=");
        let uid = arg_value(line, "-epicuserid=");
        if let Some(u) = &user {
            last_user = Some(u.clone());
        }
        match (user, uid) {
            (Some(u), Some(id)) => found.push((id.to_lowercase(), u)),
            _ => {
                if let (Some(u), Some(idx)) = (&last_user, line.find("SaveFileName=(")) {
                    let rest = &line[idx..];
                    if let Some(end) = rest.find(".save") {
                        let id = rest[..end].rsplit(['\\', '/']).next().unwrap_or("");
                        if is_epic_id(id) {
                            found.push((id.to_lowercase(), u.clone()));
                        }
                    }
                }
            }
        }
    }
    found
}

fn arg_value(line: &str, key: &str) -> Option<String> {
    let i = line.find(key)?;
    let v: String = line[i + key.len()..].chars().take_while(|c| !c.is_whitespace() && *c != '"').collect();
    (!v.is_empty()).then_some(v)
}

/// Newest log mention per Epic id as `(name, log time)`; the log time is the file's modification time.
fn epic_names_from_logs(env: &Env) -> BTreeMap<String, (String, u64)> {
    let mut map = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(env.logs_dir()) else { return map };
    let mut files: Vec<(SystemTime, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("Launch") && n.ends_with(".log")
        })
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), e.path()))
        .collect();
    files.sort();
    // oldest first so newer logs win; inside one log the later line wins
    for (t, p) in files {
        if let Ok(bytes) = std::fs::read(&p) {
            for (id, name) in parse_epic_log(&String::from_utf8_lossy(&bytes)) {
                map.insert(id, (name, unix(t)));
            }
        }
    }
    map
}

fn read_text(path: &std::path::Path) -> String {
    std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Name sources that live on this PC (no network).
struct LocalSources {
    logs: BTreeMap<String, (String, u64)>,
    tcno: BTreeMap<String, String>,
    steam_login: BTreeMap<String, String>,
}

impl LocalSources {
    fn read(env: &Env) -> LocalSources {
        LocalSources {
            logs: epic_names_from_logs(env),
            tcno: parse_tcno(&read_text(&env.tcno_file)),
            steam_login: parse_loginusers(&read_text(&env.steam_dir.join("config").join("loginusers.vdf"))),
        }
    }
}

fn known(name: &str, mtime: u64, source: NameSource, seen: u64) -> KnownName {
    KnownName { name: name.to_string(), mtime, source: Some(source), seen }
}

/// Epic priority: newest game-log mention (current logs or the stored one), then TcNo, then what was stored.
fn resolve_epic(id: &str, src: &LocalSources, stored: Option<&KnownName>) -> Option<KnownName> {
    let stored_log = stored.filter(|k| matches!(k.source, None | Some(NameSource::GameLog)));
    let log = match (src.logs.get(id), stored_log) {
        (Some((_, t)), Some(k)) if k.seen > *t => Some((k.name.clone(), k.seen)),
        (Some((n, t)), _) => Some((n.clone(), *t)),
        (None, Some(k)) => Some((k.name.clone(), k.seen)),
        (None, None) => None,
    };
    if let Some((name, seen)) = log {
        return Some(known(&name, 0, NameSource::GameLog, seen));
    }
    if let Some(name) = src.tcno.get(id) {
        return Some(known(name, 0, NameSource::TcNo, 0));
    }
    stored.cloned()
}

/// Steam priority: public profile (online), loginusers.vdf, `ProfileName` in the save.
/// A stored profile name survives offline rounds.
fn resolve_steam(save: &SaveEntry, src: &LocalSources, online: &BTreeMap<String, String>, stored: Option<&KnownName>) -> Option<KnownName> {
    let mtime = unix(save.modified);
    if let Some(name) = online.get(&save.stem) {
        return Some(known(name, 0, NameSource::SteamProfile, 0));
    }
    if let Some(k) = stored.filter(|k| k.source == Some(NameSource::SteamProfile)) {
        return Some(k.clone());
    }
    if let Some(name) = src.steam_login.get(&save.stem) {
        return Some(known(name, 0, NameSource::SteamLogin, 0));
    }
    if let Some(k) = stored.filter(|k| k.source.unwrap_or(NameSource::SaveFile) == NameSource::SaveFile && k.mtime == mtime) {
        return Some(known(&k.name, mtime, NameSource::SaveFile, 0));
    }
    let name = std::fs::read(&save.path).ok().and_then(|b| Save::from_file_bytes(&b).ok()).and_then(|s| profile_name(&s));
    match name {
        Some(n) => Some(known(&n, mtime, NameSource::SaveFile, 0)),
        None => stored.cloned(),
    }
}

struct SaveEntry {
    platform: Platform,
    stem: String,
    path: PathBuf,
    modified: SystemTime,
}

fn list_saves(env: &Env) -> Vec<SaveEntry> {
    let mut out = Vec::new();
    for platform in [Platform::Steam, Platform::Epic] {
        let Ok(rd) = std::fs::read_dir(env.save_dir(platform)) else { continue };
        for e in rd.filter_map(|e| e.ok()) {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("save") {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            let ok = match platform {
                Platform::Steam => is_steam_id(&stem),
                Platform::Epic => is_epic_id(&stem),
            };
            if ok {
                let modified = e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                out.push(SaveEntry { platform, stem, path, modified });
            }
        }
    }
    out
}

/// One name that changed in a sync: `old` is `None` when the account had no name before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameChange {
    pub old: Option<String>,
    pub new: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SyncReport {
    pub updated: Vec<NameChange>,
    pub unchanged: usize,
    pub unknown: usize,
}

fn scan_with(env: &Env, online: &BTreeMap<String, String>) -> (Vec<Account>, SyncReport) {
    let saves = list_saves(env);
    let src = LocalSources::read(env);
    let _guard = lock();
    let mut file = AccountsFile::load(env);
    let mut report = SyncReport::default();
    let mut out = Vec::new();
    for s in saves {
        let id = format!("{}-{}", s.platform.label().to_lowercase(), s.stem);
        let old = file.names.get(&id).cloned();
        let new = match s.platform {
            Platform::Epic => resolve_epic(&s.stem, &src, old.as_ref()),
            Platform::Steam => resolve_steam(&s, &src, online, old.as_ref()),
        };
        match (&old, &new) {
            (_, None) => report.unknown += 1,
            (Some(o), Some(n)) if o.name == n.name => report.unchanged += 1,
            (o, Some(n)) => report.updated.push(NameChange { old: o.as_ref().map(|k| k.name.clone()), new: n.name.clone() }),
        }
        let default_source = if s.platform == Platform::Epic { NameSource::GameLog } else { NameSource::SaveFile };
        let (detected_name, name_source, name_seen) = match &new {
            Some(k) => {
                file.names.insert(id.clone(), k.clone());
                (Some(k.name.clone()), Some(k.source.unwrap_or(default_source)), k.seen)
            }
            None => (None, None, 0),
        };
        out.push(Account { alias: file.aliases.get(&id).cloned(), id, platform: s.platform, raw_id: s.stem, path: s.path, modified: s.modified, detected_name, name_source, name_seen });
    }
    let _ = file.store(env);
    out.sort_by_key(|a| std::cmp::Reverse(a.modified));
    (out, report)
}

/// Lists all Steam and Epic saves from the local sources only, updating the name cache.
pub fn scan(env: &Env) -> Vec<Account> {
    scan_with(env, &BTreeMap::new()).0
}

/// Like `scan`, but asks `fetcher` for every Steam profile name first (blocking, so call it off the UI thread).
/// Aliases are never touched. All accounts are looked up again, also those that already have a name.
pub fn sync_names(env: &Env, fetcher: &dyn NameFetcher) -> (Vec<Account>, SyncReport) {
    // total budget, so a dead connection does not keep the UI in "Syncing..." for minutes
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let online: BTreeMap<String, String> = list_saves(env)
        .into_iter()
        .filter(|s| s.platform == Platform::Steam)
        .filter_map(|s| if std::time::Instant::now() > deadline { None } else { fetcher.steam_profile_name(&s.stem).map(|n| (s.stem, n)) })
        .collect();
    scan_with(env, &online)
}

pub fn set_alias(env: &Env, id: &str, alias: &str) -> Result<()> {
    let _guard = lock();
    let mut f = AccountsFile::load(env);
    if alias.trim().is_empty() {
        f.aliases.remove(id);
    } else {
        f.aliases.insert(id.to_string(), alias.trim().to_string());
    }
    f.store(env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_epic_command_line() {
        let log = "Log: Command line: -epicapp=Sugar -epicusername=some_name -epicuserid=36F8391B17AE4BEB8BC0C53388935CA7 -epiclocale=en\n";
        assert_eq!(parse_epic_log(log), vec![("36f8391b17ae4beb8bc0c53388935ca7".to_string(), "some_name".to_string())]);
    }

    #[test]
    fn pairs_save_file_name_with_username() {
        let log = "Init: Command line: -epicusername=bob\n[0012.88] SaveGame: Load Player.ControllerId=(0) SaveFileName=(..\\..\\TAGame\\SaveDataEpic\\DBE_Production\\75af7c5fa2224653a41b8acbc4b699d3.save)\n";
        assert_eq!(parse_epic_log(log), vec![("75af7c5fa2224653a41b8acbc4b699d3".to_string(), "bob".to_string())]);
    }

    fn src(logs: &[(&str, &str, u64)], tcno: &[(&str, &str)]) -> LocalSources {
        LocalSources {
            logs: logs.iter().map(|(i, n, t)| (i.to_string(), (n.to_string(), *t))).collect(),
            tcno: tcno.iter().map(|(i, n)| (i.to_string(), n.to_string())).collect(),
            steam_login: BTreeMap::new(),
        }
    }

    #[test]
    fn epic_log_beats_tcno() {
        let r = resolve_epic("a", &src(&[("a", "FromLog", 100)], &[("a", "FromTcno")]), None).unwrap();
        assert_eq!((r.name.as_str(), r.source, r.seen), ("FromLog", Some(NameSource::GameLog), 100));
        let r = resolve_epic("a", &src(&[], &[("a", "FromTcno")]), None).unwrap();
        assert_eq!((r.name.as_str(), r.source), ("FromTcno", Some(NameSource::TcNo)));
        assert!(resolve_epic("a", &src(&[], &[]), None).is_none());
    }

    #[test]
    fn epic_stored_log_name_survives_rotated_logs_but_newer_mention_wins() {
        let stored = known("Old", 0, NameSource::GameLog, 500);
        let r = resolve_epic("a", &src(&[], &[("a", "Tcno")]), Some(&stored)).unwrap();
        assert_eq!(r.name, "Old");
        let r = resolve_epic("a", &src(&[("a", "Newer", 900)], &[]), Some(&stored)).unwrap();
        assert_eq!((r.name.as_str(), r.seen), ("Newer", 900));
        let r = resolve_epic("a", &src(&[("a", "Older", 100)], &[]), Some(&stored)).unwrap();
        assert_eq!(r.name, "Old");
        // a stored TcNo name is replaced as soon as a log knows the account
        let tc = known("Tc", 0, NameSource::TcNo, 0);
        assert_eq!(resolve_epic("a", &src(&[("a", "Log", 1)], &[]), Some(&tc)).unwrap().name, "Log");
    }
}
