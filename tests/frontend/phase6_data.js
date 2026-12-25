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
const WINS=[{title:'rerank_eval.py - hybrid-rag - Visual Studio Code',exe:'Code.exe',path:'C:\\Apps\\Code.exe',x:0,y:0,w:1200,h:800,minimized:false,maximized:false},{title:'BEIR paper - Chrome',exe:'chrome.exe',x:1200,y:0,w:700,h:800,minimized:false},{title:'Notes',exe:'notepad.exe',x:10,y:10,w:300,h:300,minimized:true}];let checked=[];let toasts=[];const calls=[];let mode={};
const db={
 ai_status:()=>mode.status||{enabled:true,has_key:true,model:'gemini-3.5-flash-lite',titles:false},
 mem_projects:()=>[{id:1,name:'Proj',status:'Active',notes:2,sessions:1,checkpoints:0}],
 mem_timeline:()=>[{kind:'checkpoint',text:'ck',when:'2026-11-25 11:00:00',windows:JSON.stringify(WINS),ref:3},{kind:'note',text:'Tried bge reranker',when:'2026-11-25 10:00:00',windows:null,ref:5},{kind:'session',text:'Wired BM25',when:'2026-11-24 09:00:00',windows:null,ref:2}],
 ai_state:()=>mode.state(),
 ai_briefing:(a)=>{mode.state=()=>({actions:[{id:8,title:'New idea',detail:'d',priority:'Medium',why:'because',evidence:['note:5','session:2'],status:'new'}],briefing:{stopped:'You were tuning the reranker.',facts:[{text:'Recall rose',evidence:['note:5']}],source_hash:'6-2-0',generated_at:'x'},current_hash:'6-2-0'});return {ok:1}},
 ai_session_summary:()=>mode.sum(),
 mem_start_session:()=>9, mem_end_session:()=>null, ai_action_update:()=>null,
 ai_search:()=>mode.search(), ai_configure:()=>null, ai_set_key:()=>null, ai_clear_key:()=>null, ai_test:()=>null,
 data_get_config:()=>({retention_days:mode.ret||0}), data_set_config:(a)=>{mode.ret=a.retention_days;return {forgotten:mode.forgot||0}}, data_list:(a)=>mode.list(a), data_update_note:()=>({overwritten:true}), data_delete_item:(a)=>mode.del(a), data_delete_project:()=>mode.delproj(), data_ai_log:()=>mode.log(), data_ai_log_clear:()=>null, mem_delete_all:()=>({overwritten:true}), restore_get_config:()=>({allow_launch:false}), restore_set_config:()=>null, restore_plan:()=>mode.plan(), restore_apply:()=>mode.apply(), restore_undo:()=>mode.undo(), list_windows:()=>[], apply_settings:()=>null,set_privacy:()=>null,get_autostart:()=>false,set_activate:()=>null,hide_window:()=>null};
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
 ok(called('data_get_config').length===1&&__S.dc.retention===0,'retention loaded (default: keep forever)');

 // ---- open manager from the footer link ----
 const items=[{kind:'note',id:5,text:'Tried bge reranker',when:'2026-11-25 10:00:00',detail:''},{kind:'session',id:2,text:'Wired BM25',when:'2026-11-24 09:00:00',detail:'ai-edited'},{kind:'checkpoint',id:3,text:'Checkpoint',when:'2026-11-25 11:00:00',detail:'5 windows'},{kind:'session',id:9,text:'running',when:'2026-11-26 09:00:00',detail:'not ended'}];
 mode.list=async(a)=>{ if(a.offset===0)return{items:items.slice(0,2),more:true}; return{items:items.slice(2),more:false}};
 ok(hhtml().includes('data-a="manage"'),'footer has a Manage link for real projects');
 click('manage');await wait();
 ok(__S.sheet==='manage'&&called('data_list')[0][1].project===1&&called('data_list')[0][1].kind===''&&called('data_list')[0][1].limit===25,'opens and lists the first 25, all kinds');
 let h=shtml();
 ok(h.includes('Tried bge reranker')&&h.includes('Wired BM25')&&h.includes('ai-edited')&&h.includes('data-a="mgmore"'),'shows items with provenance and a Show more button');
 ok(/data-a="mgedit" data-k="note:5"/.test(h)&&!/data-a="mgedit" data-k="session/.test(h),'only notes are editable');
 click('mgmore');await wait();
 h=shtml();
 ok(called('data_list')[1][1].offset===2&&h.includes('5 windows')&&h.includes('not ended')&&!h.includes('data-a="mgmore"'),'paging appends the next page and hides Show more at the end');
 click('mgkind',{k:'note'});await wait();
 ok(called('data_list').slice(-1)[0][1].kind==='note'&&called('data_list').slice(-1)[0][1].offset===0,'kind filter restarts from the top');
 click('mgkind',{k:''});await wait();

 // ---- edit a note ----
 click('mgedit',{k:'note:5'});ok(shtml().includes('id="mgt"')&&shtml().includes('data-a="mgsave"'),'edit opens a textarea');
 reg['#mgt']={value:'Tried bge reranker v2'};click('mgsave',{k:'5'});await wait();
 ok(called('data_update_note').slice(-1)[0][1].id===5&&called('data_update_note').slice(-1)[0][1].body==='Tried bge reranker v2','edit sent to the backend');
 ok(__S.mg.edit===null,'edit mode closed after saving');

 // ---- two-tap delete ----
 mode.del=async()=>({overwritten:true});
 click('mgdel',{k:'note:5'});
 ok(called('data_delete_item').length===0&&shtml().includes('Tap again to delete'),'first tap only arms, nothing deleted');
 click('mgdel',{k:'session:2'});
 ok(called('data_delete_item').length===0,'arming a different item does not delete the first');
 click('mgdel',{k:'session:2'});await wait();
 ok(called('data_delete_item').length===1&&called('data_delete_item')[0][1].kind==='session'&&called('data_delete_item')[0][1].id===2,'second tap on the same item deletes exactly that item');
 mode.del=async()=>({overwritten:false});
 click('mgdel',{k:'note:5'});click('mgdel',{k:'note:5'});await wait();
 ok(called('data_delete_item').length===2,'(second delete issued)');

 // ---- demo project cannot use the manager ----
 click('back');click('sw',{k:'rag'});click('manage');ok(__S.sheet!=='manage','demo project: manager does not open');

 // ---- settings: retention + AI activity ----
 click('sw',{k:'db1'});await wait(50);click('set');
 ok(shtml().includes('Your data')&&shtml().includes('Forget old window lists')&&shtml().includes('newest checkpoint in each project is always kept'),'retention explained in Settings');
 ok(shtml().includes('cannot reach copies kept by an SSD'),'states the limits of deleting plainly');
 mode.forgot=3;sb._h.input({target:{dataset:{n:'dc-ret'},value:'30'}});await wait();
 ok(called('data_set_config').slice(-1)[0][1].retentionDays===30&&__S.dc.retention===30,'retention change sent (camelCase arg maps to retention_days)');
 mode.log=async()=>({entries:[{id:3,at:'2026-11-26 10:00:00',feature:'briefing',model:'gemini-3.5-flash-lite',items:9,chars:5200,titles:false,in_tok:1500,out_tok:210,ok:true},{id:2,at:'2026-11-26 09:00:00',feature:'search',model:'gemini-3.5-flash-lite',items:0,chars:300,titles:false,in_tok:0,out_tok:0,ok:false}],month:{requests:2,in_tok:1500,out_tok:210,failed:1}});
 click('ailog');await wait();h=shtml();
 ok(h.includes('This month')&&h.includes('2 requests (1 failed)')&&h.includes('1,500 tokens in')&&h.includes('Briefing')&&h.includes('9 saved items')&&h.includes('5,200 characters sent'),'log shows totals and per-request counts');
 ok(h.includes('Failed, no answer came back')&&h.includes('never the text that was sent'),'failed attempts shown; says it never holds the text');
 ok(!h.includes('window titles included'),'titles flag only shown when titles were sent');
 click('ailogclr');await wait();ok(called('data_ai_log_clear').length===1&&shtml().includes('Nothing has been sent yet'),'log can be cleared');

 // ---- delete all reports honestly ----
 click('back');click('set');click('del');click('del');await wait(100);
 ok(called('mem_delete_all').length===1,'delete all still two-tap');
 // ---- delete the whole project (last: it removes the sample project) ----
 click('back');click('sw',{k:'db1'});await wait(50);click('manage');await wait();
 mode.delproj=async()=>{mode.projs=[];return{overwritten:true}};
 const real=db.mem_projects;db.mem_projects=()=>mode.projs||real();
 click('mgdelproj');ok(called('data_delete_project').length===0&&shtml().includes('Tap again to delete the whole project'),'project delete is armed first');
 click('mgdelproj');await wait(100);
 ok(called('data_delete_project').length===1&&called('data_delete_project')[0][1].id===1,'second tap deletes the project');
 ok(__S.sheet===null&&!__P.db1&&__S.proj==='rag','project gone, sheet closed, falls back to a demo project');


 console.log(fails?('\n'+fails+' FAILED'):'\nALL PASSED');process.exit(fails?1:0);
})().catch(e=>{console.log('HARNESS ERROR',e);process.exit(2)});
