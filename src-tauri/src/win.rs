// Windows-only helpers with no extra crates: plain FFI to user32/kernel32/dwmapi (x64).
// UNTESTED: written without a Windows toolchain.
use serde::Serialize;

// exe is the file name (chrome.exe). path is the full location, saved so a checkpoint can later start the app (Phase 5).
// maximized is new in Phase 5; older checkpoints simply lack path/maximized.
#[derive(Serialize, Clone, Debug)]
pub struct WinInfo { pub title: String, pub exe: String, pub path: String, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub minimized: bool, pub maximized: bool }

/// A window found right now, with the handle needed to move it. Handles are never stored or sent to the page.
#[derive(Clone, Debug)]
pub struct Live { pub info: WinInfo, pub hwnd: isize, pub pid: u32 }

pub fn list() -> Vec<WinInfo> { list_live().into_iter().map(|l| l.info).collect() }

/// Heuristic only: browsers put these words in private window titles.
pub fn is_private(t: &str) -> bool {
    let t = t.to_lowercase();
    ["inprivate", "incognito", "private browsing", "private window"].iter().any(|k| t.contains(k))
}

#[cfg(windows)]
mod imp {
    use super::{Live, WinInfo};
    use std::ffi::c_void;
    #[repr(C)] #[derive(Clone, Copy)] struct Rect { l: i32, t: i32, r: i32, b: i32 }
    #[repr(C)] struct MonitorInfo { size: u32, monitor: Rect, work: Rect, flags: u32 }
    #[link(name = "user32")] extern "system" {
        fn EnumWindows(cb: unsafe extern "system" fn(isize, isize) -> i32, l: isize) -> i32;
        fn IsWindowVisible(h: isize) -> i32;
        fn IsIconic(h: isize) -> i32;
        fn GetWindowTextW(h: isize, b: *mut u16, n: i32) -> i32;
        fn GetWindowRect(h: isize, r: *mut Rect) -> i32;
        fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32;
        fn GetWindowLongPtrW(h: isize, i: i32) -> isize;
        fn SetWindowLongPtrW(h: isize, i: i32, v: isize) -> isize;
        fn ShowWindow(h: isize, c: i32) -> i32;
        fn IsZoomed(h: isize) -> i32;
        fn IsWindow(h: isize) -> i32;
        fn SetWindowPos(h: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn MonitorFromRect(r: *const Rect, flags: u32) -> isize;
        fn GetMonitorInfoW(m: isize, mi: *mut MonitorInfo) -> i32;
        fn MessageBoxW(h: isize, text: *const u16, caption: *const u16, flags: u32) -> i32;
    }
    /// A plain error box. Used when start-up must stop, because the app has no console to print to.
    pub fn fatal(title: &str, msg: &str) {
        let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
        let (t, m) = (w(title), w(msg));
        unsafe { MessageBoxW(0, m.as_ptr(), t.as_ptr(), 0x10); } // MB_OK | MB_ICONERROR
    }
    #[link(name = "kernel32")] extern "system" {
        fn OpenProcess(a: u32, i: i32, pid: u32) -> *mut c_void;
        fn CloseHandle(h: *mut c_void) -> i32;
        fn QueryFullProcessImageNameW(h: *mut c_void, f: u32, b: *mut u16, n: *mut u32) -> i32;
    }
    #[link(name = "dwmapi")] extern "system" {
        fn DwmGetWindowAttribute(h: isize, a: u32, v: *mut u32, s: u32) -> i32;
    }
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOOLWINDOW: isize = 0x80;
    const WS_EX_NOACTIVATE: isize = 0x0800_0000;

    /// (file name, full path) of the process behind a window.
    fn exe_of(pid: u32) -> (String, String) { unsafe {
        let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if h.is_null() { return (String::new(), String::new()); }
        let mut b = [0u16; 520]; let mut n = 520u32;
        let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(h);
        if ok == 0 { return (String::new(), String::new()); }
        let full = String::from_utf16_lossy(&b[..n as usize]);
        (full.rsplit('\\').next().unwrap_or("").to_string(), full)
    } }

    unsafe extern "system" fn cb(h: isize, l: isize) -> i32 {
        let out = &mut *(l as *mut Vec<Live>);
        if IsWindowVisible(h) == 0 { return 1; }
        let mut cloaked: u32 = 0;
        DwmGetWindowAttribute(h, 14, &mut cloaked, 4); // DWMWA_CLOAKED: hides ghost UWP windows
        if cloaked != 0 || GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TOOLWINDOW != 0 { return 1; }
        let mut b = [0u16; 512];
        let n = GetWindowTextW(h, b.as_mut_ptr(), 512);
        if n <= 0 { return 1; }
        let title = String::from_utf16_lossy(&b[..n as usize]);
        if title == "Program Manager" { return 1; }
        let mut pid = 0u32; GetWindowThreadProcessId(h, &mut pid);
        if pid == std::process::id() { return 1; }
        let mut r = Rect { l: 0, t: 0, r: 0, b: 0 }; GetWindowRect(h, &mut r);
        let (exe, path) = exe_of(pid);
        out.push(Live { hwnd: h, pid, info: WinInfo { title, exe, path, x: r.l, y: r.t, w: r.r - r.l, h: r.b - r.t, minimized: IsIconic(h) != 0, maximized: IsZoomed(h) != 0 } });
        1
    }

    /// EnumWindows walks the desktop front to back, so index 0 is the top window.
    pub fn list_live() -> Vec<Live> {
        let mut v: Vec<Live> = Vec::new();
        unsafe { EnumWindows(cb, &mut v as *mut Vec<Live> as isize); }
        v
    }

    /// The work area (screen minus taskbar) of the monitor nearest to a saved rectangle.
    fn work_area(x: i32, y: i32, w: i32, h: i32) -> Option<Rect> { unsafe {
        let r = Rect { l: x, t: y, r: x + w, b: y + h };
        let m = MonitorFromRect(&r, 2); // MONITOR_DEFAULTTONEAREST: a monitor that no longer exists maps to the closest one
        if m == 0 { return None; }
        let mut mi = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: r, work: r, flags: 0 };
        if GetMonitorInfoW(m, &mut mi) == 0 { None } else { Some(mi.work) }
    } }

    /// Moves and resizes another app's window without activating it. Never closes or types into it.
    /// The rectangle is clamped onto a monitor that exists now. raise=true also restores stacking order (HWND_TOP).
    /// Returns false if Windows refused, e.g. the window belongs to an app running as administrator.
    pub fn arrange(h: isize, x: i32, y: i32, w: i32, hh: i32, maximize: bool, raise: bool) -> bool { unsafe {
        if IsWindow(h) == 0 { return false; }
        if IsIconic(h) != 0 { ShowWindow(h, 4); } else if IsZoomed(h) != 0 { ShowWindow(h, 9); } // SW_SHOWNOACTIVATE / SW_RESTORE
        let (mut nx, mut ny, mut nw, mut nh) = (x, y, w, hh);
        if let Some(a) = work_area(x, y, w, hh) {
            let (aw, ah) = (a.r - a.l, a.b - a.t);
            nw = w.max(200).min(aw); nh = hh.max(120).min(ah);
            nx = x.max(a.l).min(a.r - nw); ny = y.max(a.t).min(a.b - nh);
        }
        // SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW, plus SWP_NOZORDER when not raising
        let flags = 0x0010 | 0x0200 | 0x0040 | if raise { 0 } else { 0x0004 };
        let ok = SetWindowPos(h, 0, nx, ny, nw, nh, flags) != 0; // 0 = HWND_TOP
        if ok && maximize { ShowWindow(h, 3); } // SW_MAXIMIZE
        ok
    } }
    pub fn minimize(h: isize) -> bool { unsafe { if IsWindow(h) == 0 { return false; } ShowWindow(h, 7); true } } // SW_SHOWMINNOACTIVE
    /// A handle can be reused by another window later, so undo checks the owning process is still the same.
    pub fn is_same_window(h: isize, pid: u32) -> bool { unsafe {
        if IsWindow(h) == 0 { return false; }
        let mut p = 0u32; GetWindowThreadProcessId(h, &mut p); p == pid
    } }
    fn hwnd(w: &tauri::WebviewWindow) -> Option<isize> { w.hwnd().ok().map(|h| h.0 as isize) }
    /// on=false: the sidebar never takes focus from your app. on=true: needed while typing in a field.
    pub fn set_activate(w: &tauri::WebviewWindow, on: bool) {
        if let Some(h) = hwnd(w) { unsafe {
            let s = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let n = if on { s & !WS_EX_NOACTIVATE } else { s | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW };
            SetWindowLongPtrW(h, GWL_EXSTYLE, n);
        } }
    }
    pub fn show_noactivate(w: &tauri::WebviewWindow) {
        match hwnd(w) { Some(h) => unsafe { ShowWindow(h, 4); }, None => { let _ = w.show(); } } // SW_SHOWNOACTIVATE
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Live;
    pub fn list_live() -> Vec<Live> { vec![] }
    pub fn arrange(_: isize, _: i32, _: i32, _: i32, _: i32, _: bool, _: bool) -> bool { false }
    pub fn minimize(_: isize) -> bool { false }
    pub fn fatal(title: &str, msg: &str) { eprintln!("{title}: {msg}"); }
    pub fn is_same_window(_: isize, _: u32) -> bool { false }
    pub fn set_activate(_: &tauri::WebviewWindow, _: bool) {}
    pub fn show_noactivate(w: &tauri::WebviewWindow) { let _ = w.show(); }
}
pub use imp::*;
