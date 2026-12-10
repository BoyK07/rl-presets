use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::env::{atomic_write, Env, Platform};
use crate::error::{Error, Result};
use crate::ini;
use crate::save::codec::Save;
use crate::save::tabs::{read_tab, PresetObject, Tab};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TabData {
    #[serde(default)]
    pub objects: Vec<PresetObject>,
    /// Body lines of the ini section, without line endings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ini: Option<Vec<String>>,
}

/// The account a preset was saved from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub platform: Platform,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub created: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    pub tabs: BTreeMap<Tab, TabData>,
}

pub fn slugify(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "preset".to_string()
    } else {
        s
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn path_of(env: &Env, id: &str) -> PathBuf {
    env.presets_dir().join(format!("{id}.json"))
}

fn unique_id(env: &Env, name: &str) -> String {
    let base = slugify(name);
    let mut id = base.clone();
    let mut n = 2;
    while path_of(env, &id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

pub fn list(env: &Env) -> Vec<Preset> {
    let mut v: Vec<Preset> = std::fs::read_dir(env.presets_dir())
        .map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| std::fs::read(e.path()).ok()).filter_map(|b| serde_json::from_slice(&b).ok()).collect())
        .unwrap_or_default();
    v.sort_by_key(|p| p.name.to_lowercase());
    v
}

pub fn store(env: &Env, p: &Preset) -> Result<()> {
    std::fs::create_dir_all(env.presets_dir())?;
    atomic_write(&path_of(env, &p.id), &serde_json::to_vec_pretty(p)?)
}

pub fn create(env: &Env, name: &str, tabs: BTreeMap<Tab, TabData>) -> Result<Preset> {
    create_from(env, name, tabs, None)
}

pub fn create_from(env: &Env, name: &str, tabs: BTreeMap<Tab, TabData>, source: Option<Source>) -> Result<Preset> {
    let p = Preset { id: unique_id(env, name), name: name.trim().to_string(), created: now(), source, tabs };
    store(env, &p)?;
    Ok(p)
}

pub fn duplicate(env: &Env, p: &Preset) -> Result<Preset> {
    create_from(env, &format!("{} copy", p.name), p.tabs.clone(), p.source.clone())
}

pub fn delete(env: &Env, id: &str) -> Result<()> {
    std::fs::remove_file(path_of(env, id))?;
    Ok(())
}

pub fn rename(env: &Env, p: &mut Preset, name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(Error::other("name is empty"));
    }
    p.name = name.trim().to_string();
    store(env, p)
}

/// Reads the selected tabs from one account's save plus the global ini files.
/// Tabs that cannot be read are returned as warnings instead of failing the snapshot.
pub fn snapshot(env: &Env, save_path: &std::path::Path, tabs: &[Tab]) -> Result<(BTreeMap<Tab, TabData>, Vec<String>)> {
    let needs_save = tabs.iter().any(|t| !t.objects().is_empty());
    let save = if needs_save { Some(Save::from_file_bytes(&std::fs::read(save_path)?)?) } else { None };
    let mut out = BTreeMap::new();
    let mut warnings = Vec::new();
    for &tab in tabs {
        let mut data = TabData::default();
        if !tab.objects().is_empty() {
            match read_tab(save.as_ref().expect("save loaded"), tab) {
                Ok(o) => data.objects = o,
                Err(e) => {
                    warnings.push(format!("{}: {e}", tab.label()));
                    continue;
                }
            }
        }
        if let Some(src) = tab.ini() {
            let text = std::fs::read_to_string(env.config_file(src.file));
            match text.ok().and_then(|t| ini::extract_section(&t, src.section)) {
                Some(lines) => data.ini = Some(lines),
                None => {
                    warnings.push(format!("{}: section [{}] not found in {}", tab.label(), src.section, src.file));
                    continue;
                }
            }
        }
        out.insert(tab, data);
    }
    Ok((out, warnings))
}
