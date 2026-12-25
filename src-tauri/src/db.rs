// Phase 3: local project memory (SQLite). UNTESTED: written without a Rust toolchain.
// Stored at %APPDATA%\app.workcompanion\memory.db. Plain by default; encryption at rest is opt-in (enc.rs, Phase 7). Keyword search (FTS5) lives here; AI is in ai.rs (Phase 4); data controls are in data.rs (Phase 6).
use rusqlite::{params, types::Value as Sql, Connection};
use serde_json::{json, Map, Value};
use std::{path::Path, sync::Mutex};
use tauri::State;

pub struct Db(pub Mutex<Connection>);
pub(crate) type R<T> = Result<T, String>;
pub(crate) fn e(x: rusqlite::Error) -> String { x.to_string() }

const SCHEMA: &str = "
PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;
CREATE TABLE IF NOT EXISTS projects(id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT DEFAULT '', status TEXT DEFAULT 'Active', created_at TEXT DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS sessions(id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE, intent TEXT DEFAULT '', started_at TEXT DEFAULT CURRENT_TIMESTAMP, ended_at TEXT, summary TEXT DEFAULT '');
CREATE TABLE IF NOT EXISTS checkpoints(id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE, session_id INTEGER, note TEXT DEFAULT '', windows_json TEXT DEFAULT '[]', created_at TEXT DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS notes(id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE, body TEXT NOT NULL, source TEXT DEFAULT 'typed', confirmed INTEGER DEFAULT 1, created_at TEXT DEFAULT CURRENT_TIMESTAMP);
CREATE VIRTUAL TABLE IF NOT EXISTS idx USING fts5(body, kind UNINDEXED, project_id UNINDEXED, ref UNINDEXED, ts UNINDEXED);";

pub fn open(path: &Path) -> rusqlite::Result<Connection> { let c = Connection::open(path)?; init(&c)?; Ok(c) }
/// Creates or upgrades the tables on any connection, plain or keyed (Phase 7).
pub(crate) fn init(c: &Connection) -> rusqlite::Result<()> { c.execute_batch(SCHEMA)?; migrate(c) }

// Phase 4 schema, applied once to new and existing databases (tracked with PRAGMA user_version).
// summary_source records where a session summary came from: typed, ai (saved unchanged) or ai-edited.
// actions.edited = 1 means the person changed it, so a refresh never replaces it.
const MIGRATE_1: &str = "BEGIN;
ALTER TABLE sessions ADD COLUMN summary_source TEXT DEFAULT '';
CREATE TABLE IF NOT EXISTS actions(id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE, title TEXT NOT NULL, detail TEXT DEFAULT '', priority TEXT DEFAULT 'Medium', why TEXT DEFAULT '', evidence TEXT DEFAULT '[]', status TEXT DEFAULT 'new', edited INTEGER DEFAULT 0, created_at TEXT DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS briefings(project_id INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE, stopped TEXT DEFAULT '', facts_json TEXT DEFAULT '[]', source_hash TEXT DEFAULT '', model TEXT DEFAULT '', generated_at TEXT DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS settings(k TEXT PRIMARY KEY, v TEXT NOT NULL);
PRAGMA user_version=1;
COMMIT;";
// Phase 6: a log of AI requests. It holds counts only (items, characters, tokens), never the text that was sent.
const MIGRATE_2: &str = "BEGIN;
CREATE TABLE IF NOT EXISTS ai_log(id INTEGER PRIMARY KEY, at TEXT DEFAULT CURRENT_TIMESTAMP, feature TEXT NOT NULL, model TEXT DEFAULT '', items INTEGER DEFAULT 0, chars INTEGER DEFAULT 0, titles INTEGER DEFAULT 0, in_tok INTEGER DEFAULT 0, out_tok INTEGER DEFAULT 0, ok INTEGER DEFAULT 1);
PRAGMA user_version=2;
COMMIT;";
fn migrate(c: &Connection) -> rusqlite::Result<()> {
    let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v < 1 { if let Err(x) = c.execute_batch(MIGRATE_1) { let _ = c.execute_batch("ROLLBACK"); return Err(x); } }
    if v < 2 {
        if let Err(x) = c.execute_batch(MIGRATE_2) { let _ = c.execute_batch("ROLLBACK"); return Err(x); }
        // One-time clean-up: anything deleted in Phases 3 to 5 is still readable inside the file until it is compacted.
        shred(c);
    }
    Ok(())
}

/// Makes a deletion real. SQLite normally only marks the space free, so deleted text stays readable in the file and in the
/// write-ahead log. secure_delete (set at open) overwrites freed content; this also merges the search index, compacts the file
/// and empties the log. Returns false if any step failed. It cannot reach copies the OS or an SSD keeps, or Windows backups.
pub(crate) fn shred(c: &Connection) -> bool {
    [c.execute_batch("INSERT INTO idx(idx) VALUES('optimize');"), c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);"),
     c.execute_batch("VACUUM;"), c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")].iter().all(|r| r.is_ok())
}
/// Enough after an edit: empties the write-ahead log so the old wording is not kept there.
pub(crate) fn light_shred(c: &Connection) -> bool { c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").is_ok() }

pub(crate) fn rows(c: &Connection, sql: &str, p: impl rusqlite::Params, f: impl Fn(&rusqlite::Row) -> rusqlite::Result<Value>) -> R<Vec<Value>> {
    let mut s = c.prepare(sql).map_err(e)?;
    let it = s.query_map(p, |r| f(r)).map_err(e)?;
    it.collect::<Result<Vec<_>, _>>().map_err(e)
}
pub(crate) fn index(c: &Connection, kind: &str, project: i64, rf: i64, body: &str) {
    if body.trim().is_empty() { return; }
    let _ = c.execute("INSERT INTO idx(body,kind,project_id,ref,ts) VALUES(?1,?2,?3,?4,datetime('now'))", params![body, kind, project.to_string(), rf.to_string()]);
}

#[tauri::command]
pub fn mem_projects(db: State<Db>) -> R<Vec<Value>> {
    let c = db.0.lock().unwrap();
    rows(&c, "SELECT p.id,p.name,p.status,(SELECT COUNT(*) FROM notes n WHERE n.project_id=p.id),(SELECT COUNT(*) FROM sessions s WHERE s.project_id=p.id),(SELECT COUNT(*) FROM checkpoints k WHERE k.project_id=p.id) FROM projects p ORDER BY p.id", [],
        |r| Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"status":r.get::<_,String>(2)?,"notes":r.get::<_,i64>(3)?,"sessions":r.get::<_,i64>(4)?,"checkpoints":r.get::<_,i64>(5)?})))
}
#[tauri::command]
pub fn mem_create_project(db: State<Db>, name: String) -> R<i64> {
    let c = db.0.lock().unwrap();
    c.execute("INSERT INTO projects(name) VALUES(?1)", params![name.trim()]).map_err(e)?;
    Ok(c.last_insert_rowid())
}
#[tauri::command]
pub fn mem_add_note(db: State<Db>, project: i64, body: String) -> R<i64> {
    let c = db.0.lock().unwrap();
    c.execute("INSERT INTO notes(project_id,body) VALUES(?1,?2)", params![project, body]).map_err(e)?;
    let id = c.last_insert_rowid(); index(&c, "note", project, id, &body); Ok(id)
}
#[tauri::command]
pub fn mem_start_session(db: State<Db>, project: i64, intent: String) -> R<i64> {
    let c = db.0.lock().unwrap();
    c.execute("INSERT INTO sessions(project_id,intent) VALUES(?1,?2)", params![project, intent]).map_err(e)?;
    Ok(c.last_insert_rowid())
}
#[tauri::command]
pub fn mem_end_session(db: State<Db>, id: i64, summary: String, source: Option<String>) -> R<()> {
    let c = db.0.lock().unwrap();
    let src = match source.as_deref() { Some("ai") => "ai", Some("ai-edited") => "ai-edited", _ => "typed" };
    c.execute("UPDATE sessions SET ended_at=datetime('now'), summary=?2, summary_source=?3 WHERE id=?1", params![id, summary, src]).map_err(e)?;
    let p: i64 = c.query_row("SELECT project_id FROM sessions WHERE id=?1", params![id], |r| r.get(0)).map_err(e)?;
    index(&c, "session", p, id, &summary); Ok(())
}
#[tauri::command]
pub fn mem_checkpoint(db: State<Db>, project: i64, session: Option<i64>, note: String, windows: String) -> R<i64> {
    let c = db.0.lock().unwrap();
    c.execute("INSERT INTO checkpoints(project_id,session_id,note,windows_json) VALUES(?1,?2,?3,?4)", params![project, session, note, windows]).map_err(e)?;
    let id = c.last_insert_rowid(); index(&c, "checkpoint", project, id, &note); Ok(id)
}
#[tauri::command]
pub fn mem_timeline(db: State<Db>, project: i64) -> R<Vec<Value>> {
    let c = db.0.lock().unwrap();
    rows(&c, "SELECT 'session', COALESCE(NULLIF(summary,''),intent), started_at, NULL, id FROM sessions WHERE project_id=?1 AND ended_at IS NOT NULL
        UNION ALL SELECT 'note', body, created_at, NULL, id FROM notes WHERE project_id=?1
        UNION ALL SELECT 'checkpoint', CASE WHEN note='' THEN 'Checkpoint' ELSE note END, created_at, windows_json, id FROM checkpoints WHERE project_id=?1
        ORDER BY 3 DESC LIMIT 50", params![project],
        |r| Ok(json!({"kind":r.get::<_,String>(0)?,"text":r.get::<_,String>(1)?,"when":r.get::<_,String>(2)?,"windows":r.get::<_,Option<String>>(3)?,"ref":r.get::<_,i64>(4)?})))
}
#[tauri::command]
pub fn mem_search(db: State<Db>, project: i64, q: String) -> R<Vec<Value>> {
    let m = q.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).map(|t| format!("\"{t}\"*")).collect::<Vec<_>>().join(" OR ");
    if m.is_empty() { return Ok(vec![]); }
    let c = db.0.lock().unwrap();
    rows(&c, "SELECT kind,ref,ts,body FROM idx WHERE idx MATCH ?1 AND project_id=?2 ORDER BY rank LIMIT 8", params![m, project.to_string()],
        |r| Ok(json!({"kind":r.get::<_,String>(0)?,"ref":r.get::<_,String>(1)?,"when":r.get::<_,String>(2)?,"text":r.get::<_,String>(3)?})))
}
fn dump(c: &Connection, t: &str) -> R<Value> {
    let mut s = c.prepare(&format!("SELECT * FROM {t}")).map_err(e)?;
    let n: Vec<String> = s.column_names().iter().map(|x| x.to_string()).collect();
    let it = s.query_map([], |r| {
        let mut m = Map::new();
        for (i, k) in n.iter().enumerate() {
            let v: Sql = r.get(i)?;
            m.insert(k.clone(), match v { Sql::Integer(x) => json!(x), Sql::Real(x) => json!(x), Sql::Text(x) => json!(x), _ => Value::Null });
        }
        Ok(Value::Object(m))
    }).map_err(e)?;
    it.collect::<Result<Vec<_>, _>>().map(Value::Array).map_err(e)
}
#[tauri::command]
pub fn mem_export(db: State<Db>) -> R<String> {
    let c = db.0.lock().unwrap();
    let v = json!({"projects":dump(&c,"projects")?,"sessions":dump(&c,"sessions")?,"notes":dump(&c,"notes")?,"checkpoints":dump(&c,"checkpoints")?,"actions":dump(&c,"actions")?});
    serde_json::to_string_pretty(&v).map_err(|x| x.to_string())
}
#[tauri::command]
pub fn mem_delete_all(db: State<Db>) -> R<Value> {
    let c = db.0.lock().unwrap();
    c.execute_batch("DELETE FROM idx; DELETE FROM actions; DELETE FROM briefings; DELETE FROM checkpoints; DELETE FROM notes; DELETE FROM sessions; DELETE FROM projects;").map_err(e)?;
    Ok(json!({"overwritten": shred(&c)}))
}
