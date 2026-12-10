use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE};

pub const GAME_EXE: &str = "RocketLeague.exe";

/// Process ids of every process whose image name equals `exe` (case-insensitive).
pub fn find_pids(exe: &str) -> Vec<u32> {
    let mut pids = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return pids;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            let len = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(exe) {
                pids.push(e.th32ProcessID);
            }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    pids
}

pub fn is_running(exe: &str) -> bool {
    !find_pids(exe).is_empty()
}

unsafe extern "system" fn close_if_match(hwnd: HWND, lparam: LPARAM) -> i32 {
    let pids = &*(lparam as *const Vec<u32>);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pids.contains(&pid) {
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
    1
}

/// Asks every top-level window of the process to close (graceful, like the window's X button).
pub fn request_close(exe: &str) {
    let pids = find_pids(exe);
    if pids.is_empty() {
        return;
    }
    unsafe {
        EnumWindows(Some(close_if_match), &pids as *const Vec<u32> as LPARAM);
    }
}

pub fn force_kill(exe: &str) {
    for pid in find_pids(exe) {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !h.is_null() {
                TerminateProcess(h, 1);
                CloseHandle(h);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_process_is_not_running() {
        assert!(!is_running("definitely-not-a-process-4f9a.exe"));
    }

    #[test]
    fn finds_own_process() {
        let me = std::env::current_exe().unwrap();
        assert!(is_running(me.file_name().unwrap().to_str().unwrap()));
    }
}
