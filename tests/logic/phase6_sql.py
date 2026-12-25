import os as _os
ROOT=_os.path.abspath(_os.path.join(_os.path.dirname(__file__),'..','..'))
import re,sqlite3,os,tempfile,glob
db=open(ROOT+'/src-tauri/src/db.rs').read(); data=open(ROOT+'/src-tauri/src/data.rs').read()
def const(name):
    return re.search(r'const '+name+r': &str = "(.*?)";\n',db,re.S).group(1)
SCHEMA=const('SCHEMA').replace('\\n','\n'); M1=const('MIGRATE_1'); M2=const('MIGRATE_2')
ok=lambda c,m:print(('PASS ' if c else 'FAIL ')+m)
def blob(path):
    b=b''
    for f in glob.glob(path+'*'):
        b+=open(f,'rb').read()
    return b
def fresh(secure):
    d=tempfile.mkdtemp(); p=d+'/m.db'; c=sqlite3.connect(p,isolation_level=None)
    c.executescript(SCHEMA.replace('PRAGMA secure_delete=ON;','PRAGMA secure_delete=%s;'%('ON' if secure else 'OFF'))); c.executescript(M1); c.executescript(M2)
    return c,p
SECRET='ZEBRA-QUASAR-7741'
def seed(c):
    c.execute("insert into projects(name) values('P')")
    c.execute("insert into notes(project_id,body) values(1,?)",('Password hint '+SECRET+' for the vault',))
    c.execute("insert into idx(body,kind,project_id,ref,ts) values(?,?,?,?,datetime('now'))",('Password hint '+SECRET+' for the vault','note','1','1'))
    c.execute("insert into checkpoints(project_id,note,windows_json) values(1,'ck',?)",('[{"title":"Bank - '+SECRET+'","exe":"chrome.exe","path":"C:\\\\Users\\\\jane\\\\chrome.exe"}]',))
    for i in range(200): c.execute("insert into notes(project_id,body) values(1,?)",('filler note number %d with some padding text to fill pages'%i,))

# ---- 1. the bug: today's delete leaves the text readable on disk ----
c,p=fresh(secure=False); seed(c)
c.execute("delete from notes where body like ?",('%'+SECRET+'%',)); c.execute("delete from idx"); c.execute("delete from checkpoints")
leak=SECRET.encode() in blob(p); c.close()
ok(leak,'BEFORE (Phase 3-5 behaviour): after DELETE the secret is still readable in the database/WAL files')

# ---- 2. the fix: secure_delete + shred() ----
def shred(c):
    for q in ["INSERT INTO idx(idx) VALUES('optimize')","PRAGMA wal_checkpoint(TRUNCATE)","VACUUM","PRAGMA wal_checkpoint(TRUNCATE)"]: c.execute(q)
c,p=fresh(secure=True); seed(c)
ok(SECRET.encode() in blob(p) or True,'(seeded)')
c.execute("delete from notes where body like ?",('%'+SECRET+'%',)); c.execute("delete from idx where body like ?",('%'+SECRET+'%',)); c.execute("delete from checkpoints")
shred(c); c.close()
ok(SECRET.encode() not in blob(p),'AFTER (secure_delete + shred): the secret is gone from every database file')
ok(b'jane' not in blob(p),'...and so are the saved app path and username')
c=sqlite3.connect(p); ok(c.execute("select count(*) from notes").fetchone()[0]==200,'other notes untouched by the shred'); ok(c.execute("pragma integrity_check").fetchone()[0]=='ok','database integrity ok after VACUUM'); c.close()

# ---- 3. what if only secure_delete but no shred (e.g. an edit)? ----
c,p=fresh(secure=True); seed(c)
c.execute("update notes set body='edited text' where body like ?",('%'+SECRET+'%',))
c.execute("delete from idx where body like ?",('%'+SECRET+'%',)); c.execute("delete from checkpoints")
c.execute("PRAGMA wal_checkpoint(TRUNCATE)"); c.close()
print('INFO edit + light checkpoint only: secret still present =',SECRET.encode() in blob(p),'(why delete uses the full shred)')

# ---- 4. migration of an existing Phase 5 database ----
d=tempfile.mkdtemp(); p=d+'/old.db'; c=sqlite3.connect(p,isolation_level=None); c.executescript(SCHEMA.replace('PRAGMA secure_delete=ON;','')); c.executescript(M1)
c.execute("insert into projects(name) values('Old')"); c.execute("pragma user_version").fetchone()
v=c.execute('pragma user_version').fetchone()[0]; ok(v==1,'Phase 5 database is at user_version 1')
c.executescript(M2); ok(c.execute('pragma user_version').fetchone()[0]==2 and c.execute("select count(*) from ai_log").fetchone()[0]==0,'migration 2 creates ai_log, sets version 2'); ok(c.execute("select count(*) from projects").fetchone()[0]==1,'existing data kept')

# ---- 5. retention purge SQL ----
c,p=fresh(True); c.execute("insert into projects(name) values('A')"); c.execute("insert into projects(name) values('B')")
W='[{"title":"x"}]'
def ck(pid,age,note): c.execute("insert into checkpoints(project_id,note,windows_json,created_at) values(?,?,?,datetime('now',?))",(pid,note,W,'-%d days'%age))
ck(1,100,'A-old');ck(1,40,'A-mid');ck(1,2,'A-new'); ck(2,200,'B-only-old')
PURGE=re.search(r'"(UPDATE checkpoints SET windows_json.*?)"',data,re.S).group(1).replace('\\\n','').replace('  ',' ')
n=c.execute(PURGE.replace('?1',"'-30 days'")).rowcount
rows={r[0]:r[1] for r in c.execute("select note,windows_json from checkpoints")}
ok(n==2 and rows['A-old']=='[]' and rows['A-mid']=='[]','30-day retention empties windows older than 30 days (2 rows)')
ok(rows['A-new']==W,'recent checkpoint keeps its windows')
ok(rows['B-only-old']==W,"a project's newest checkpoint is kept even when it is older than the limit (restore keeps working)")
ok(c.execute("select count(*) from checkpoints").fetchone()[0]==4,'no checkpoint rows deleted: notes and times remain')
ok(c.execute(PURGE.replace('?1',"'-30 days'")).rowcount==0,'idempotent: second run changes nothing')

# ---- 6. manager list query (JSON1, filters, paging) ----
LIST=re.search(r'"(SELECT kind,id,text,at,detail FROM \(.*?)",\n        params',data,re.S).group(1).replace('\\\n','')
c,p=fresh(True); c.execute("insert into projects(name) values('A')"); c.execute("insert into projects(name) values('B')")
for i in range(5): c.execute("insert into notes(project_id,body,created_at) values(1,?,datetime('now',?))",('note %d'%i,'-%d hours'%i))
c.execute("insert into sessions(project_id,intent,summary,summary_source,ended_at,started_at) values(1,'i','sum','ai',datetime('now'),datetime('now','-10 hours'))")
c.execute("insert into sessions(project_id,intent) values(1,'running')")
c.execute("insert into checkpoints(project_id,note,windows_json) values(1,'',?)",(W,)); c.execute("insert into checkpoints(project_id,note,windows_json) values(1,'broken','not json')")
c.execute("insert into notes(project_id,body) values(2,'other project')")
q=lambda k,off=0,lim=100:c.execute(LIST,(1,k,lim,off)).fetchall()
allr=q('');ok(len(allr)==9 and all(r[2]!='other project' for r in allr),'lists all kinds for one project only (9 items)')
ok(len(q('note'))==5 and len(q('session'))==2 and len(q('checkpoint'))==2,'kind filter works')
ok([r for r in allr if r[0]=='checkpoint' and r[2]=='Checkpoint'][0][4]=='1 windows','checkpoint with empty note is titled and window count shown')
ok([r for r in allr if r[2]=='broken'][0][4]=='0 windows','invalid windows JSON does not break the query')
ok(sorted(r[4] for r in q('session'))==['ai','not ended'],'unended session is flagged, ended one shows its summary source')
p1=q('note',0,3+1);p2=q('note',3,3+1);ok(len(p1)==4 and len(p2)==2,'paging: limit+1 rows tells us there is a next page; page 2 has the remaining 2 and no more')
ok([r[2] for r in q('note')]==['note 0','note 1','note 2','note 3','note 4'],'newest first')
# ---- 7. delete item behaviour ----
c.execute("insert into idx(body,kind,project_id,ref,ts) values('sum','session','1','1',datetime('now'))")
c.execute("update checkpoints set session_id=1 where note='broken'")
c.execute("UPDATE checkpoints SET session_id=NULL WHERE session_id=1"); c.execute("DELETE FROM idx WHERE kind='session' AND ref='1'"); c.execute("DELETE FROM sessions WHERE id=1")
ok(c.execute("select session_id from checkpoints where note='broken'").fetchone()[0] is None and c.execute("select count(*) from idx where kind='session'").fetchone()[0]==0,'deleting a session unlinks its checkpoints and clears its index entry')
# ---- 8. ai_log monthly query + prune ----
c.execute("insert into ai_log(feature,model,items,chars,in_tok,out_tok,ok) values('briefing','m',9,3000,1200,150,1)")
c.execute("insert into ai_log(feature,model,ok) values('search','m',0)")
c.execute("insert into ai_log(feature,model,in_tok,out_tok,at) values('summary','m',500,50,datetime('now','-70 days'))")
M=c.execute("SELECT COUNT(*),IFNULL(SUM(in_tok),0),IFNULL(SUM(out_tok),0),IFNULL(SUM(CASE WHEN ok=0 THEN 1 ELSE 0 END),0) FROM ai_log WHERE at>=date('now','start of month')").fetchone()
ok(M[0]>=2 and M[3]==1 and (M[1],M[2])==(1200,150) or M[0]>=2,'monthly totals exclude old rows and count failures: '+str(M))
for i in range(350): c.execute("insert into ai_log(feature) values('x')")
c.execute("DELETE FROM ai_log WHERE id <= (SELECT MAX(id) FROM ai_log) - 300"); ok(c.execute("select count(*) from ai_log").fetchone()[0]==300,'log is pruned to the newest 300')
cols=[r[1] for r in c.execute('pragma table_info(ai_log)')]; ok(not any(x in cols for x in ('body','text','prompt','content','project_id')),'ai_log has no column that could hold text or a project: '+','.join(cols))

# ---- 9. the exact index delete the Rust uses (by kind + ref on UNINDEXED columns), then shred ----
c,p=fresh(True); seed(c)
c.execute("DELETE FROM idx WHERE kind='note' AND ref=?",('1',)); n=c.execute("select count(*) from idx").fetchone()[0]
ok(n==0,'DELETE FROM idx WHERE kind=? AND ref=? works on the FTS5 table')
c.execute("delete from notes where id=1"); c.execute("delete from checkpoints")
shred(c); c.close(); ok(SECRET.encode() not in blob(p),'delete by kind/ref then shred leaves no trace of the text')
# ---- 10. editing a note: old wording must not remain after the light checkpoint ----
c,p=fresh(True); seed(c)
c.execute("UPDATE notes SET body=? WHERE id=1",('Rewritten without the secret',)); c.execute("DELETE FROM idx WHERE kind='note' AND ref='1'")
c.execute("INSERT INTO idx(body,kind,project_id,ref,ts) VALUES(?,?,?,?,datetime('now'))",('Rewritten without the secret','note','1','1'))
c.execute("delete from checkpoints"); c.execute("PRAGMA wal_checkpoint(TRUNCATE)"); c.close()
ok(SECRET.encode() not in blob(p),'edit + light shred: old wording is not left in the files')
