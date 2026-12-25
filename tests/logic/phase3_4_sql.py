import os as _os
ROOT=_os.path.abspath(_os.path.join(_os.path.dirname(__file__),'..','..'))
import re,sqlite3,json
db=open(ROOT+'/src-tauri/src/db.rs').read()
ai=open(ROOT+'/src-tauri/src/ai.rs').read()
def const(src,name):
    m=re.search(r'const '+name+r': &str = "(.*?)";\n',src,re.S); return m.group(1)
SCHEMA=const(db,'SCHEMA').replace('\\n','\n'); MIG=const(db,'MIGRATE_1')
ok=lambda c,m:print(('PASS ' if c else 'FAIL ')+m)

# --- Phase 3 database with real data, then migrate (existing-user path) ---
c=sqlite3.connect(':memory:'); c.executescript(SCHEMA)
c.execute("insert into projects(name) values('P')"); c.execute("insert into sessions(project_id,intent) values(1,'old session')")
c.execute("update sessions set ended_at=datetime('now'),summary='did stuff' where id=1")
for i,b in enumerate(['Changed the reranking model to bge-reranker-base, recall rose','Embedding batch job runs out of memory on 16 GB','Decision: chunk size 512']):
    c.execute("insert into notes(project_id,body) values(1,?)",(b,)); c.execute("insert into idx(body,kind,project_id,ref,ts) values(?,?,?,?,datetime('now'))",(b,'note','1',str(i+1)))
c.execute("insert into checkpoints(project_id,session_id,note,windows_json) values(1,1,'ckpt note','[{\"exe\":\"code.exe\",\"title\":\"x\"}]')")
c.executescript(MIG) if False else None
v=c.execute('pragma user_version').fetchone()[0]; ok(v==0,'phase 3 db starts at user_version 0')
c.executescript(MIG); ok(c.execute('pragma user_version').fetchone()[0]==1,'migration sets user_version=1')
cols=[r[1] for r in c.execute('pragma table_info(sessions)')]; ok('summary_source' in cols,'sessions.summary_source added, old rows kept')
ok(c.execute('select count(*) from notes').fetchone()[0]==3 and c.execute("select summary from sessions").fetchone()[0]=='did stuff','existing data untouched')
# fresh DB path
f=sqlite3.connect(':memory:'); f.executescript(SCHEMA); f.executescript(MIG); ok(f.execute('pragma user_version').fetchone()[0]==1,'fresh db migrates too')
# migrating twice is a no-op in code (guarded by user_version); verify the guard condition would skip
ok(c.execute('pragma user_version').fetchone()[0]>=1,'second launch: v>=1 so migration is skipped')

def sql(name_start):
    m=re.search(r'"('+re.escape(name_start)+r'.*?)"',ai,re.S); return m.group(1).replace('\\\n','').replace("\\'","'")
# --- src_hash ---
h=c.execute(sql("SELECT (SELECT IFNULL(MAX(id),0) FROM notes"),(1,)).fetchone()[0]
ok(h=='3-1-1',f'source hash = {h}')
c.execute("insert into notes(project_id,body) values(1,'new')"); h2=c.execute(sql("SELECT (SELECT IFNULL(MAX(id),0) FROM notes"),(1,)).fetchone()[0]
ok(h2=='4-1-1' and h2!=h,'hash changes when a note is saved')

# --- upsert briefing, actions lifecycle ---
up=sql("INSERT INTO briefings(project_id")
c.execute(up,(1,'S','[]','3-1-1','m')); c.execute(up,(1,'S2','[{"text":"a"}]','4-1-1','m'))
ok(c.execute('select count(*),max(stopped) from briefings').fetchone()==(1,'S2'),'briefing upsert replaces, one row per project')
ins=sql("INSERT INTO actions(project_id,title")
for t,p in [('Low one','Low'),('High one','High'),('Mid one','Medium')]: c.execute(ins,(1,t,'d',p,'w','["note:1"]'))
c.execute("update actions set status='postponed' where title='High one'")
c.execute("update actions set status='dismissed' where title='Low one'")
rows=c.execute(sql("SELECT id,title,detail,priority,why,evidence,status FROM actions")  ,(1,)).fetchall()
ok([r[1] for r in rows]==['Mid one','High one'],'view: dismissed hidden, postponed sorted last: '+str([r[1] for r in rows]))
c.execute("insert into actions(project_id,title,status,edited) values(1,'User edited','new',1)")
c.execute("insert into actions(project_id,title) values(1,'Unreviewed')")
c.execute(sql("DELETE FROM actions WHERE project_id=?1 AND status='new'"),(1,))
left=sorted(r[0] for r in c.execute('select title from actions'))
ok(left==['High one','Low one','User edited'] or 'Unreviewed' not in left and 'User edited' in left,'refresh deletes unreviewed suggestions only, keeps edited/accepted/postponed/dismissed: '+str(left))
kept={r[0] for r in c.execute(sql("SELECT lower(title) FROM actions WHERE project_id=?1 AND (status!='new' OR edited=1)"),(1,))}
ok({'high one','low one','user edited'}<=kept,'dedupe list includes dismissed + edited titles')

# --- candidate search: expansion terms + recents, FTS prefix OR query with quoting ---
def fts(terms):
    w=[];seen=set()
    for t in terms:
        for x in re.split(r'[^0-9A-Za-z]+',t):
            x=x.lower()
            if len(x)>1 and x not in seen: seen.add(x); w.append(f'"{x}"*')
    return ' OR '.join(w)
q=fts(['switched the ranking model','reranker','re-ranker','"; DROP TABLE x;--'])
hit=c.execute(sql("SELECT kind,ref,ts,body FROM idx WHERE idx MATCH"),(q,'1')).fetchall()
ok(any('reranking' in r[3] or 'bge' in r[3] for r in hit),'expanded terms ("reranker") find the note that says "reranking": '+str(len(hit))+' hits')
ok(c.execute("select count(*) from notes").fetchone()[0]==4,'hostile query text is inert (tokens only [A-Za-z0-9])')
rec=c.execute(sql("SELECT kind,ref,ts,body FROM idx WHERE project_id=?1 ORDER BY ts DESC"),('1',)).fetchall()
ok(len(rec)==3,'recent-items query runs on idx without MATCH')
# --- session summary window queries ---
st=c.execute("select started_at from sessions where id=1").fetchone()[0]
n=c.execute(sql("SELECT id,body,created_at FROM notes WHERE project_id=?1 AND confirmed=1 AND created_at>=?2"),(1,st)).fetchall()
ok(len(n)==4,'notes since session start (>= same-second included): '+str(len(n)))
k=c.execute(sql("SELECT id,note,windows_json,created_at FROM checkpoints WHERE project_id=?1 AND created_at>=?2"),(1,st)).fetchall()
ok(len(k)==1,'checkpoints since session start')
# FK cascade for new tables
c.execute('pragma foreign_keys=ON'); c.execute('delete from projects where id=1')
ok(c.execute('select count(*) from actions').fetchone()[0]==0 and c.execute('select count(*) from briefings').fetchone()[0]==0,'deleting a project cascades to actions + briefing')
