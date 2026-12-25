// Work Companion: Phase 2 (Windows integration), Phase 3 (memory), Phase 4 (AI) and Phase 5 (restore) and Phase 6 (your data) and Phase 7 (encryption). UNTESTED, expect small API fixes on first build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod win;
mod db;
mod ai;
mod restore;
mod data;
mod enc;
use std::{sync::Mutex, thread, time::{Duration, Instant}};
use tauri::{menu::{Menu, MenuItem}, tray::TrayIconBuilder, AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub(crate) struct Cfg { edge: bool, zone: f64, delay: u64, cd: u64, pub(crate) paused: bool, pub(crate) excl: Vec<String>, last_hide: Option<Instant> }
pub(crate) struct Shared(pub(crate) Mutex<Cfg>);

#[tauri::command]
fn hide_window(w: tauri::WebviewWindow, s: State<Shared>) {
    win::set_activate(&w, false);
    let _ = w.hide();
    s.0.lock().unwrap().last_hide = Some(Instant::now());
}
#[tauri::command]
fn set_activate(w: tauri::WebviewWindow, on: bool) { win::set_activate(&w, on); if on { let _ = w.set_focus(); } }
#[tauri::command]
fn apply_settings(s: State<Shared>, edge: bool, zone: f64, delay: u64, cd: u64) {
    let mut c = s.0.lock().unwrap(); c.edge = edge; c.zone = zone; c.delay = delay; c.cd = cd;
}
#[tauri::command]
fn set_privacy(s: State<Shared>, paused: bool, excl: Vec<String>) {
    let mut c = s.0.lock().unwrap(); c.paused = paused; c.excl = excl;
}
/// Read-only snapshot of visible windows. Honors Pause capture, per-app exclusions and private-window titles.
#[tauri::command]
fn list_windows(s: State<Shared>) -> Vec<win::WinInfo> {
    let c = s.0.lock().unwrap();
    if c.paused { return vec![]; }
    win::list().into_iter()
        .filter(|w| !c.excl.iter().any(|e| w.exe.eq_ignore_ascii_case(e)) && !win::is_private(&w.title))
        .collect()
}
#[tauri::command]
fn set_autostart(app: AppHandle, on: bool) -> Result<(), String> {
    let m = app.autolaunch();
    (if on { m.enable() } else { m.disable() }).map_err(|e| e.to_string())
}
#[tauri::command]
fn get_autostart(app: AppHandle) -> bool { app.autolaunch().is_enabled().unwrap_or(false) }

/// Docks the sidebar to the monitor under the cursor and shows it without activating.
fn show_window(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    if let Ok(p) = app.cursor_position() {
        if let Ok(Some(m)) = app.monitor_from_point(p.x, p.y) {
            let f = m.scale_factor();
            let _ = w.set_position(PhysicalPosition::new(m.position().x, m.position().y));
            let _ = w.set_size(PhysicalSize::new((420.0 * f) as u32, m.size().height));
        }
    }
    win::show_noactivate(&w);
    let _ = app.emit("wc-show", ());
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![db::mem_projects, db::mem_create_project, db::mem_add_note, db::mem_start_session, db::mem_end_session, db::mem_checkpoint, db::mem_timeline, db::mem_search, db::mem_export, db::mem_delete_all, ai::ai_status, ai::ai_configure, ai::ai_set_key, ai::ai_clear_key, ai::ai_test, ai::ai_state, ai::ai_action_update, ai::ai_briefing, ai::ai_session_summary, ai::ai_search, restore::restore_get_config, restore::restore_set_config, restore::restore_plan, restore::restore_apply, restore::restore_undo, data::data_get_config, data::data_set_config, data::data_list, data::data_update_note, data::data_delete_item, data::data_delete_project, data::data_ai_log, data::data_ai_log_clear, enc::enc_status, enc::enc_enable, enc::enc_disable, enc::enc_recovery_key, enc::enc_delete_backups, hide_window, set_activate, apply_settings, set_privacy, list_windows, set_autostart, get_autostart])
        .setup(|app| {
            app.manage(Shared(Mutex::new(Cfg { edge: true, zone: 8.0, delay: 350, cd: 800, paused: false, excl: vec![], last_hide: None })));
            let dir = app.path().app_data_dir()?; std::fs::create_dir_all(&dir)?;
            let path = dir.join("memory.db");
            // If the file is encrypted and the key is missing, stop with a clear message rather than start an empty database over it.
            let conn = match enc::open_auto(&path) { Ok(c) => c, Err(m) => { win::fatal("Work Companion cannot open your memory", &m); std::process::exit(1); } };
            app.manage(enc::DbPath(path));
            app.manage(db::Db(Mutex::new(conn)));
            data::start_retention(app.handle().clone());
            if let Some(w) = app.get_webview_window("main") { win::set_activate(&w, false); }

            // Background presence: tray icon (the app has no taskbar button)
            let show = MenuItem::with_id(app, "show", "Show sidebar", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Work Companion", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Work Companion")
                .menu(&menu)
                .on_menu_event(|app, e| match e.id.as_ref() { "show" => show_window(app), "quit" => app.exit(0), _ => {} })
                .build(app)?;

            // Alt+W: show if hidden, otherwise ask the UI to slide out
            app.global_shortcut().on_shortcut("Alt+W", |app, _s, ev| {
                if ev.state() != ShortcutState::Pressed { return; }
                let vis = app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(false);
                if vis { let _ = app.emit("wc-toggle", ()); } else { show_window(app); }
            })?;

            // Left-edge trigger, any monitor, using live settings
            let h = app.handle().clone();
            thread::spawn(move || {
                let mut armed: Option<Instant> = None;
                loop {
                    thread::sleep(Duration::from_millis(40));
                    let Some(w) = h.get_webview_window("main") else { continue };
                    if w.is_visible().unwrap_or(false) { armed = None; continue; }
                    let state = h.state::<Shared>(); // must outlive the lock taken from it
                    let (edge, zone, delay, cd, hid) = { let c = state.0.lock().unwrap(); (c.edge, c.zone, c.delay, c.cd, c.last_hide) };
                    if !edge { armed = None; continue; }
                    if let Some(t) = hid { if t.elapsed() < Duration::from_millis(cd) { armed = None; continue; } }
                    let Ok(p) = h.cursor_position() else { continue };
                    let Ok(Some(m)) = h.monitor_from_point(p.x, p.y) else { continue };
                    if (p.x as i32) - m.position().x <= (zone * m.scale_factor()) as i32 {
                        let t = *armed.get_or_insert_with(Instant::now);
                        if t.elapsed() >= Duration::from_millis(delay) { show_window(&h); armed = None; }
                    } else { armed = None; }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Work Companion");
}
