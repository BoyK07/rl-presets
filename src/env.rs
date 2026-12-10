use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// All filesystem locations the app touches; tests point these at temp dirs.
#[derive(Debug, Clone)]
pub struct Env {
    /// `...\Rocket League\TAGame`
    pub rl_root: PathBuf,
    /// `%APPDATA%\rl-presets`
    pub app_data: PathBuf,
    /// TcNo Account Switcher LoginCache Epic ids.json (optional, read-only).
    pub tcno_file: PathBuf,
    /// Steam install folder (read-only: config/loginusers.vdf).
    pub steam_dir: PathBuf,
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
    /// Env with the two optional external name sources parked in an `ext` folder next to the app data,
    /// where nothing exists unless a test or the fixture puts something there.
    pub fn new(rl_root: PathBuf, app_data: PathBuf) -> Env {
        let ext = app_data.parent().unwrap_or(&app_data).join("ext");
        Env { rl_root, tcno_file: ext.join("tcno-ids.json"), steam_dir: ext.join("steam"), app_data }
    }

    /// Resolves the real locations. The dev-only overrides `RLP_RL_ROOT` (the `TAGame` folder)
    /// and `RLP_DATA_DIR` (app data) redirect them, for fixtures and screenshots.
    pub fn detect() -> Result<Env> {
        let rl_override = std::env::var_os("RLP_RL_ROOT").map(PathBuf::from);
        let data_override = std::env::var_os("RLP_DATA_DIR").map(PathBuf::from);
        let with_sources = |mut env: Env| {
            if let Some(p) = std::env::var_os("RLP_TCNO_FILE") {
                env.tcno_file = p.into();
            }
            if let Some(p) = std::env::var_os("RLP_STEAM_DIR") {
                env.steam_dir = p.into();
            }
            env
        };
        if let (Some(rl_root), Some(app_data)) = (&rl_override, &data_override) {
            return Ok(with_sources(Env::new(rl_root.clone(), app_data.clone())));
        }
        let docs = dirs::document_dir().ok_or_else(|| Error::other("cannot resolve the Documents folder"))?;
        let appdata = dirs::config_dir().ok_or_else(|| Error::other("cannot resolve %APPDATA%"))?;
        let mut env = Env::new(
            rl_override.unwrap_or_else(|| docs.join("My Games").join("Rocket League").join("TAGame")),
            data_override.unwrap_or_else(|| appdata.join("rl-presets")),
        );
        env.tcno_file = appdata.join("TcNo Account Switcher").join("LoginCache").join("Epic Games").join("ids.json");
        env.steam_dir = steam_dir();
        Ok(with_sources(env))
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

/// Steam install folder from the registry, falling back to the default location.
pub fn steam_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(p) = steam_path_from_registry() {
        return p;
    }
    PathBuf::from(r"C:\Program Files (x86)\Steam")
}

#[cfg(windows)]
fn steam_path_from_registry() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let key: Vec<u16> = "Software\\Valve\\Steam\0".encode_utf16().collect();
    let value: Vec<u16> = "SteamPath\0".encode_utf16().collect();
    let mut buf = vec![0u16; 520];
    let mut size = (buf.len() * 2) as u32;
    let rc = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    if rc != 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..len]);
    (!s.is_empty()).then(|| PathBuf::from(s.replace('/', "\\")))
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
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        let mut t = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
    }
    #[cfg(not(windows))]
    {
        let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (y, m, d, h, mi) = local_parts(unix);
        format!("{y:04}{m:02}{d:02}-{h:02}{mi:02}{:02}", unix % 60)
    }
}

/// Local calendar parts of a unix timestamp: (year, month, day, hour, minute).
#[cfg(windows)]
pub fn local_parts(unix: u64) -> (u16, u16, u16, u16, u16) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ticks = (unix.min(1 << 40) + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut utc = unsafe { std::mem::zeroed() };
    let mut local = unsafe { std::mem::zeroed() };
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc);
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local);
    }
    (local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute)
}

/// Non-Windows fallback (dev containers): UTC.
#[cfg(not(windows))]
pub fn local_parts(unix: u64) -> (u16, u16, u16, u16, u16) {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y as u16, m as u16, d as u16, (secs / 3600) as u16, (secs % 3600 / 60) as u16)
}

/// `dd-mm-yyyy` in local time.
pub fn format_date(unix: u64) -> String {
    let (y, m, d, _, _) = local_parts(unix);
    format!("{d:02}-{m:02}-{y:04}")
}

/// `dd-mm-yyyy hh:mm` in local time.
pub fn format_datetime(unix: u64) -> String {
    let (y, m, d, h, mi) = local_parts(unix);
    format!("{d:02}-{m:02}-{y:04} {h:02}:{mi:02}")
}
