use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// All filesystem locations the app touches; tests point these at temp dirs.
#[derive(Debug, Clone)]
pub struct Env {
    /// `...\Rocket League\TAGame`
    pub rl_root: PathBuf,
    /// `%APPDATA%\rl-presets`
    pub app_data: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Platform {
    Steam,
    Epic,
}

impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Platform::Steam => "Steam",
            Platform::Epic => "Epic",
        }
    }
}

impl Env {
    pub fn detect() -> Result<Env> {
        let docs = dirs::document_dir().ok_or_else(|| Error::other("cannot resolve the Documents folder"))?;
        let appdata = dirs::config_dir().ok_or_else(|| Error::other("cannot resolve %APPDATA%"))?;
        Ok(Env { rl_root: docs.join("My Games").join("Rocket League").join("TAGame"), app_data: appdata.join("rl-presets") })
    }

    pub fn save_dir(&self, p: Platform) -> PathBuf {
        let d = match p {
            Platform::Steam => "SaveData",
            Platform::Epic => "SaveDataEpic",
        };
        self.rl_root.join(d).join("DBE_Production")
    }

    pub fn config_file(&self, name: &str) -> PathBuf {
        self.rl_root.join("Config").join(name)
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.rl_root.join("Logs")
    }

    pub fn presets_dir(&self) -> PathBuf {
        self.app_data.join("presets")
    }

    pub fn accounts_file(&self) -> PathBuf {
        self.app_data.join("accounts.json")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.app_data.join("backups")
    }
}

/// Writes through a temp file in the same directory, then renames over the target.
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".rlpresets.tmp");
    let tmp = PathBuf::from(tmp);
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(())
}

/// Local time as `YYYYMMDD-HHMMSS`.
pub fn timestamp() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
