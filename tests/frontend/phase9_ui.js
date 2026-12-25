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
sb.querySelectorAll=(sel)=>sel==='.pg.sp:not(.gone)'?sheets.filter(s=>s.classList._s.has('sp')&&!s.classList._s.has('gone')):[];
sb.querySelector=(sel)=>reg[sel]||null;
global.document={querySelector:(s)=>named[s]||reg[s]||null,createElement:()=>El('div'),body:El('body'),documentElement:El('html'),addEventListener(){}, activeElement:null};
document.documentElement.dataset={};
global.window=global;global.requestAnimationFrame=f=>f();
const store={};global.localStorage={getItem:k=>k in store?store[k]:null,setItem:(k,v)=>{store[k]=String(v)}};
global.navigator={clipboard:{writeText:async()=>{}}};

// ---------- mock backend ----------
const calls=[];let mode={};
const db={
 ai_status:()=>mode.status||{enabled:true,has_key:true,model:'gemini-3.5-flash-lite',titles:false},
 mem_projects:()=>[{id:1,name:'Alpha',status:'Active',notes:2,sessions:1,checkpoints:0},{id:2,name:'Beta',status:'Active',notes:0,sessions:0,checkpoints:0}],
 mem_add_note:()=>11, mem_checkpoint:()=>1,
 mem_timeline:()=>[{kind:'note',text:'Tried bge reranker',when:'2026-11-25 10:00:00',windows:null,ref:5},{kind:'session',text:'Wired BM25',when:'2026-11-24 09:00:00',windows:null,ref:2}],
 ai_state:()=>mode.state(),
 ai_briefing:(a)=>{mode.state=()=>({actions:[{id:8,title:'New idea',detail:'d',priority:'Medium',why:'because',evidence:['note:5','session:2'],status:'new'}],briefing:{stopped:'You were tuning the reranker.',facts:[{text:'Recall rose',evidence:['note:5']}],source_hash:'6-2-0',generated_at:'x'},current_hash:'6-2-0'});return {ok:1}},
 ai_session_summary:()=>mode.sum(),
 mem_start_session:()=>9, mem_end_session:()=>null, ai_action_update:()=>null,
 ai_search:()=>mode.search(), ai_configure:()=>null, ai_set_key:()=>null, ai_clear_key:()=>null, ai_test:()=>null,
 list_windows:()=>[], apply_settings:()=>null,set_privacy:()=>null,get_autostart:()=>false,set_activate:()=>null,hide_window:()=>null};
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
 ok(__S.proj==='db1','opens on your own project, not a demo one');
 ok(!hhtml().includes('demo project'),'no demo label on your own project');
 click('proj');ok(shtml().includes('Alpha')&&shtml().includes('Beta')&&!shtml().includes('Thesis'),'demo projects hidden once you have your own');
 click('back');
 ok(!hhtml().includes('2026-11-25 10:00'),'database (UTC) timestamps are not shown raw');
 ok(!hhtml().includes('Open last modified Python file'),'demo-only file action hidden for real projects');

 // a session stays with its project
 reg['#si']={value:'Alpha work'};click('start');click('dostart');await wait();
 click('sw',{k:'db2'});await wait();
 ok(__S.session===null&&hhtml().includes('A session is still running in <b>Alpha</b>'),'another project shows no session, only a pointer back');
 click('ckpt');await wait();
 ok(called('mem_checkpoint').slice(-1)[0][1].session===null&&called('mem_checkpoint').slice(-1)[0][1].project===2,'checkpoint on B is not attached to the session of A');
 ok(JSON.parse(store.wc_ses).db1.id===9&&store.wc_proj==='db2','running session and open project are remembered');
 click('sw',{k:'db1'});await wait();
 ok(__S.session&&__S.session.id===9&&hhtml().includes('Alpha work'),'session is back when you return to its project');

 // thought box on the home screen
 reg['#qc']={value:'  '};click('qsave');await wait();
 ok(called('mem_add_note').length===0,'blank thought is not saved');
 sb._h.input({target:{id:'qc',value:'half a thought',dataset:{}}});__R();
 ok(hhtml().includes('value="half a thought"'),'unsaved text survives a redraw');
 reg['#qc']={value:'half a thought'};click('qsave');await wait();
 ok(called('mem_add_note').slice(-1)[0][1].body==='half a thought'&&called('mem_add_note').slice(-1)[0][1].project===1&&!__S.draft.db1,'thought saved to the open project and the draft cleared');
 db.mem_add_note=()=>{throw 'disk full'};reg['#qc']={value:'keep me'};__S.draft.db1='keep me';click('qsave');await wait();
 ok(__S.draft.db1==='keep me','a failed save keeps your text');
 console.log(fails?('\n'+fails+' FAILED'):'\nALL PASSED');process.exit(fails?1:0);
})().catch(e=>{console.log('HARNESS ERROR',e);process.exit(2)});
