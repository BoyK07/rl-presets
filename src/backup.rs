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
