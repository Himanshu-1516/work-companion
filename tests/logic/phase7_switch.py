import os as _os
ROOT=_os.path.abspath(_os.path.join(_os.path.dirname(__file__),'..','..'))
# Port of enc.rs convert()/swap() running on plain SQLite. The CIPHER is not exercised (none available here); everything around it is.
import re,sqlite3,os,tempfile,shutil,hashlib
src_db=open(ROOT+'/src-tauri/src/db.rs').read(); src_enc=open(ROOT+'/src-tauri/src/enc.rs').read()
const=lambda n:re.search(r'const '+n+r': &str = "(.*?)";\n',src_db,re.S).group(1)
SCHEMA=const('SCHEMA').replace('\\n','\n'); M1=const('MIGRATE_1'); M2=const('MIGRATE_2')
TABLES=re.search(r'const TABLES: &\[&str\] = &\[(.*?)\];',src_enc).group(1).replace('"','').replace(' ','').split(',')
IDX_SQL=re.search(r'"(INSERT INTO main\.idx\(.*?;)"',src_enc).group(1)
ok=lambda c,m:print(('PASS ' if c else 'FAIL ')+m)
def init(c): c.executescript(SCHEMA); c.executescript(M1) if c.execute('pragma user_version').fetchone()[0]<1 else None; c.executescript(M2) if c.execute('pragma user_version').fetchone()[0]<2 else None
def opendb(p): c=sqlite3.connect(p,isolation_level=None); init(c); return c
def cols(c,schema,t): return [r[1] for r in c.execute(f"PRAGMA {schema}.table_info({t})")]
class Err(Exception): pass
def convert(src,dst,fail_after_copy=False):
    if os.path.exists(dst): os.remove(dst)
    try: copy_into(src,dst,fail_after_copy)
    except Exception as x:
        for s in ('','-wal','-shm'):
            try: os.remove(dst+s)
            except OSError: pass
        raise
def copy_into(src,dst,fail_after_copy):
    h=sqlite3.connect(dst,isolation_level=None); init(h)
    h.execute("ATTACH DATABASE '%s' AS old"%src.replace("'","''"))
    h.execute("SELECT count(*) FROM old.sqlite_master").fetchone()
    h.execute("PRAGMA foreign_keys=OFF"); h.execute("BEGIN")
    try:
        for t in TABLES:
            old=cols(h,'old',t); cs=[n for n in cols(h,'main',t) if n in old]
            if not cs: continue
            l=','.join(cs); h.execute(f"INSERT INTO main.{t}({l}) SELECT {l} FROM old.{t};")
        h.execute(IDX_SQL)
    except Exception: h.execute("ROLLBACK;"); raise
    h.execute("COMMIT"); h.execute("PRAGMA foreign_keys=ON")
    for t in TABLES+['idx']:
        if t!='idx' and not cols(h,'old',t): continue
        a=h.execute(f"SELECT count(*) FROM main.{t}").fetchone()[0]; b=h.execute(f"SELECT count(*) FROM old.{t}").fetchone()[0]
        if a!=b: raise Err(f'copy check failed for {t}: {b} vs {a}')
    if h.execute("PRAGMA main.integrity_check").fetchone()[0]!='ok': raise Err('integrity')
    if fail_after_copy: raise Err('injected')
    h.execute("DETACH DATABASE old"); h.execute("PRAGMA wal_checkpoint(TRUNCATE)"); h.close()
class Holder: pass
def swap(h,path,backup,fail=None):
    d=os.path.dirname(path); tmp=path+'.new'; bak=os.path.join(d,backup)
    if os.path.exists(bak): raise Err('backup exists')
    h.conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    convert(path,tmp)
    t=sqlite3.connect(tmp); t.execute("select count(*) from sqlite_master").fetchone(); t.close()
    if fail=='open_new_fails_before_swap': 
        for sfx in ('','-wal','-shm'):
            if os.path.exists(tmp+sfx): os.remove(tmp+sfx)
        raise Err('new copy would not open')
    old=h.conn; h.conn=sqlite3.connect(':memory:'); old.close()
    def restore(): h.conn=opendb(path)
    def erase(p):
        for sfx in ('','-wal','-shm'):
            q=p+sfx
            if os.path.exists(q): open(q,'wb').write(b'\0'*os.path.getsize(q)); os.remove(q)
    try: os.rename(path,bak)
    except OSError: restore(); erase(tmp); raise Err('could not move aside')
    if fail=='crash_after_rename1': raise SystemExit('simulated kill')
    if fail=='rename2': os.rename(bak,path); restore(); erase(tmp); raise Err('could not put new in place')
    os.rename(tmp,path)
    if fail=='final_open_fails': os.rename(path,tmp); os.rename(bak,path); restore(); erase(tmp); raise Err('new did not open; original put back')
    h.conn=opendb(path)
def sha(p): return hashlib.sha256(open(p,'rb').read()).hexdigest()
SECRET='ZEBRA-QUASAR-7741'
def seed(p):
    c=opendb(p)
    c.execute("insert into projects(name) values('P1')"); c.execute("insert into projects(name) values('P2')")
    for i in range(40): c.execute("insert into notes(project_id,body,created_at) values(?,?,datetime('now',?))",(1+i%2,f'note {i} about reranker {SECRET if i==3 else ""}','-%d hours'%i)); c.execute("insert into idx(body,kind,project_id,ref,ts) values(?,?,?,?,datetime('now',?))",(f'note {i} about reranker {SECRET if i==3 else ""}','note',str(1+i%2),str(i+1),'-%d hours'%i))
    c.execute("insert into sessions(project_id,intent,summary,summary_source,ended_at) values(1,'i','did things','ai-edited',datetime('now'))")
    c.execute("insert into checkpoints(project_id,session_id,note,windows_json) values(1,1,'ck','[{\"exe\":\"a.exe\"}]')")
    c.execute("insert into checkpoints(project_id,session_id,note,windows_json) values(1,99,'dangling','[]')")  # points at a session that no longer exists
    c.execute("insert into actions(project_id,title,status,edited,evidence) values(1,'Do X','accepted',1,'[\"note:3\"]')")
    c.execute("insert into briefings(project_id,stopped,facts_json,source_hash) values(1,'S','[]','40-1-2')")
    c.execute("insert into settings(k,v) values('retention_days','30')"); c.execute("insert into ai_log(feature,model,items,chars,in_tok,out_tok) values('briefing','m',9,3000,1200,150)")
    c.execute("PRAGMA wal_checkpoint(TRUNCATE)"); return c

d=tempfile.mkdtemp(); p=os.path.join(d,"it's me","memory.db"); os.makedirs(os.path.dirname(p))   # note the apostrophe in the folder name
H=Holder(); H.conn=seed(p)
before=sha(p)
# 1. convert copies everything, search index included
tmp=p+'.new'; convert(p,tmp)
n=sqlite3.connect(tmp); o=sqlite3.connect(p)
for t in TABLES+['idx']: assert n.execute(f"select count(*) from {t}").fetchone()==o.execute(f"select count(*) from {t}").fetchone(),t
ok(True,'every table and the search index have the same row counts: '+', '.join(f"{t}={n.execute(f'select count(*) from {t}').fetchone()[0]}" for t in TABLES+['idx']))
ok(n.execute("select count(*) from idx where idx match '\"reranker\"*'").fetchone()[0]==o.execute("select count(*) from idx where idx match '\"reranker\"*'").fetchone()[0]==40,'full-text search works in the copy and finds the same 40 notes')
ok(n.execute("select count(*) from idx where body like ?",('%'+SECRET+'%',)).fetchone()[0]==1,'the exact note text is searchable in the copy')
ok(o.execute("select ts from idx where ref='5'").fetchone()==n.execute("select ts from idx where ref='5'").fetchone(),'index timestamps preserved')
ok(n.execute("select summary_source from sessions").fetchone()[0]=='ai-edited' and n.execute("select edited,status from actions").fetchone()==(1,'accepted'),'AI provenance and accepted actions preserved')
ok(n.execute("select v from settings where k='retention_days'").fetchone()[0]=='30','settings preserved')
ok(n.execute("select session_id from checkpoints where note='dangling'").fetchone()[0]==99,'a dangling reference does not block the copy (foreign keys off while copying)')
ok(n.execute("pragma integrity_check").fetchone()[0]=='ok' and n.execute("pragma user_version").fetchone()[0]==2,'copy passes integrity check and is at schema version 2')
ok(sha(p)==before,'the ORIGINAL file is byte-for-byte unchanged by convert()'); n.close(); o.close(); os.remove(tmp)

# 2. older/newer column sets
c=sqlite3.connect(p,isolation_level=None); c.execute("ALTER TABLE notes ADD COLUMN extra TEXT DEFAULT 'x'"); c.execute("ALTER TABLE sessions DROP COLUMN summary_source"); c.close()
convert(p,tmp); n=sqlite3.connect(tmp)
ok(n.execute("select count(*) from notes").fetchone()[0]==40 and n.execute("select summary_source from sessions").fetchone()[0]=='','column the original has extra is ignored; one it lacks falls back to its default')
n.close(); os.remove(tmp)
c=sqlite3.connect(p,isolation_level=None); c.execute("ALTER TABLE notes DROP COLUMN extra"); c.execute("ALTER TABLE sessions ADD COLUMN summary_source TEXT DEFAULT ''"); c.execute("update sessions set summary_source='ai-edited'"); c.close(); H.conn=sqlite3.connect(p,isolation_level=None)

# 3. verification catches a silent loss, and cleans up
c=sqlite3.connect(p,isolation_level=None); before=sha(p)
class Boom(Exception): pass
import types
orig=sqlite3.connect
def sneaky(path,*a,**k):
    cx=orig(path,*a,**k)
    if str(path).endswith('.new'):
        cx.executescript(SCHEMA); cx.executescript("CREATE TRIGGER drop_some BEFORE INSERT ON notes WHEN NEW.id%7=0 BEGIN SELECT RAISE(IGNORE); END;")
    return cx
sqlite3.connect=sneaky
try: convert(p,tmp); got='no error'
except Err as x: got=str(x)
sqlite3.connect=orig
ok('copy check failed for notes' in got,'a copy that silently lost rows is rejected: '+got)
ok(not os.path.exists(tmp)and not os.path.exists(tmp+'-wal'),'the failed copy is deleted'); ok(sha(p)==before,'original untouched after a failed copy'); c.close()

# 4. full swap, success
H.conn.close(); H.conn=sqlite3.connect(p,isolation_level=None); H.conn=opendb(p)
swap(H,p,'memory.plain.bak')
bak=os.path.join(os.path.dirname(p),'memory.plain.bak')
ok(os.path.exists(bak) and os.path.exists(p) and not os.path.exists(p+'.new'),'swap leaves the new database in place and the original as memory.plain.bak, no temp file')
ok(H.conn.execute("select count(*) from notes").fetchone()[0]==40 and H.conn.execute("select count(*) from idx").fetchone()[0]==40,'the live connection works on the new database')
ok(sqlite3.connect(bak).execute("select count(*) from notes").fetchone()[0]==40,'the backup is a complete, openable copy')
H.conn.execute("insert into notes(project_id,body) values(1,'after switch')"); ok(H.conn.execute("select count(*) from notes").fetchone()[0]==41,'writes after the switch go to the new database')
# refuse to overwrite an existing backup
try: swap(H,p,'memory.plain.bak'); got='no error'
except Err as x: got=str(x)
ok(got=='backup exists','refuses to switch again while a backup is still on disk (never overwrites it)')

# 5. failure paths always leave a working original
for mode in ('open_new_fails_before_swap','rename2','final_open_fails'):
    os.remove(bak) if os.path.exists(bak) else None
    n0=H.conn.execute("select count(*) from notes").fetchone()[0]
    try: swap(H,p,'memory.plain.bak',fail=mode); got='no error'
    except Err as x: got=str(x)
    good=(got!='no error') and os.path.exists(p) and not os.path.exists(bak) and not os.path.exists(p+'.new') and H.conn.execute("select count(*) from notes").fetchone()[0]==n0
    ok(good,f'failure "{mode}": original restored, app keeps working, no stray files ({got})')

# 6. a hostile path / apostrophes
ok("'" in p,"(the test folder name contains an apostrophe and every ATTACH above succeeded)")
# 7. header detection (mirror of kind_of)
def kind(path):
    if not os.path.exists(path) or os.path.getsize(path)==0: return 'Missing'
    b=open(path,'rb').read(16); return 'Plain' if len(b)==16 and b==b"SQLite format 3\x00" else 'Other'
rnd=os.path.join(d,'rnd'); open(rnd,'wb').write(os.urandom(4096)); sh=os.path.join(d,'sh'); open(sh,'wb').write(b'SQLite')
ok(kind(p)=='Plain' and kind(rnd)=='Other' and kind(sh)=='Other' and kind(os.path.join(d,'none'))=='Missing','header check: real SQLite file is Plain; random bytes and a truncated header are Other; absent is Missing')

# 8. crash recovery (mirror of enc::recover): kill between the renames, then 'restart'
def recover(path):
    tmp=path+'.new'; d=os.path.dirname(path)
    if kind(path)=='Missing':
        if kind(tmp)!='Missing': os.rename(tmp,path); return
        for b in ('memory.plain.bak','memory.enc.bak'):
            f=os.path.join(d,b)
            if kind(f)!='Missing': os.rename(f,path); return
    elif os.path.exists(tmp): os.remove(tmp)
if os.path.exists(bak): os.remove(bak)
n0=H.conn.execute("select count(*) from notes").fetchone()[0]
try: swap(H,p,'memory.plain.bak',fail='crash_after_rename1')
except SystemExit: pass
ok(not os.path.exists(p) and os.path.exists(bak) and os.path.exists(p+'.new'),'simulated kill between the renames: no memory.db, backup and verified .new on disk (the dangerous state)')
recover(p); H.conn=opendb(p)
ok(os.path.exists(p) and not os.path.exists(p+'.new') and H.conn.execute("select count(*) from notes").fetchone()[0]==n0,'on next start the switch is completed and ALL notes are there (no empty database is created)')
os.remove(bak); os.rename(p,bak); os.remove(p+'.new') if os.path.exists(p+'.new') else None
recover(p); ok(os.path.exists(p) and sqlite3.connect(p).execute("select count(*) from notes").fetchone()[0]==n0,'killed after moving the original aside and nothing else: the backup is put back')
open(p+'.new','wb').write(b'partial'); recover(p); ok(not os.path.exists(p+'.new') and sqlite3.connect(p).execute("select count(*) from notes").fetchone()[0]==n0,'stale temp from an interrupted copy is erased; real database untouched')
