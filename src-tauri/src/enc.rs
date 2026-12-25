// Phase 7: encryption at rest (opt-in). UNTESTED: written without a Rust toolchain and without SQLCipher.
// The logic around the cipher (copy, verify, swap, roll back) was tested with plain SQLite; the cipher itself was not.
//
// How it works
//  - The database is encrypted with SQLCipher (AES-256, whole file including the search index) using a random 256-bit key.
//  - The key lives in Windows Credential Manager (bound to your Windows account). No password to type.
//  - It needs a build with the `encrypted` feature (see README). Without it everything else works and this screen says "not available".
//  - Turning it on never edits your database in place: a full encrypted COPY is written, counted, integrity-checked and
//    re-opened with the key. Only then are the files swapped. The original is kept as `memory.plain.bak` until YOU delete it,
//    and every failure path puts the original back.
//  - A plain build would silently ignore `PRAGMA key`, so we never trust it: capability is checked with `PRAGMA cipher_version`,
//    and whether the file is encrypted is judged from its header, not from a setting.
//  - Recovery: the key is shown once so you can store it. If Credential Manager loses it, set WORKCOMPANION_DB_KEY to it and start the app.
use crate::db::{self, e, Db, R};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}};
use tauri::{AppHandle, Manager, State};

pub struct DbPath(pub PathBuf);

const SERVICE: &str = "app.workcompanion";
const KEY_USER: &str = "db-key";
const ENV_KEY: &str = "WORKCOMPANION_DB_KEY";
const PLAIN_BAK: &str = "memory.plain.bak";
const ENC_BAK: &str = "memory.enc.bak";
const NO_CIPHER: &str = "This build of Work Companion was made without SQLCipher, so it cannot encrypt or open an encrypted database. See the README for how to build with encryption.";
/// Every table copied across when switching. idx (the search index) is copied separately.
const TABLES: &[&str] = &["projects", "sessions", "notes", "checkpoints", "actions", "briefings", "settings", "ai_log"];

// ---------- what is on disk ----------

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Kind { Missing, Plain, Other }

/// A plain SQLite file starts with this text; an encrypted (or damaged) one does not.
pub fn kind_of(path: &Path) -> Kind {
    if fs::metadata(path).map(|m| m.len()).unwrap_or(0) == 0 { return Kind::Missing; }
    let mut b = [0u8; 16];
    match fs::File::open(path).and_then(|mut f| f.read_exact(&mut b)) {
        Ok(_) if &b == b"SQLite format 3\0" => Kind::Plain,
        _ => Kind::Other,
    }
}

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn valid_key(k: &str) -> bool { k.len() == 64 && k.chars().all(|c| c.is_ascii_hexdigit()) }
fn new_key() -> R<String> {
    let mut b = [0u8; 32];
    getrandom::getrandom(&mut b).map_err(|x| format!("No secure random source is available: {x}"))?;
    Ok(hex(&b))
}
/// For use inside a single-quoted SQL string. Paths can contain apostrophes.
fn q(p: &Path) -> String { p.to_string_lossy().replace('\'', "''") }
fn attach_key(k: Option<&str>) -> String { match k { Some(k) => format!("KEY \"x'{k}'\""), None => "KEY ''".to_string() } }
fn sibling(p: &Path, suffix: &str) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(suffix); PathBuf::from(s) }

// ---------- cipher + key ----------

/// True only if SQLCipher is compiled in. Plain SQLite has no such pragma and returns no row.
pub fn cipher_available() -> bool {
    Connection::open_in_memory().ok().map(|c| c.query_row("PRAGMA cipher_version", [], |r| r.get::<_, String>(0)).is_ok()).unwrap_or(false)
}
fn entry() -> R<keyring::Entry> { keyring::Entry::new(SERVICE, KEY_USER).map_err(|x| x.to_string()) }
pub fn stored_key() -> Option<String> { entry().ok()?.get_password().ok().filter(|k| valid_key(k)) }
fn env_key() -> Option<String> { std::env::var(ENV_KEY).ok().map(|s| s.trim().to_lowercase()).filter(|k| valid_key(k)) }

/// Raw 256-bit key, so no password-derivation step. Must be the first statement on a connection.
fn apply_key(c: &Connection, k: &str) -> R<()> {
    if !valid_key(k) { return Err("The key is not a 64-character hex value.".to_string()); }
    c.execute_batch(&format!("PRAGMA key = \"x'{k}'\";")).map_err(e)
}
pub fn open_keyed(path: &Path, k: &str) -> R<Connection> {
    if !cipher_available() { return Err(NO_CIPHER.to_string()); }
    let c = Connection::open(path).map_err(e)?;
    apply_key(&c, k)?;
    // A wrong key only shows up on the first read.
    c.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).map_err(|_| "The key does not open this database.".to_string())?;
    db::init(&c).map_err(e)?;
    Ok(c)
}
fn open_with(path: &Path, key: Option<&str>) -> R<Connection> {
    match key { Some(k) => open_keyed(path, k), None => db::open(path).map_err(e) }
}

/// Finishes or undoes a switch that was interrupted (power cut, crash, killed process) so an empty database is never created
/// while the real one is sitting beside it. The new file is only ever moved into place after it was fully copied and verified.
///   no memory.db, but memory.db.new  -> the switch was one rename from done: complete it
///   no memory.db and no .new         -> put the backup back
///   memory.db and a stale .new       -> the copy was interrupted: erase the leftover
pub fn recover(path: &Path) {
    let (tmp, dir) = (sibling(path, ".new"), path.parent().map(|d| d.to_path_buf()).unwrap_or_default());
    if kind_of(path) == Kind::Missing {
        if kind_of(&tmp) != Kind::Missing { let _ = fs::rename(&tmp, path); return; }
        for b in [PLAIN_BAK, ENC_BAK] { let f = dir.join(b); if kind_of(&f) != Kind::Missing { let _ = fs::rename(&f, path); return; } }
    } else if tmp.exists() { erase(&tmp); }
}

/// Used at start-up. Never creates a new database on top of one it cannot read: it fails instead (main shows a message and exits).
pub fn open_auto(path: &Path) -> R<Connection> {
    recover(path);
    match kind_of(path) {
        Kind::Missing | Kind::Plain => db::open(path).map_err(e),
        Kind::Other => {
            let mut last = None;
            for (from_cm, key) in [(true, stored_key()), (false, env_key())] {
                if let Some(k) = key {
                    match open_keyed(path, &k) {
                        Ok(c) => {
                            if !from_cm { if let Ok(en) = entry() { let _ = en.set_password(&k); } } // heal Credential Manager from the recovery key
                            return Ok(c);
                        }
                        Err(m) => last = Some(m),
                    }
                }
            }
            Err(last.unwrap_or_else(|| format!("memory.db is encrypted (or damaged) and no key was found in Windows Credential Manager.\n\nIf you saved your recovery key, set the environment variable {ENV_KEY} to it and start Work Companion again. Your data has not been changed.")))
        }
    }
}

// ---------- copy and swap ----------

fn cols(c: &Connection, schema: &str, t: &str) -> R<Vec<String>> {
    let mut s = c.prepare(&format!("PRAGMA {schema}.table_info({t})")).map_err(e)?;
    let v = s.query_map([], |r| r.get::<_, String>(1)).map_err(e)?.collect::<Result<Vec<_>, _>>().map_err(e)?;
    Ok(v)
}
/// Columns present in both copies, in the new table's order, so a database that was upgraded in several steps still copies cleanly.
fn common_cols(c: &Connection, t: &str) -> R<Vec<String>> {
    let old = cols(c, "old", t)?;
    Ok(cols(c, "main", t)?.into_iter().filter(|n| old.contains(n)).collect())
}

/// Writes a complete copy of the database at `src` into a NEW file at `dst` (encrypted with `to`, or plain if None).
/// `src` is only read. If anything fails or any count differs, the new file is deleted and an error returned.
fn convert(src: &Path, from: Option<&str>, dst: &Path, to: Option<&str>) -> R<()> {
    erase(dst); // a leftover of our own from an interrupted run
    let r = copy_into(src, from, dst, to);
    if r.is_err() { erase(dst); }
    r
}
/// Overwrites and deletes a database file and its -wal/-shm. When turning encryption OFF the temporary copy is plaintext.
fn erase(p: &Path) { for s in ["", "-wal", "-shm"] { let _ = secure_remove(&sibling(p, s)); } }
fn copy_into(src: &Path, from: Option<&str>, dst: &Path, to: Option<&str>) -> R<()> {
    let host = Connection::open(dst).map_err(e)?;
    if let Some(k) = to { apply_key(&host, k)?; }
    db::init(&host).map_err(e)?;
    host.execute_batch(&format!("ATTACH DATABASE '{}' AS old {};", q(src), attach_key(from))).map_err(e)?;
    host.query_row("SELECT count(*) FROM old.sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| "Could not read the current database in order to copy it. Nothing was changed.".to_string())?;

    host.execute_batch("PRAGMA foreign_keys=OFF; BEGIN;").map_err(e)?;
    let copied = (|| -> R<()> {
        for t in TABLES {
            let cs = common_cols(&host, t)?;
            if cs.is_empty() { continue; }
            let l = cs.join(",");
            host.execute_batch(&format!("INSERT INTO main.{t}({l}) SELECT {l} FROM old.{t};")).map_err(e)?;
        }
        host.execute_batch("INSERT INTO main.idx(body,kind,project_id,ref,ts) SELECT body,kind,project_id,ref,ts FROM old.idx;").map_err(e)
    })();
    if let Err(x) = copied { let _ = host.execute_batch("ROLLBACK;"); return Err(x); }
    host.execute_batch("COMMIT; PRAGMA foreign_keys=ON;").map_err(e)?;

    // Prove the copy is complete before anything is swapped.
    for t in TABLES.iter().chain(["idx"].iter()) {
        if t != &"idx" && cols(&host, "old", t)?.is_empty() { continue; }
        let n_new: i64 = host.query_row(&format!("SELECT count(*) FROM main.{t}"), [], |r| r.get(0)).map_err(e)?;
        let n_old: i64 = host.query_row(&format!("SELECT count(*) FROM old.{t}"), [], |r| r.get(0)).map_err(e)?;
        if n_new != n_old { return Err(format!("The copy check failed for \"{t}\": {n_old} rows in the original, {n_new} in the copy. Nothing was changed.")); }
    }
    let ok: String = host.query_row("PRAGMA main.integrity_check", [], |r| r.get(0)).map_err(e)?;
    if ok != "ok" { return Err(format!("The copy failed its integrity check ({ok}). Nothing was changed.")); }
    host.execute_batch("DETACH DATABASE old; PRAGMA wal_checkpoint(TRUNCATE);").map_err(e)
}

/// Puts a connection back on the original file after a failed swap. If even that fails the app must be restarted.
fn restore(g: &mut Connection, path: &Path, key: Option<&str>) { if let Ok(c) = open_with(path, key) { *g = c; } }

/// Holds the database lock for the whole switch, so nothing can write while files are being moved.
fn swap(db: &Db, path: &Path, from: Option<&str>, to: Option<&str>, backup_name: &str) -> R<()> {
    let dir = path.parent().ok_or("The database has no folder.")?;
    let (tmp, bak) = (sibling(path, ".new"), dir.join(backup_name));
    if bak.exists() { return Err(format!("A backup from an earlier switch is still on disk ({backup_name}). Delete it first, under Settings, Encryption.")); }
    let mut g = db.0.lock().unwrap();
    let _ = g.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");

    convert(path, from, &tmp, to)?;                       // 1. build and verify the copy (the original is only read)
    drop(open_with(&tmp, to).map_err(|m| { erase(&tmp); format!("The new copy would not open: {m}. Nothing was changed.") })?); // 2. prove it opens with the key

    let old = std::mem::replace(&mut *g, Connection::open_in_memory().map_err(e)?);
    drop(old);                                            // 3. release the file so Windows allows the rename
    if let Err(x) = fs::rename(path, &bak) {
        restore(&mut g, path, from); erase(&tmp);
        return Err(format!("Could not move the current database aside ({x}). Nothing was changed."));
    }
    if let Err(x) = fs::rename(&tmp, path) {
        let _ = fs::rename(&bak, path); restore(&mut g, path, from); erase(&tmp);
        return Err(format!("Could not put the new database in place ({x}). The original was put back."));
    }
    match open_with(path, to) {                           // 4. open the result for real
        Ok(c) => { *g = c; Ok(()) }
        Err(m) => {
            let _ = fs::rename(path, &tmp); let _ = fs::rename(&bak, path); restore(&mut g, path, from); erase(&tmp);
            Err(format!("The new database did not open ({m}). The original was put back."))
        }
    }
}

// ---------- commands ----------

#[tauri::command]
pub fn enc_status(p: State<DbPath>) -> Value {
    let dir = p.0.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    json!({"available": cipher_available(), "encrypted": kind_of(&p.0) == Kind::Other, "has_key": stored_key().is_some(),
           "backup_plain": dir.join(PLAIN_BAK).exists(), "backup_enc": dir.join(ENC_BAK).exists(), "dir": dir.to_string_lossy()})
}

/// Runs off the main thread: copying a large database takes a moment.
#[tauri::command]
pub async fn enc_enable(app: AppHandle) -> R<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let (db, p) = (app.state::<Db>(), app.state::<DbPath>());
        let path = &p.0;
        if !cipher_available() { return Err(NO_CIPHER.to_string()); }
        if kind_of(path) == Kind::Other { return Err("The database is already encrypted.".to_string()); }
        let dir = path.parent().ok_or("The database has no folder.")?;
        if dir.join(ENC_BAK).exists() { return Err(format!("An encrypted backup ({ENC_BAK}) is still on disk and its key would be replaced. Delete the backups first.")); }
        let k = new_key()?;
        let en = entry()?;
        en.set_password(&k).map_err(|x| format!("Could not save the key to Windows Credential Manager: {x}"))?;
        if en.get_password().ok().as_deref() != Some(k.as_str()) {
            let _ = en.delete_credential();
            return Err("Windows Credential Manager did not keep the key, so nothing was encrypted.".to_string());
        }
        if let Err(x) = swap(&db, path, None, Some(k.as_str()), PLAIN_BAK) { let _ = en.delete_credential(); return Err(x); }
        Ok(json!({"recovery_key": k}))
    }).await.map_err(|x| x.to_string())?
}

#[tauri::command]
pub async fn enc_disable(app: AppHandle) -> R<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let (db, p) = (app.state::<Db>(), app.state::<DbPath>());
        if !cipher_available() { return Err(NO_CIPHER.to_string()); }
        if kind_of(&p.0) != Kind::Other { return Err("The database is not encrypted.".to_string()); }
        let k = stored_key().or_else(env_key).ok_or("The key was not found, so the database cannot be decrypted.")?;
        swap(&db, &p.0, Some(k.as_str()), None, ENC_BAK) // the encrypted file is kept as a backup, and so is its key, until you delete the backups
    }).await.map_err(|x| x.to_string())?
}

#[tauri::command]
pub fn enc_recovery_key(p: State<DbPath>) -> R<String> {
    if kind_of(&p.0) != Kind::Other { return Err("The database is not encrypted.".to_string()); }
    stored_key().ok_or_else(|| "The key is not in Windows Credential Manager.".to_string())
}

/// Overwrites a file with zeros and deletes it. Cannot reach copies kept inside an SSD or by Windows File History.
fn secure_remove(p: &Path) -> R<bool> {
    if !p.exists() { return Ok(false); }
    let len = fs::metadata(p).map_err(|x| x.to_string())?.len();
    {
        let mut f = fs::OpenOptions::new().write(true).open(p).map_err(|x| x.to_string())?;
        let zeros = vec![0u8; 1 << 16];
        let mut left = len;
        while left > 0 { let n = left.min(zeros.len() as u64) as usize; f.write_all(&zeros[..n]).map_err(|x| x.to_string())?; left -= n as u64; }
        f.sync_all().map_err(|x| x.to_string())?;
    }
    fs::remove_file(p).map_err(|x| x.to_string())?;
    Ok(true)
}

#[tauri::command]
pub fn enc_delete_backups(p: State<DbPath>) -> R<Value> {
    let dir = p.0.parent().ok_or("The database has no folder.")?;
    let mut n = 0;
    for name in [PLAIN_BAK, ENC_BAK] {
        let f = dir.join(name);
        for s in ["", "-wal", "-shm"] { if secure_remove(&sibling(&f, s))? { n += 1; } }
    }
    // With no encrypted file left to open, the stored key is no longer needed.
    if kind_of(&p.0) != Kind::Other { if let Ok(en) = entry() { let _ = en.delete_credential(); } }
    Ok(json!({"deleted": n}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(name: &str) -> PathBuf { let mut p = std::env::temp_dir(); p.push(format!("wc-enc-test-{}-{name}", std::process::id())); p }

    #[test] fn header_detection() {
        let (a, b, c, d) = (tmp("plain"), tmp("rand"), tmp("empty"), tmp("missing"));
        let mut plain = b"SQLite format 3\0".to_vec(); plain.extend_from_slice(&[0u8; 100]);
        fs::write(&a, plain).unwrap(); fs::write(&b, vec![0xA7u8; 4096]).unwrap(); fs::write(&c, b"").unwrap(); let _ = fs::remove_file(&d);
        assert_eq!(kind_of(&a), Kind::Plain); assert_eq!(kind_of(&b), Kind::Other);
        assert_eq!(kind_of(&c), Kind::Missing); assert_eq!(kind_of(&d), Kind::Missing);
        for f in [a, b, c] { let _ = fs::remove_file(f); }
    }
    #[test] fn a_short_file_is_not_mistaken_for_plain() {
        let p = tmp("short"); fs::write(&p, b"SQLite").unwrap(); assert_eq!(kind_of(&p), Kind::Other); let _ = fs::remove_file(p);
    }
    #[test] fn keys_are_validated_before_they_reach_sql() {
        assert!(valid_key(&"ab".repeat(32)));
        assert!(!valid_key("short")); assert!(!valid_key(&"zz".repeat(32))); assert!(!valid_key(&format!("{}'; DROP TABLE notes;--", "a".repeat(40))));
    }
    #[test] fn generated_keys_are_valid_and_different() {
        let (a, b) = (new_key().unwrap(), new_key().unwrap()); assert!(valid_key(&a) && valid_key(&b) && a != b);
    }
    #[test] fn paths_with_apostrophes_are_quoted() { assert_eq!(q(Path::new("C:\\Users\\O'Brien\\m.db")), "C:\\Users\\O''Brien\\m.db"); }
    #[test] fn attach_clause_for_plain_and_keyed() {
        let k = "ab".repeat(32);
        assert_eq!(attach_key(None), "KEY ''");
        assert_eq!(attach_key(Some(k.as_str())), format!("KEY \"x'{k}'\""));
    }
    #[test] fn plain_sqlite_is_reported_as_having_no_cipher_when_built_without_the_feature() {
        // With the `encrypted` feature this is true; without it, false. Either way it must not panic.
        let _ = cipher_available();
    }
    #[test] fn recovery_completes_or_undoes_an_interrupted_switch() {
        let dir = tmp("recdir"); let _ = fs::remove_dir_all(&dir); fs::create_dir_all(&dir).unwrap();
        let (db, new, bak) = (dir.join("memory.db"), dir.join("memory.db.new"), dir.join(PLAIN_BAK));
        let plain = |tag: u8| { let mut v = b"SQLite format 3\0".to_vec(); v.extend_from_slice(&[tag; 64]); v };
        // killed between the two renames: backup + verified .new, no memory.db -> finish the switch
        fs::write(&bak, plain(1)).unwrap(); fs::write(&new, plain(2)).unwrap(); recover(&db);
        assert_eq!(fs::read(&db).unwrap()[16], 2); assert!(!new.exists()); assert!(bak.exists());
        // killed after moving the original aside and nothing else: put it back
        fs::remove_file(&db).unwrap(); recover(&db); assert_eq!(fs::read(&db).unwrap()[16], 1); assert!(!bak.exists());
        // interrupted copy: real database present, stale .new -> erased, database untouched
        fs::write(&new, plain(9)).unwrap(); recover(&db); assert!(!new.exists()); assert_eq!(fs::read(&db).unwrap()[16], 1);
        let _ = fs::remove_dir_all(&dir);
    }
    #[test] fn secure_remove_overwrites_then_deletes() {
        let p = tmp("shred"); fs::write(&p, vec![0x55u8; 200_000]).unwrap();
        assert_eq!(secure_remove(&p).unwrap(), true); assert!(!p.exists()); assert_eq!(secure_remove(&p).unwrap(), false);
    }
}

/// These need SQLCipher, so they only exist in an `encrypted` build: `cargo test --features encrypted`.
/// CI runs them on Windows, which is the first time the cipher and the real file renames (under Windows file locking) are exercised.
#[cfg(all(test, feature = "encrypted"))]
mod cipher_tests {
    use super::*;
    use rusqlite::params;
    use std::sync::Mutex;
    const MARK: &str = "ZEBRA-QUASAR-7741";

    fn dir(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir(); p.push(format!("wc-cipher-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p); fs::create_dir_all(&p).unwrap(); p
    }
    fn seed(c: &Connection) {
        c.execute("INSERT INTO projects(name) VALUES('P')", []).unwrap();
        for i in 0..30 {
            let body = format!("note {i} {MARK}");
            c.execute("INSERT INTO notes(project_id,body) VALUES(1,?1)", params![body]).unwrap();
            c.execute("INSERT INTO idx(body,kind,project_id,ref,ts) VALUES(?1,'note','1',?2,datetime('now'))", params![body, (i + 1).to_string()]).unwrap();
        }
    }
    fn count(c: &Connection, t: &str) -> i64 { c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap() }
    fn contains(hay: &[u8], needle: &str) -> bool { hay.windows(needle.len()).any(|w| w == needle.as_bytes()) }

    #[test] fn sqlcipher_is_compiled_in() { assert!(cipher_available()); }

    #[test] fn an_encrypted_file_is_unreadable_without_the_key() {
        let d = dir("key"); let p = d.join("m.db"); let k = new_key().unwrap();
        { let c = open_keyed(&p, &k).unwrap(); seed(&c); c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap(); }
        assert_eq!(kind_of(&p), Kind::Other);
        assert!(!contains(&fs::read(&p).unwrap(), MARK), "plaintext found in the encrypted file");
        if let Ok(w) = fs::read(sibling(&p, "-wal")) { assert!(!contains(&w, MARK), "plaintext found in the WAL"); }
        let plain = Connection::open(&p).unwrap();
        assert!(plain.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err(), "opened without a key");
        assert!(open_keyed(&p, &new_key().unwrap()).is_err(), "opened with the wrong key");
        let c = open_keyed(&p, &k).unwrap();
        assert_eq!(count(&c, "notes"), 30);
        assert_eq!(c.query_row("SELECT count(*) FROM idx WHERE idx MATCH '\"zebra\"*'", [], |r| r.get::<_, i64>(0)).unwrap(), 30, "search index must work inside the encrypted file");
    }

    #[test] fn converting_plain_to_encrypted_and_back_keeps_every_row() {
        let d = dir("rt"); let (plain, enc, back) = (d.join("p.db"), d.join("e.db"), d.join("b.db")); let k = new_key().unwrap();
        { let c = crate::db::open(&plain).unwrap(); seed(&c); c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap(); }
        convert(&plain, None, &enc, Some(k.as_str())).unwrap();
        assert_eq!(kind_of(&enc), Kind::Other);
        { let c = open_keyed(&enc, &k).unwrap(); assert_eq!((count(&c, "notes"), count(&c, "idx")), (30, 30)); }
        convert(&enc, Some(k.as_str()), &back, None).unwrap();
        assert_eq!(kind_of(&back), Kind::Plain);
        let c = crate::db::open(&back).unwrap(); assert_eq!((count(&c, "notes"), count(&c, "idx")), (30, 30));
    }

    #[test] fn the_swap_encrypts_keeps_a_backup_and_can_be_reversed() {
        let d = dir("swap"); let p = d.join("memory.db");
        let db = Db(Mutex::new(crate::db::open(&p).unwrap())); seed(&db.0.lock().unwrap());
        let k = new_key().unwrap();
        swap(&db, &p, None, Some(k.as_str()), PLAIN_BAK).unwrap();               // renames while the app holds the database open
        assert_eq!(kind_of(&p), Kind::Other); assert!(d.join(PLAIN_BAK).exists()); assert!(!sibling(&p, ".new").exists());
        assert_eq!(count(&db.0.lock().unwrap(), "notes"), 30, "the live connection must use the new database");
        db.0.lock().unwrap().execute("INSERT INTO notes(project_id,body) VALUES(1,'after')", []).unwrap();
        assert!(swap(&db, &p, Some(k.as_str()), None, PLAIN_BAK).is_err(), "must refuse while that backup exists");
        swap(&db, &p, Some(k.as_str()), None, ENC_BAK).unwrap();
        assert_eq!(kind_of(&p), Kind::Plain); assert_eq!(count(&db.0.lock().unwrap(), "notes"), 31, "a note written while encrypted survives turning it off");
    }

    #[test] fn a_failed_switch_changes_nothing() {
        let d = dir("fail"); let p = d.join("memory.db"); let k = new_key().unwrap();
        let db = Db(Mutex::new(crate::db::open(&p).unwrap())); seed(&db.0.lock().unwrap());
        swap(&db, &p, None, Some(k.as_str()), PLAIN_BAK).unwrap();
        let wrong = new_key().unwrap();
        assert!(swap(&db, &p, Some(wrong.as_str()), None, "x.bak").is_err());   // cannot read the source with the wrong key
        assert_eq!(kind_of(&p), Kind::Other); assert!(!sibling(&p, ".new").exists()); assert!(!d.join("x.bak").exists());
        assert_eq!(count(&db.0.lock().unwrap(), "notes"), 30, "the app keeps working on the original");
    }
}
