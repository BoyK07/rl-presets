use std::path::{Path, PathBuf};

use crate::env::{timestamp, Env};
use crate::error::{Error, Result};

pub const KEEP: usize = 20;

/// Directory name for the backups of one target (an account id or an ini file name).
fn dir_for(env: &Env, key: &str) -> PathBuf {
    env.backups_dir().join(key)
}

/// Copies `src` into the backup folder of `key` and prunes old copies. Returns the backup path.
pub fn backup_file(env: &Env, key: &str, src: &Path) -> Result<PathBuf> {
    let dir = dir_for(env, key);
    std::fs::create_dir_all(&dir)?;
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("bak");
    let ts = timestamp();
    let mut n = 0;
    let mut dst = dir.join(format!("{ts}-{n:03}.{ext}"));
    while dst.exists() {
        n += 1;
        dst = dir.join(format!("{ts}-{n:03}.{ext}"));
    }
    std::fs::copy(src, &dst)?;
    prune(&dir, KEEP)?;
    Ok(dst)
}

pub fn list_backups(env: &Env, key: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir_for(env, key))
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    v
}

fn prune(dir: &Path, keep: usize) -> Result<()> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
    v.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    if v.len() > keep {
        for p in &v[..v.len() - keep] {
            std::fs::remove_file(p)?;
        }
    }
    Ok(())
}

/// Restores the newest backup of `key` over `target`. Returns the backup used.
pub fn restore_latest(env: &Env, key: &str, target: &Path) -> Result<PathBuf> {
    let latest = list_backups(env, key).pop().ok_or_else(|| Error::other("no backup found"))?;
    let data = std::fs::read(&latest)?;
    crate::env::atomic_write(target, &data)?;
    Ok(latest)
}

/// One stored backup file.
#[derive(Debug, Clone)]
pub struct BackupEntry {
    pub path: PathBuf,
    pub size: u64,
    /// `YYYYMMDD-HHMMSS` as written in the file name.
    pub stamp: String,
}

impl BackupEntry {
    /// `dd-mm-yyyy hh:mm:ss`, or the raw stamp when the name is unexpected.
    pub fn display_time(&self) -> String {
        let b = self.stamp.as_bytes();
        if b.len() == 15 && b[8] == b'-' && b.iter().enumerate().all(|(i, c)| i == 8 || c.is_ascii_digit()) {
            let s = &self.stamp;
            format!("{}-{}-{} {}:{}:{}", &s[6..8], &s[4..6], &s[0..4], &s[9..11], &s[11..13], &s[13..15])
        } else {
            self.stamp.clone()
        }
    }
}

/// Backups of `key`, newest first.
pub fn entries(env: &Env, key: &str) -> Vec<BackupEntry> {
    let mut v: Vec<BackupEntry> = list_backups(env, key)
        .into_iter()
        .map(|path| {
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let stamp = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").chars().take(15).collect();
            BackupEntry { path, size, stamp }
        })
        .collect();
    v.reverse();
    v
}

/// Keys (account ids or ini file names) that have a backup folder.
pub fn keys(env: &Env) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(env.backups_dir())
        .map(|rd| rd.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Restores one specific backup. The current state of `target` is backed up first.
pub fn restore_from(env: &Env, key: &str, target: &Path, backup: &Path) -> Result<()> {
    if backup.parent() != Some(dir_for(env, key).as_path()) {
        return Err(Error::other("backup does not belong to this target"));
    }
    // read first: backing up the current state may prune this very file
    let data = std::fs::read(backup)?;
    if target.exists() {
        backup_file(env, key, target)?;
    }
    crate::env::atomic_write(target, &data)
}
