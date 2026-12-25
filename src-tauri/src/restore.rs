// Phase 5: restore a saved workspace. UNTESTED: written without a Windows toolchain. Run `cargo test` for the matching rules.
//
// What it does:   finds the windows open now that match a checkpoint (same app, same or similar title), moves and resizes
//                 them back (clamped onto a monitor that exists today), restores their front-to-back order, and can undo it.
//                 Only if you allow it in Settings AND tick that item, it starts an app that is not running (the app only, never a file).
// What it cannot: reopen files, folders, browser tabs or terminal directories. A checkpoint only holds window titles.
// What it never:  closes a window, sends keys or text to one, or touches unsaved work.
// Safety:         the page never sends window handles or actions. The backend re-reads the desktop, re-plans, and decides itself.
//                 Excluded apps and Pause capture are honoured here too.
use crate::{db::{e, Db, R}, win::{self, Live}, Shared};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashSet, path::{Path, PathBuf}, process::{Command, Stdio}, thread, time::Duration};
use tauri::State;

const MAX: usize = 25;

/// Programs that are never started from a checkpoint: shells, script hosts, installers and Windows shell hosts.
const DENY: &[&str] = &[
    "cmd.exe", "powershell.exe", "pwsh.exe", "wscript.exe", "cscript.exe", "mshta.exe", "rundll32.exe", "regsvr32.exe",
    "msiexec.exe", "wmic.exe", "regedit.exe", "mmc.exe", "wsl.exe", "bash.exe", "conhost.exe", "taskmgr.exe",
    "explorer.exe", "applicationframehost.exe", "systemsettings.exe", "textinputhost.exe", "searchhost.exe",
    "startmenuexperiencehost.exe", "shellexperiencehost.exe",
];

/// One window from a checkpoint. Older checkpoints lack path and maximized, so everything has a default.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SavedWin { title: String, exe: String, path: String, x: i32, y: i32, w: i32, h: i32, minimized: bool, maximized: bool }

#[derive(Clone, Debug, PartialEq)]
enum Kind { Exact(usize), Similar(usize), Launch, Minimized, Blocked(&'static str) }

// ---------- matching (pure, unit tested) ----------

/// Ignores the "unsaved" markers editors put in front of a title.
fn norm(t: &str) -> String { t.trim().trim_start_matches(|c: char| c == '*' || c == '\u{25cf}' || c == '\u{2022}' || c == ' ').to_lowercase() }

/// 0 = a different app. 3 = same app and title. 2 = same app, one title contains the other. 1 = same app only.
fn score(s: &SavedWin, l: &win::WinInfo) -> u8 {
    if s.exe.is_empty() || !s.exe.eq_ignore_ascii_case(&l.exe) { return 0; }
    let (a, b) = (norm(&s.title), norm(&l.title));
    if a == b { 3 } else if !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a)) { 2 } else { 1 }
}

fn blocked(s: &SavedWin, excl: &[String]) -> Option<&'static str> {
    if s.exe.is_empty() { return Some("Unknown app"); }
    if excl.iter().any(|x| s.exe.eq_ignore_ascii_case(x)) { return Some("This app is in Excluded apps"); }
    None
}

/// Whether an app may be started from a saved location. Checks the deny list first, then that the file is really there.
fn launch_path(s: &SavedWin) -> Result<PathBuf, &'static str> {
    if s.path.is_empty() { return Err("Not running, and this older checkpoint has no saved app location"); }
    let name = s.path.rsplit(|c| c == '\\' || c == '/').next().unwrap_or("").to_lowercase();
    if DENY.contains(&name.as_str()) { return Err("This kind of app cannot be started from here"); }
    if !name.ends_with(".exe") || name != s.exe.to_lowercase() { return Err("The saved location does not match the app"); }
    let p = Path::new(&s.path);
    if !p.is_absolute() || !p.is_file() { return Err("Not running, and the app is no longer at its saved location"); }
    Ok(p.to_path_buf())
}

/// Best one-to-one pairing of saved windows to live windows (exact titles first, then similar, then same app),
/// so two Chrome windows are never both matched to the same saved one.
fn make_plan(saved: &[SavedWin], live: &[Live], excl: &[String], allow_launch: bool) -> Vec<Kind> {
    let mut pairs: Vec<(u8, usize, usize)> = vec![];
    for (i, s) in saved.iter().enumerate() {
        if s.minimized || blocked(s, excl).is_some() { continue; }
        for (j, l) in live.iter().enumerate() {
            let sc = score(s, &l.info);
            if sc > 0 { pairs.push((sc, i, j)); }
        }
    }
    pairs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut got: Vec<Option<Kind>> = vec![None; saved.len()];
    let mut used: HashSet<usize> = HashSet::new();
    for (sc, i, j) in pairs {
        if got[i].is_some() || used.contains(&j) { continue; }
        used.insert(j);
        got[i] = Some(if sc == 3 { Kind::Exact(j) } else { Kind::Similar(j) });
    }
    saved.iter().zip(got).map(|(s, g)| {
        if let Some(k) = g { return k; }
        if let Some(why) = blocked(s, excl) { return Kind::Blocked(why); }
        if s.minimized { return Kind::Minimized; }
        if !allow_launch { return Kind::Blocked("Not running. Starting apps is off in Settings"); }
        match launch_path(s) { Ok(_) => Kind::Launch, Err(why) => Kind::Blocked(why) }
    }).collect()
}

// ---------- helpers ----------

fn gate(sh: &Shared) -> R<Vec<String>> {
    let c = sh.0.lock().unwrap();
    if c.paused { return Err("Capture is paused. Resume it in Settings to restore a workspace.".to_string()); }
    Ok(c.excl.clone())
}
fn live_now(excl: &[String]) -> Vec<Live> {
    win::list_live().into_iter()
        .filter(|l| !excl.iter().any(|x| l.info.exe.eq_ignore_ascii_case(x)) && !win::is_private(&l.info.title))
        .collect()
}
fn launch_allowed(db: &Db) -> bool {
    let c = db.0.lock().unwrap();
    c.query_row("SELECT v FROM settings WHERE k='restore_launch'", [], |r| r.get::<_, String>(0)).map(|v| v == "1").unwrap_or(false)
}
fn describe(i: usize, s: &SavedWin, k: &Kind) -> Value {
    let (st, why) = match k {
        Kind::Exact(_) => ("exact", ""),
        Kind::Similar(_) => ("similar", "The open window has a different title"),
        Kind::Launch => ("launch", "Not running. Only the app will be started"),
        Kind::Minimized => ("minimized", "It was minimized when saved"),
        Kind::Blocked(w) => ("blocked", *w),
    };
    json!({"index": i, "exe": s.exe, "title": s.title, "state": st, "reason": why})
}
fn res(i: usize, status: &str, detail: &str) -> Value { json!({"index": i, "status": status, "detail": detail}) }

// ---------- commands ----------

#[tauri::command]
pub fn restore_get_config(db: State<Db>) -> Value { json!({"allow_launch": launch_allowed(&db)}) }

#[tauri::command]
pub fn restore_set_config(db: State<Db>, allow_launch: bool) -> R<()> {
    let c = db.0.lock().unwrap();
    c.execute("INSERT INTO settings(k,v) VALUES('restore_launch',?1) ON CONFLICT(k) DO UPDATE SET v=excluded.v", params![if allow_launch { "1" } else { "0" }]).map_err(e)?;
    Ok(())
}

/// Read-only preview: what would happen to each saved window right now. Changes nothing.
#[tauri::command]
pub fn restore_plan(db: State<Db>, sh: State<Shared>, windows: Vec<SavedWin>) -> R<Vec<Value>> {
    let excl = gate(&sh)?;
    let saved: Vec<SavedWin> = windows.into_iter().take(MAX).collect();
    let plan = make_plan(&saved, &live_now(&excl), &excl, launch_allowed(&db));
    Ok(saved.iter().zip(plan.iter()).enumerate().map(|(i, (s, k))| describe(i, s, k)).collect())
}

/// Runs off the main thread because starting an app waits for its window to appear.
#[tauri::command]
pub async fn restore_apply(db: State<'_, Db>, sh: State<'_, Shared>, windows: Vec<SavedWin>, picks: Vec<usize>) -> R<Value> {
    let excl = gate(&sh)?;
    let allow = launch_allowed(&db);
    tauri::async_runtime::spawn_blocking(move || apply(windows, picks, excl, allow)).await.map_err(|x| x.to_string())?
}

fn apply(windows: Vec<SavedWin>, picks: Vec<usize>, excl: Vec<String>, allow: bool) -> R<Value> {
    let saved: Vec<SavedWin> = windows.into_iter().take(MAX).collect();
    let live = live_now(&excl);
    let plan = make_plan(&saved, &live, &excl, allow);
    let mut used: HashSet<isize> = plan.iter().filter_map(|k| match k { Kind::Exact(j) | Kind::Similar(j) => Some(live[*j].hwnd), _ => None }).collect();
    // The checkpoint lists windows front to back. Place the back ones first so the front ones end up on top.
    let mut order: Vec<usize> = picks.into_iter().filter(|i| *i < saved.len()).collect();
    order.sort_unstable(); order.dedup(); order.reverse();
    let (mut results, mut undo) = (vec![], vec![]);
    for i in order {
        let s = &saved[i];
        let r = match &plan[i] {
            Kind::Exact(j) | Kind::Similar(j) => {
                let l = &live[*j];
                if win::arrange(l.hwnd, s.x, s.y, s.w, s.h, s.maximized, true) {
                    undo.push(json!({"hwnd": l.hwnd, "pid": l.pid, "x": l.info.x, "y": l.info.y, "w": l.info.w, "h": l.info.h,
                                     "minimized": l.info.minimized, "maximized": l.info.maximized}));
                    res(i, "arranged", "Moved back to where it was")
                } else {
                    res(i, "failed", "Windows would not let it be moved. If the app runs as administrator, Work Companion cannot move it")
                }
            }
            Kind::Launch => match launch_path(s) {
                Err(why) => res(i, "failed", why),
                Ok(p) => {
                    let before: HashSet<isize> = live.iter().filter(|l| l.info.exe.eq_ignore_ascii_case(&s.exe)).map(|l| l.hwnd).collect();
                    // No arguments, no shell: the app itself and nothing else.
                    match Command::new(&p).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                        Err(x) => res(i, "failed", &format!("Could not start it: {x}")),
                        Ok(_) => {
                            let mut found = None;
                            for _ in 0..25 {
                                thread::sleep(Duration::from_millis(200));
                                found = live_now(&excl).into_iter().find(|l| l.info.exe.eq_ignore_ascii_case(&s.exe) && !before.contains(&l.hwnd) && !used.contains(&l.hwnd));
                                if found.is_some() { break; }
                            }
                            match found {
                                Some(l) => { used.insert(l.hwnd); win::arrange(l.hwnd, s.x, s.y, s.w, s.h, s.maximized, true); res(i, "started", "Started and placed. Open your file or folder in it yourself") }
                                None => res(i, "started", "Started. Its window did not appear in time, so it was not moved"),
                            }
                        }
                    }
                }
            },
            Kind::Minimized => res(i, "skipped", "It was minimized when saved, so it was left alone"),
            Kind::Blocked(why) => res(i, "skipped", why),
        };
        results.push(r);
    }
    results.reverse(); // back to top-to-bottom order for display
    Ok(json!({"results": results, "undo": undo}))
}

#[derive(Deserialize)]
pub struct UndoItem { hwnd: isize, pid: u32, x: i32, y: i32, w: i32, h: i32, minimized: bool, maximized: bool }

/// Puts windows back where they were before the last restore. Skips any window that has since closed or whose handle was reused.
#[tauri::command]
pub fn restore_undo(items: Vec<UndoItem>) -> usize {
    items.iter().filter(|u| win::is_same_window(u.hwnd, u.pid) &&
        if u.minimized { win::minimize(u.hwnd) } else { win::arrange(u.hwnd, u.x, u.y, u.w, u.h, u.maximized, false) }).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::WinInfo;
    fn sw(exe: &str, title: &str) -> SavedWin { SavedWin { exe: exe.into(), title: title.into(), w: 800, h: 600, ..Default::default() } }
    fn lv(hwnd: isize, exe: &str, title: &str) -> Live {
        Live { hwnd, pid: 1, info: WinInfo { title: title.into(), exe: exe.into(), path: String::new(), x: 0, y: 0, w: 800, h: 600, minimized: false, maximized: false } }
    }

    #[test] fn exact_title_wins_even_when_order_is_crossed() {
        let saved = [sw("chrome.exe", "A - Chrome"), sw("chrome.exe", "B - Chrome")];
        let live = [lv(10, "chrome.exe", "B - Chrome"), lv(11, "chrome.exe", "A - Chrome")];
        assert_eq!(make_plan(&saved, &live, &[], false), vec![Kind::Exact(1), Kind::Exact(0)]);
    }
    #[test] fn a_live_window_is_never_claimed_twice() {
        let saved = [sw("chrome.exe", "A"), sw("chrome.exe", "B")];
        let live = [lv(10, "chrome.exe", "Something else")];
        let p = make_plan(&saved, &live, &[], false);
        assert_eq!(p.iter().filter(|k| matches!(k, Kind::Similar(_))).count(), 1);
        assert!(matches!(p[1], Kind::Blocked(_)));
    }
    #[test] fn unsaved_marker_in_title_still_matches() {
        let saved = [sw("Code.exe", "\u{25cf} a.py - proj - Visual Studio Code")];
        let live = [lv(5, "code.exe", "a.py - proj - Visual Studio Code")];
        assert_eq!(make_plan(&saved, &live, &[], false), vec![Kind::Exact(0)]);
    }
    #[test] fn different_app_never_matches() {
        let saved = [sw("code.exe", "x")];
        let live = [lv(5, "notepad.exe", "x")];
        assert!(matches!(make_plan(&saved, &live, &[], false)[0], Kind::Blocked(_)));
    }
    #[test] fn minimized_when_saved_is_left_alone() {
        let mut s = sw("code.exe", "x"); s.minimized = true;
        assert_eq!(make_plan(&[s], &[lv(5, "code.exe", "x")], &[], true), vec![Kind::Minimized]);
    }
    #[test] fn excluded_app_is_never_touched() {
        let saved = [sw("keepass.exe", "vault")];
        let live = [lv(5, "keepass.exe", "vault")];
        assert!(matches!(make_plan(&saved, &live, &["KeePass.exe".to_string()], true)[0], Kind::Blocked(_)));
    }
    #[test] fn not_running_is_blocked_unless_starting_is_allowed_and_possible() {
        let mut s = sw("code.exe", "x"); s.path = "C:\\nope\\code.exe".into();
        assert!(matches!(make_plan(&[s.clone()], &[], &[], false)[0], Kind::Blocked(_)));
        assert!(matches!(make_plan(&[s], &[], &[], true)[0], Kind::Blocked(_))); // file does not exist
    }
    #[test] fn shells_and_script_hosts_cannot_be_started() {
        for exe in ["cmd.exe", "PowerShell.exe", "wscript.exe", "explorer.exe"] {
            let mut s = sw(exe, "x"); s.path = format!("C:\\Windows\\System32\\{exe}");
            assert!(launch_path(&s).is_err(), "{exe} must be denied");
        }
    }
    #[test] fn saved_path_must_match_the_app_name() {
        let mut s = sw("code.exe", "x"); s.path = "C:\\Windows\\System32\\evil.exe".into();
        assert!(launch_path(&s).is_err());
    }
    #[test] fn older_checkpoint_without_path_cannot_launch() {
        assert!(launch_path(&sw("code.exe", "x")).is_err());
    }
}
