use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::env::{Env, Platform};
use crate::error::Result;
use crate::save::codec::Save;
use crate::save::tabs::profile_name;

#[derive(Debug, Clone)]
pub struct Account {
    /// Stable key such as `steam-7656...` or `epic-<hex>`; also the backup folder name.
    pub id: String,
    pub platform: Platform,
    pub raw_id: String,
    pub path: PathBuf,
    pub modified: SystemTime,
    pub detected_name: Option<String>,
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
    /// Modification time (unix seconds) of the save the name was read from; 0 for log-derived names.
    #[serde(default)]
    pub mtime: u64,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct AccountsFile {
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
    #[serde(default)]
    pub names: BTreeMap<String, KnownName>,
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

fn epic_names_from_logs(env: &Env) -> BTreeMap<String, String> {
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
    // oldest first so newer logs win
    for (_, p) in files {
        if let Ok(bytes) = std::fs::read(&p) {
            for (id, name) in parse_epic_log(&String::from_utf8_lossy(&bytes)) {
                map.insert(id, name);
            }
        }
    }
    map
}

/// Lists all Steam and Epic saves, resolving names and updating the name cache.
pub fn scan(env: &Env) -> Vec<Account> {
    let mut file = AccountsFile::load(env);
    let epic_names = epic_names_from_logs(env);
    let mut out = Vec::new();
    for platform in [Platform::Steam, Platform::Epic] {
        let Ok(rd) = std::fs::read_dir(env.save_dir(platform)) else { continue };
        for e in rd.filter_map(|e| e.ok()) {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("save") {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let ok = match platform {
                Platform::Steam => is_steam_id(&stem),
                Platform::Epic => is_epic_id(&stem),
            };
            if !ok {
                continue;
            }
            let modified = e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            let id = format!("{}-{}", platform.label().to_lowercase(), stem.to_lowercase());
            let mtime = unix(modified);
            let detected = match platform {
                Platform::Epic => {
                    if let Some(n) = epic_names.get(&stem.to_lowercase()) {
                        file.names.insert(id.clone(), KnownName { name: n.clone(), mtime: 0 });
                    }
                    file.names.get(&id).map(|k| k.name.clone())
                }
                Platform::Steam => match file.names.get(&id) {
                    Some(k) if k.mtime == mtime => Some(k.name.clone()),
                    _ => {
                        let name = std::fs::read(&path).ok().and_then(|b| Save::from_file_bytes(&b).ok()).and_then(|s| profile_name(&s));
                        if let Some(n) = &name {
                            file.names.insert(id.clone(), KnownName { name: n.clone(), mtime });
                        }
                        name.or_else(|| file.names.get(&id).map(|k| k.name.clone()))
                    }
                },
            };
            out.push(Account { alias: file.aliases.get(&id).cloned(), id, platform, raw_id: stem, path, modified, detected_name: detected });
        }
    }
    let _ = file.store(env);
    out.sort_by_key(|a| std::cmp::Reverse(a.modified));
    out
}

pub fn set_alias(env: &Env, id: &str, alias: &str) -> Result<()> {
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
}
