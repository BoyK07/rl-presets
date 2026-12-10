//! Online name lookup behind a trait, so tests and dev scenes can swap in a fake.
//!
//! The real fetcher talks to WinHTTP through `windows-sys` (already a dependency), which adds a few KB
//! instead of the hundreds a Rust TLS stack would. Off Windows (dev containers) it finds nothing.

use std::collections::BTreeMap;

use crate::names::parse_steam_profile_xml;

pub trait NameFetcher: Send + Sync {
    /// Current public profile name of a SteamID64; `None` when offline, private-less or unknown.
    fn steam_profile_name(&self, steam_id: &str) -> Option<String>;
}

/// Looks nothing up.
pub struct NoFetcher;

impl NameFetcher for NoFetcher {
    fn steam_profile_name(&self, _: &str) -> Option<String> {
        None
    }
}

/// Fixed answers; used by tests and by the dev override `RLP_FAKE_STEAM=<id>=<name>;<id>=<name>`.
pub struct FakeFetcher(pub BTreeMap<String, String>);

impl FakeFetcher {
    pub fn from_spec(spec: &str) -> FakeFetcher {
        FakeFetcher(spec.split(';').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect())
    }
}

impl NameFetcher for FakeFetcher {
    fn steam_profile_name(&self, steam_id: &str) -> Option<String> {
        self.0.get(steam_id).cloned()
    }
}

/// `https://steamcommunity.com/profiles/<id>/?xml=1`; about 5 s per lookup (1.5 s per network phase, 5 s for reading).
pub struct HttpFetcher;

impl NameFetcher for HttpFetcher {
    fn steam_profile_name(&self, steam_id: &str) -> Option<String> {
        if steam_id.is_empty() || !steam_id.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let body = https_get("steamcommunity.com", &format!("/profiles/{steam_id}/?xml=1"))?;
        parse_steam_profile_xml(&body)
    }
}

#[cfg(not(windows))]
fn https_get(_host: &str, _path: &str) -> Option<String> {
    None
}

#[cfg(windows)]
fn https_get(host: &str, path: &str) -> Option<String> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Networking::WinHttp::*;

    const TIMEOUT: Duration = Duration::from_secs(5);
    const MAX_BODY: usize = 1 << 20;

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    fn open(h: *mut c_void) -> Option<Handle> {
        (!h.is_null()).then_some(Handle(h))
    }

    let deadline = Instant::now() + TIMEOUT;
    let ms = 1500;
    unsafe {
        let session = open(WinHttpOpen(wide("rl-presets").as_ptr(), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, ms, ms, ms, ms);
        let conn = open(WinHttpConnect(session.0, wide(host).as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let req = open(WinHttpOpenRequest(conn.0, wide("GET").as_ptr(), wide(path).as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE))?;
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(req.0, null_mut()) == 0 {
            return None;
        }
        let mut status = 0u32;
        let mut size = 4u32;
        let ok = WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&mut status as *mut u32).cast(), &mut size, null_mut());
        if ok == 0 || status != 200 {
            return None;
        }
        let mut body = Vec::new();
        while Instant::now() < deadline && body.len() < MAX_BODY {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(req.0, &mut avail) == 0 || avail == 0 {
                break;
            }
            let at = body.len();
            body.resize(at + avail as usize, 0u8);
            let mut got = 0u32;
            if WinHttpReadData(req.0, body[at..].as_mut_ptr().cast(), avail, &mut got) == 0 {
                return None;
            }
            body.truncate(at + got as usize);
        }
        Some(String::from_utf8_lossy(&body).into_owned())
    }
}
