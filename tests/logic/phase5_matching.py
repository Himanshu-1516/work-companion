import os as _os
ROOT=_os.path.abspath(_os.path.join(_os.path.dirname(__file__),'..','..'))
# Line-for-line port of norm/score/make_plan from restore.rs (launch/blocked reasons simplified to strings)
def norm(t): return t.strip().lstrip('*\u25cf\u2022 ').lower()
def score(s,l):
    if not s['exe'] or s['exe'].lower()!=l['exe'].lower(): return 0
    a,b=norm(s['title']),norm(l['title'])
    if a==b: return 3
    return 2 if a and b and (a in b or b in a) else 1
def plan(saved,live,excl=(),allow=False,launchable=lambda s:False):
    pairs=[]
    for i,s in enumerate(saved):
        if s.get('min') or not s['exe'] or s['exe'].lower() in [e.lower() for e in excl]: continue
        for j,l in enumerate(live):
            sc=score(s,l)
            if sc>0: pairs.append((sc,i,j))
    pairs.sort(key=lambda p:(-p[0],p[1],p[2]))
    got=[None]*len(saved); used=set()
    for sc,i,j in pairs:
        if got[i] is not None or j in used: continue
        used.add(j); got[i]=('exact' if sc==3 else 'similar',j)
    out=[]
    for s,g in zip(saved,got):
        if g: out.append(g); continue
        if not s['exe']: out.append('blocked'); continue
        if s['exe'].lower() in [e.lower() for e in excl]: out.append('blocked'); continue
        if s.get('min'): out.append('minimized'); continue
        if not allow: out.append('blocked'); continue
        out.append('launch' if launchable(s) else 'blocked')
    return out
S=lambda exe,t,**k:{'exe':exe,'title':t,**k}; L=lambda exe,t:{'exe':exe,'title':t}
ok=lambda c,m:print(('PASS ' if c else 'FAIL ')+m)
ok(plan([S('chrome.exe','A - Chrome'),S('chrome.exe','B - Chrome')],[L('chrome.exe','B - Chrome'),L('chrome.exe','A - Chrome')])==[('exact',1),('exact',0)],'crossed order: exact titles win')
p=plan([S('chrome.exe','A'),S('chrome.exe','B')],[L('chrome.exe','Something else')]); ok(sum(1 for k in p if isinstance(k,tuple))==1 and p[1]=='blocked','one live window cannot be claimed twice')
ok(plan([S('Code.exe','\u25cf a.py - proj - Visual Studio Code')],[L('code.exe','a.py - proj - Visual Studio Code')])==[('exact',0)],'unsaved marker ignored, exe case-insensitive')
ok(plan([S('code.exe','x',min=True)],[L('code.exe','x')],allow=True)==['minimized'],'minimized when saved is left alone')
ok(plan([S('keepass.exe','vault')],[L('keepass.exe','vault')],excl=['KeePass.exe'],allow=True)==['blocked'],'excluded app never touched')
# messier real-world cases
saved=[S('chrome.exe','Paper - Chrome'),S('chrome.exe','Docs - Chrome'),S('chrome.exe','Mail - Chrome')]
live=[L('chrome.exe','Paper (2) - Chrome'),L('chrome.exe','Docs - Chrome'),L('chrome.exe','Inbox - Chrome')]
p=plan(saved,live); ok(p[1]==('exact',1),'3 browser windows: the untouched one stays exact')
ok(p[0][0]=='similar' and p[2][0]=='similar' and {p[0][1],p[2][1]}=={0,2},'titles that changed are paired as similar, no double use: '+str(p))
ok(plan([S('Code.exe','proj - Visual Studio Code')],[L('Code.exe','proj - Visual Studio Code'),L('Code.exe','other - Visual Studio Code')])==[('exact',0)],'two VS Code windows: picks the right one')
ok(plan([S('a.exe','x')],[],allow=True,launchable=lambda s:True)==['launch'],'not running + allowed + possible -> launch')
ok(plan([S('a.exe','x')],[],allow=False,launchable=lambda s:True)==['blocked'],'not running + not allowed -> not available')
big=[S('x.exe',str(i)) for i in range(25)]; p=plan(big,[L('x.exe',str(i)) for i in reversed(range(25))]); ok(all(p[i]==('exact',24-i) for i in range(25)),'25 windows, reversed live order: all exact, one-to-one')
