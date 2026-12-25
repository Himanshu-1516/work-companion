const fs=require('fs');
const html=fs.readFileSync(require('path').join(__dirname,'..','..','src','index.html'),'utf8');
let js=html.slice(html.indexOf('<script>')+8,html.lastIndexOf('</script>'));
js+="\nglobalThis.__S=S;globalThis.__P=P;globalThis.__R=R;";

// ---------- fake DOM ----------
const sheets=[];const reg={};
function El(tag){const cls=new Set();return{tag,innerHTML:'',value:'',checked:false,scrollTop:0,offsetWidth:0,dataset:{},style:{setProperty(){},},
 classList:{add:(...a)=>a.forEach(x=>cls.add(x)),remove:(...a)=>a.forEach(x=>cls.delete(x)),contains:x=>cls.has(x),_s:cls},
 set className(v){String(v).split(/\s+/).forEach(x=>x&&cls.add(x))},get className(){return[...cls].join(' ')},
 addEventListener(t,f){(this._h=this._h||{})[t]=f},remove(){cls.add('gone')},contains(){return false},
 querySelector(sel){return sel==='.sb2'?{scrollTop:0}:(reg[sel]||null)},querySelectorAll(){return[]},setPointerCapture(){},focus(){}}}
const named={};['#sb','#edge','#home','#toast','#view','#desk','#hint','#openbtn'].forEach(k=>named[k]=El('x'));
const sb=named['#sb'];
sb.insertBefore=(el)=>sheets.push(el);
sb.querySelectorAll=(sel)=>sel==='[data-r]:checked'?checked.map(i=>({dataset:{r:String(i)}})):sel==='.pg.sp:not(.gone)'?sheets.filter(s=>s.classList._s.has('sp')&&!s.classList._s.has('gone')):[];
sb.querySelector=(sel)=>reg[sel]||null;
global.document={querySelector:(s)=>named[s]||reg[s]||null,createElement:()=>El('div'),body:El('body'),documentElement:El('html'),addEventListener(){}, activeElement:null};
document.documentElement.dataset={};
global.window=global;global.requestAnimationFrame=f=>f();
global.localStorage={getItem:()=>null,setItem(){}};
global.navigator={clipboard:{writeText:async()=>{}}};

// ---------- mock backend ----------
const WINS=[{title:'rerank_eval.py - hybrid-rag - Visual Studio Code',exe:'Code.exe',path:'C:\\Apps\\Code.exe',x:0,y:0,w:1200,h:800,minimized:false,maximized:false},{title:'BEIR paper - Chrome',exe:'chrome.exe',x:1200,y:0,w:700,h:800,minimized:false},{title:'Notes',exe:'notepad.exe',x:10,y:10,w:300,h:300,minimized:true}];let checked=[];const calls=[];let mode={};
const db={
 ai_status:()=>mode.status||{enabled:true,has_key:true,model:'gemini-3.5-flash-lite',titles:false},
 mem_projects:()=>[{id:1,name:'Proj',status:'Active',notes:2,sessions:1,checkpoints:0}],
 mem_timeline:()=>[{kind:'checkpoint',text:'ck',when:'2026-11-25 11:00:00',windows:JSON.stringify(WINS),ref:3},{kind:'note',text:'Tried bge reranker',when:'2026-11-25 10:00:00',windows:null,ref:5},{kind:'session',text:'Wired BM25',when:'2026-11-24 09:00:00',windows:null,ref:2}],
 ai_state:()=>mode.state(),
 ai_briefing:(a)=>{mode.state=()=>({actions:[{id:8,title:'New idea',detail:'d',priority:'Medium',why:'because',evidence:['note:5','session:2'],status:'new'}],briefing:{stopped:'You were tuning the reranker.',facts:[{text:'Recall rose',evidence:['note:5']}],source_hash:'6-2-0',generated_at:'x'},current_hash:'6-2-0'});return {ok:1}},
 ai_session_summary:()=>mode.sum(),
 mem_start_session:()=>9, mem_end_session:()=>null, ai_action_update:()=>null,
 ai_search:()=>mode.search(), ai_configure:()=>null, ai_set_key:()=>null, ai_clear_key:()=>null, ai_test:()=>null,
 restore_get_config:()=>({allow_launch:false}), restore_set_config:()=>null, restore_plan:()=>mode.plan(), restore_apply:()=>mode.apply(), restore_undo:()=>mode.undo(), list_windows:()=>[], apply_settings:()=>null,set_privacy:()=>null,get_autostart:()=>false,set_activate:()=>null,hide_window:()=>null};
const T={core:{invoke:async(c,a)=>{calls.push([c,a]);if(!db[c])throw new Error('no mock '+c);return db[c](a)}},event:{listen(){}}};
global.__TAURI__=T;

mode.state=()=>({actions:[{id:7,title:'Do X',detail:'d',priority:'High',why:'w',evidence:['note:5'],status:'new'}],
 briefing:{stopped:'You were fixing X.',facts:[{text:'F1',evidence:['note:5']}],source_hash:'5-2-0',generated_at:'x'},current_hash:'6-2-0'});

eval(js);
const wait=(ms=30)=>new Promise(r=>setTimeout(r,ms));
const click=(a,extra={})=>sb._h.click({target:{closest:()=>({dataset:{a,...extra}})}});
let fails=0;const ok=(c,m)=>{console.log((c?'PASS ':'FAIL ')+m);if(!c)fails++};
const hhtml=()=>named['#home'].innerHTML, shtml=()=>{const s=sheets.filter(x=>!x.classList._s.has('gone'));return s.length?s[s.length-1].innerHTML:''};
const called=(c)=>calls.filter(x=>x[0]===c);

(async()=>{
 await wait(60);
 click('sw',{k:'db1'});await wait(700);
 ok(__P.db1.resRaw.length===3&&__P.db1.resRaw[0].path==='C:\\Apps\\Code.exe','latest checkpoint kept raw (with path) for restoring');
 ok(called('restore_get_config').length===1&&__S.rs.allowLaunch===false,'launch permission loaded, off by default');

 // ---- open the restore sheet: preview only, nothing changes ----
 mode.plan=async()=>[{index:0,exe:'Code.exe',title:WINS[0].title,state:'exact',reason:''},{index:1,exe:'chrome.exe',title:WINS[1].title,state:'similar',reason:'The open window has a different title'},{index:2,exe:'notepad.exe',title:'Notes',state:'minimized',reason:'It was minimized when saved'},{index:3,exe:'figma.exe',title:'Design',state:'launch',reason:'Not running. Only the app will be started'},{index:4,exe:'keepass.exe',title:'vault',state:'blocked',reason:'This app is in Excluded apps'}];
 click('restore');
 ok(__S.sheet==='restore'&&shtml().includes('checking your open windows'),'opens immediately with a loading state');
 await wait();
 ok(called('restore_plan').length===1&&called('restore_plan')[0][1].windows.length===3,'asks the backend to plan from the saved windows');
 const h=shtml();
 ok(h.includes('2 of 5 windows are open now'),'counts open windows');
 ok(/data-r="0" checked /.test(h)&&/data-r="1" checked /.test(h),'running windows are pre-ticked');
 ok(/data-r="3"  *>/.test(h)||/data-r="3"\s*>/.test(h)||(/data-r="3"/.test(h)&&!/data-r="3" checked/.test(h)&&!/data-r="3"\s+disabled/.test(h)),'start-app item is NOT pre-ticked but can be ticked');
 ok(/data-r="2"[^>]*disabled/.test(h)&&/data-r="4"[^>]*disabled/.test(h),'minimized and blocked items cannot be ticked');
 ok(h.includes('never closes anything')&&h.includes('cannot reopen files, folders or browser tabs'),'states plainly what it does and cannot do');
 ok(!h.includes('Phase 5'),'old "arrives in Phase 5" note is gone for real projects');
 ok(called('restore_apply').length===0,'previewing applied nothing');

 // ---- apply ----
 checked=[0,1];
 mode.apply=async()=>({results:[{index:0,status:'arranged',detail:'Moved back to where it was'},{index:1,status:'failed',detail:'Windows would not let it be moved. If the app runs as administrator, Work Companion cannot move it'}],undo:[{hwnd:100,pid:7,x:5,y:5,w:900,h:700,minimized:false,maximized:false}]});
 click('dorest');
 ok(__S.sheet==='restored'&&shtml().includes('Restoring…'),'shows progress');
 await wait();
 const ap=called('restore_apply')[0][1];
 ok(JSON.stringify(ap.picks)==='[0,1]'&&ap.windows.length===3&&!('action' in ap)&&!JSON.stringify(ap).includes('hwnd'),'sends only picked indexes and saved windows: no actions, no window handles');
 let r=shtml();
 ok(r.includes('1 of 2 done')&&r.includes('Nothing was closed')&&r.includes('Moved back to where it was')&&r.includes('cannot move it'),'results show success and the administrator failure honestly');
 ok(r.includes('Undo layout'),'undo offered');
 mode.undo=async()=>1;
 click('undorest');await wait();
 ok(called('restore_undo').length===1&&called('restore_undo')[0][1].items[0].hwnd===100,'undo sends back exactly what the backend returned');
 ok(!shtml().includes('Undo layout')&&shtml().includes('Back to sidebar'),'after undo the button is gone (cannot be applied twice)');
 mode.undo=async()=>{throw 'boom'};__S.rr.undo=[{hwnd:1,pid:1,x:0,y:0,w:1,h:1,minimized:false,maximized:false}];click('undorest');await wait();
 ok(__S.rr.undo.length===1,'a failed undo keeps the undo data so it can be retried');

 // ---- nothing ticked ----
 click('back');click('restore');await wait();checked=[];click('dorest');await wait();
 ok(__S.sheet==='restore'&&called('restore_apply').length===1,'nothing ticked: no call, stays on the sheet');

 // ---- paused capture / backend refusal shown, not hidden ----
 click('back');mode.plan=async()=>{throw 'Capture is paused. Resume it in Settings to restore a workspace.'};
 click('restore');await wait();
 ok(shtml().includes('Capture is paused')&&/disabled>Restore selected/.test(shtml()),'backend refusal is shown and Restore is disabled');

 // ---- demo project still simulates ----
 click('back');click('sw',{k:'rag'});click('restore');
 ok(shtml().includes('Demo data')&&called('restore_plan').length===3,'demo project: simulation, backend never asked');

 // ---- settings toggle ----
 click('back');click('set');
 ok(shtml().includes('Allow starting apps')&&shtml().includes('never a file'),'launch permission is in Settings');
 sb._h.input({target:{dataset:{n:'rs-launch'},checked:true}});await wait();
 ok(called('restore_set_config').slice(-1)[0][1].allowLaunch===true&&__S.rs.allowLaunch===true,'permission saved to the backend');

 console.log(fails?('\n'+fails+' FAILED'):'\nALL PASSED');process.exit(fails?1:0);
})().catch(e=>{console.log('HARNESS ERROR',e);process.exit(2)});
