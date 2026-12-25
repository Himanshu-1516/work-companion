// Phase 6: your data, under your control. UNTESTED: written without a Rust toolchain.
//   - Memory manager: list, edit and delete single notes, sessions and checkpoints, or a whole project.
//   - Deletion that is real: freed content is overwritten, the search index is merged, the file is compacted (db::shred).
//   - Retention: old checkpoints forget which windows were open (titles and app paths are the most sensitive thing stored)
//     but keep their note and time. Each project's newest checkpoint is always kept so it can still be restored.
//   - AI activity log: what was sent, when, how much. Counts only, never the text.
// Honest limit: shredding cannot reach copies an SSD keeps internally, Windows File History or shadow copies, or exports you made.
use crate::db::{e, index, light_shred, rows, shred, Db, R};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{thread, time::Duration};
use tauri::{AppHandle, Manager, State};

const RETENTION_KEY: &str = "retention_days";

fn get_days(c: &Connection) -> i64 {
    c.query_row("SELECT v FROM settings WHERE k=?1", params![RETENTION_KEY], |r| r.get::<_, String>(0)).ok()
        .and_then(|v| v.parse().ok()).filter(|d| *d >= 0).unwrap_or(0)
}

/// Window lists in checkpoints older than `days` are emptied (note and time stay). 0 means keep forever.
/// The newest checkpoint of every project is never touched.
pub(crate) fn purge(c: &Connection, days: i64) -> R<usize> {
    if days <= 0 { return Ok(0); }
    let n = c.execute(
        "UPDATE checkpoints SET windows_json='[]' WHERE windows_json!='[]' AND created_at < datetime('now', ?1) \
         AND id NOT IN (SELECT MAX(id) FROM checkpoints GROUP BY project_id)",
        params![format!("-{days} days")]).map_err(e)?;
    if n > 0 { shred(c); }
    Ok(n)
}

/// Runs a little after start-up and then every six hours.
pub fn start_retention(h: AppHandle) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(30));
        loop {
            { let db = h.state::<Db>(); let c = db.0.lock().unwrap(); let d = get_days(&c); let _ = purge(&c, d); }
            thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}

/// After anything the AI read has changed, its cached briefing and unreviewed suggestions are stale: drop them.
/// Suggestions the person accepted, postponed or edited are theirs and stay.
fn invalidate(c: &Connection, project: i64) -> R<()> {
    c.execute("DELETE FROM briefings WHERE project_id=?1", params![project]).map_err(e)?;
    c.execute("DELETE FROM actions WHERE project_id=?1 AND status='new' AND edited=0", params![project]).map_err(e)?;
    Ok(())
}

// ---------- retention setting ----------

#[tauri::command]
pub fn data_get_config(db: State<Db>) -> Value {
    let c = db.0.lock().unwrap();
    json!({"retention_days": get_days(&c)})
}
#[tauri::command]
pub fn data_set_config(db: State<Db>, retention_days: i64) -> R<Value> {
    if !(0..=3650).contains(&retention_days) { return Err("That is not a valid number of days.".to_string()); }
    let c = db.0.lock().unwrap();
    c.execute("INSERT INTO settings(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", params![RETENTION_KEY, retention_days.to_string()]).map_err(e)?;
    let n = purge(&c, retention_days)?;
    Ok(json!({"forgotten": n}))
}

// ---------- memory manager ----------

/// Newest first. kind: "note", "session", "checkpoint" or empty for all. Asks for one more row than limit to know if there is more.
#[tauri::command]
pub fn data_list(db: State<Db>, project: i64, kind: Option<String>, offset: i64, limit: i64) -> R<Value> {
    let k = kind.unwrap_or_default();
    if !["", "note", "session", "checkpoint"].contains(&k.as_str()) { return Err("Unknown item type.".to_string()); }
    let lim = limit.clamp(1, 100);
    let c = db.0.lock().unwrap();
    let mut items = rows(&c,
        "SELECT kind,id,text,at,detail FROM (\
           SELECT 'note' AS kind, id, body AS text, created_at AS at, '' AS detail FROM notes WHERE project_id=?1 \
           UNION ALL SELECT 'session', id, COALESCE(NULLIF(summary,''),intent), started_at, CASE WHEN ended_at IS NULL THEN 'not ended' ELSE IFNULL(summary_source,'') END FROM sessions WHERE project_id=?1 \
           UNION ALL SELECT 'checkpoint', id, CASE WHEN note='' THEN 'Checkpoint' ELSE note END, created_at, \
             CASE WHEN json_valid(windows_json) THEN json_array_length(windows_json) ELSE 0 END || ' windows' FROM checkpoints WHERE project_id=?1) \
         WHERE (?2='' OR kind=?2) ORDER BY at DESC, id DESC LIMIT ?3 OFFSET ?4",
        params![project, k, lim + 1, offset.max(0)],
        |r| Ok(json!({"kind": r.get::<_, String>(0)?, "id": r.get::<_, i64>(1)?, "text": r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                      "when": r.get::<_, String>(3)?, "detail": r.get::<_, Option<String>>(4)?.unwrap_or_default()})))?;
    let more = items.len() as i64 > lim;
    items.truncate(lim as usize);
    Ok(json!({"items": items, "more": more}))
}

#[tauri::command]
pub fn data_update_note(db: State<Db>, id: i64, body: String) -> R<Value> {
    let b = body.trim();
    if b.is_empty() { return Err("A note cannot be empty. Delete it instead.".to_string()); }
    let c = db.0.lock().unwrap();
    let p: i64 = c.query_row("SELECT project_id FROM notes WHERE id=?1", params![id], |r| r.get(0)).map_err(|_| "That note no longer exists.".to_string())?;
    c.execute("UPDATE notes SET body=?2 WHERE id=?1", params![id, b]).map_err(e)?;
    c.execute("DELETE FROM idx WHERE kind='note' AND ref=?1", params![id.to_string()]).map_err(e)?;
    index(&c, "note", p, id, b);
    invalidate(&c, p)?;
    Ok(json!({"overwritten": light_shred(&c)}))
}

#[tauri::command]
pub fn data_delete_item(db: State<Db>, kind: String, id: i64) -> R<Value> {
    // The table name comes from this fixed list, never from the caller's text.
    let table = match kind.as_str() { "note" => "notes", "session" => "sessions", "checkpoint" => "checkpoints", _ => return Err("Unknown item type.".to_string()) };
    let c = db.0.lock().unwrap();
    let p: i64 = c.query_row(&format!("SELECT project_id FROM {table} WHERE id=?1"), params![id], |r| r.get(0)).map_err(|_| "That item no longer exists.".to_string())?;
    if kind == "session" { c.execute("UPDATE checkpoints SET session_id=NULL WHERE session_id=?1", params![id]).map_err(e)?; }
    c.execute("DELETE FROM idx WHERE kind=?1 AND ref=?2", params![kind, id.to_string()]).map_err(e)?;
    c.execute(&format!("DELETE FROM {table} WHERE id=?1"), params![id]).map_err(e)?;
    invalidate(&c, p)?;
    Ok(json!({"overwritten": shred(&c)}))
}

#[tauri::command]
pub fn data_delete_project(db: State<Db>, id: i64) -> R<Value> {
    let c = db.0.lock().unwrap();
    c.execute("DELETE FROM idx WHERE project_id=?1", params![id.to_string()]).map_err(e)?;
    for t in ["actions", "briefings", "checkpoints", "notes", "sessions"] {
        c.execute(&format!("DELETE FROM {t} WHERE project_id=?1"), params![id]).map_err(e)?;
    }
    let n = c.execute("DELETE FROM projects WHERE id=?1", params![id]).map_err(e)?;
    if n == 0 { return Err("That project no longer exists.".to_string()); }
    Ok(json!({"overwritten": shred(&c)}))
}

// ---------- AI activity log ----------

#[tauri::command]
pub fn data_ai_log(db: State<Db>, limit: Option<i64>) -> R<Value> {
    let c = db.0.lock().unwrap();
    let entries = rows(&c, "SELECT id,at,feature,model,items,chars,titles,in_tok,out_tok,ok FROM ai_log ORDER BY id DESC LIMIT ?1", params![limit.unwrap_or(30).clamp(1, 200)],
        |r| Ok(json!({"id": r.get::<_, i64>(0)?, "at": r.get::<_, String>(1)?, "feature": r.get::<_, String>(2)?, "model": r.get::<_, String>(3)?,
                      "items": r.get::<_, i64>(4)?, "chars": r.get::<_, i64>(5)?, "titles": r.get::<_, i64>(6)? == 1,
                      "in_tok": r.get::<_, i64>(7)?, "out_tok": r.get::<_, i64>(8)?, "ok": r.get::<_, i64>(9)? == 1})))?;
    let month = rows(&c, "SELECT COUNT(*),IFNULL(SUM(in_tok),0),IFNULL(SUM(out_tok),0),IFNULL(SUM(CASE WHEN ok=0 THEN 1 ELSE 0 END),0) FROM ai_log WHERE at>=date('now','start of month')", [],
        |r| Ok(json!({"requests": r.get::<_, i64>(0)?, "in_tok": r.get::<_, i64>(1)?, "out_tok": r.get::<_, i64>(2)?, "failed": r.get::<_, i64>(3)?})))?;
    Ok(json!({"entries": entries, "month": month.into_iter().next()}))
}
#[tauri::command]
pub fn data_ai_log_clear(db: State<Db>) -> R<()> {
    let c = db.0.lock().unwrap();
    c.execute("DELETE FROM ai_log", []).map_err(e)?;
    light_shred(&c);
    Ok(())
}
