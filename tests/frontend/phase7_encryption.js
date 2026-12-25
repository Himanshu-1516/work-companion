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
Object.defineProperty(global,'navigator',{value:{clipboard:{writeText:async(t)=>{clip=t}}},configurable:true,writable:true});

// ---------- mock backend ----------
const WINS=[{title:'rerank_eval.py - hybrid-rag - Visual Studio Code',exe:'Code.exe',path:'C:\\Apps\\Code.exe',x:0,y:0,w:1200,h:800,minimized:false,maximized:false},{title:'BEIR paper - Chrome',exe:'chrome.exe',x:1200,y:0,w:700,h:800,minimized:false},{title:'Notes',exe:'notepad.exe',x:10,y:10,w:300,h:300,minimized:true}];let checked=[];let toasts=[];let clip=null;const calls=[];let mode={};
const db={
 ai_status:()=>mode.status||{enabled:true,has_key:true,model:'gemini-3.5-flash-lite',titles:false},
 mem_projects:()=>[{id:1,name:'Proj',status:'Active',notes:2,sessions:1,checkpoints:0}],
 mem_timeline:()=>[{kind:'checkpoint',text:'ck',when:'2026-11-25 11:00:00',windows:JSON.stringify(WINS),ref:3},{kind:'note',text:'Tried bge reranker',when:'2026-11-25 10:00:00',windows:null,ref:5},{kind:'session',text:'Wired BM25',when:'2026-11-24 09:00:00',windows:null,ref:2}],
 ai_state:()=>mode.state(),
 ai_briefing:(a)=>{mode.state=()=>({actions:[{id:8,title:'New idea',detail:'d',priority:'Medium',why:'because',evidence:['note:5','session:2'],status:'new'}],briefing:{stopped:'You were tuning the reranker.',facts:[{text:'Recall rose',evidence:['note:5']}],source_hash:'6-2-0',generated_at:'x'},current_hash:'6-2-0'});return {ok:1}},
 ai_session_summary:()=>mode.sum(),
 mem_start_session:()=>9, mem_end_session:()=>null, ai_action_update:()=>null,
 ai_search:()=>mode.search(), ai_configure:()=>null, ai_set_key:()=>null, ai_clear_key:()=>null, ai_test:()=>null,
 enc_status:()=>({...mode.enc}), enc_enable:()=>mode.enable(), enc_disable:()=>mode.disable(), enc_recovery_key:()=>mode.rk(), enc_delete_backups:()=>mode.delbak(), data_get_config:()=>({retention_days:mode.ret||0}), data_set_config:(a)=>{mode.ret=a.retention_days;return {forgotten:mode.forgot||0}}, data_list:(a)=>mode.list(a), data_update_note:()=>({overwritten:true}), data_delete_item:(a)=>mode.del(a), data_delete_project:()=>mode.delproj(), data_ai_log:()=>mode.log(), data_ai_log_clear:()=>null, mem_delete_all:()=>({overwritten:true}), restore_get_config:()=>({allow_launch:false}), restore_set_config:()=>null, restore_plan:()=>mode.plan(), restore_apply:()=>mode.apply(), restore_undo:()=>mode.undo(), list_windows:()=>[], apply_settings:()=>null,set_privacy:()=>null,get_autostart:()=>false,set_activate:()=>null,hide_window:()=>null};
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
 mode.enc={available:false,encrypted:false,has_key:false,backup_plain:false,backup_enc:false,dir:'C:\\Users\\you\\AppData\\Roaming\\app.workcompanion'};
 const KEY='ab12'.repeat(16);
 await wait(60);click('sw',{k:'db1'});await wait(700);
 ok(called('enc_status').length===1,'encryption status loaded at start');
 ok(hhtml().includes('(not encrypted)')&&!hhtml().includes('not encrypted yet'),'footer states the real status instead of "yet"');

 // ---- build without SQLCipher ----
 click('set');let h=shtml();
 ok(h.includes('Not available in this build')&&h.includes('BitLocker')&&h.includes('see the README'),'not available: says why and what protects the file meanwhile');
 ok(!h.includes('data-a="encon"'),'no Encrypt button when the build cannot do it');

 // ---- available ----
 mode.enc={...mode.enc,available:true};click('back');await sb._h.input&&0;
 await (async()=>{mode.enc.available=true;})();
 // refresh status the way the app does after settings changes
 db.enc_status=()=>({...mode.enc});click('set');
 __S.enc={...mode.enc};__R();h=shtml();
 ok(h.includes('data-a="encon"')&&h.includes('Encrypt my memory')&&h.includes('Your original is kept until you erase it'),'available: offers to encrypt and says the original is kept');
 ok(!h.includes('Show recovery key'),'recovery key not offered while unencrypted');

 // ---- two-tap confirmation, success ----
 let release;mode.enable=()=>new Promise(r=>release=()=>{mode.enc={...mode.enc,encrypted:true,has_key:true,backup_plain:true};r({recovery_key:KEY})});
 click('encon');ok(called('enc_enable').length===0&&shtml().includes('Tap again to encrypt'),'first tap only arms');
 click('encon');
 ok(called('enc_enable').length===1&&__S.eb===true&&shtml().includes('Working.')&&/data-a="encon" disabled/.test(shtml()),'second tap starts, UI shows progress and disables the button');
 click('encon');click('encon');ok(called('enc_enable').length===1,'extra taps while working are ignored (cannot start twice)');
 release();await wait(60);
 ok(__S.sheet==='reckey'&&shtml().includes(KEY)&&shtml().includes('WORKCOMPANION_DB_KEY')&&shtml().includes('clipboard history'),'recovery key shown with how to use it and the clipboard-history warning');
 ok(shtml().includes('Anyone with this key'),'warns the key grants access');
 click('copykey');await wait();ok(clip===KEY,'Copy puts the key on the clipboard');
 ok(!hhtml().includes(KEY),'key is not in the main sidebar');
 click('keydone');ok(__S.ek===null&&__S.sheet===null,'Done clears the key from memory');
 ok(hhtml().includes('(encrypted)'),'footer now says encrypted');
 click('set');h=shtml();
 ok(h.includes('encrypted with AES-256')&&h.includes('Show recovery key')&&h.includes('Turn off encryption'),'settings reflect encrypted state');
 ok(h.includes('still on this PC')&&h.includes('memory.plain.bak')&&h.includes('does not protect you until it is erased'),'warns loudly that the unencrypted copy remains, with its location');
 ok(h.includes('C:\\Users\\you\\AppData\\Roaming\\app.workcompanion\\memory.plain.bak'),'shows the full path of the backup');
 ok(!h.includes(KEY),'settings never show the key');

 // ---- back button also clears a displayed key ----
 mode.rk=async()=>KEY;click('reckey');await wait();ok(__S.sheet==='reckey'&&__S.ek===KEY,'Show recovery key reopens it on request');
 click('back');ok(__S.ek===null,'leaving the sheet any way clears the key');

 // ---- erase backup (two taps) ----
 click('set');mode.delbak=async()=>{mode.enc={...mode.enc,backup_plain:false};return{deleted:2}};
 click('delbak');ok(called('enc_delete_backups').length===0&&shtml().includes('Tap again to erase'),'erase is armed first');
 click('delbak');await wait();ok(called('enc_delete_backups').length===1&&!shtml().includes('memory.plain.bak'),'second tap erases; the warning disappears');

 // ---- failure shows inline, nothing is stuck ----
 mode.enc={...mode.enc,encrypted:false,has_key:false,backup_plain:false};__S.enc={...mode.enc};
 mode.enable=async()=>{throw 'The copy check failed for "notes": 40 rows in the original, 35 in the copy. Nothing was changed.'};
 click('back');click('set');click('encon');click('encon');await wait();
 ok(shtml().includes('copy check failed')&&shtml().includes('Nothing was changed')&&__S.eb===false,'a failed switch is explained inline and the screen is usable again');
 ok(/data-a="encon" >/.test(shtml())||!/data-a="encon" disabled/.test(shtml()),'Encrypt can be retried');

 // ---- turn off ----
 mode.enc={...mode.enc,encrypted:true,has_key:true};__S.enc={...mode.enc};__S.eerr='';
 mode.disable=async()=>{mode.enc={...mode.enc,encrypted:false,backup_enc:true}};
 click('back');click('set');click('encoff');ok(called('enc_disable').length===0&&shtml().includes('Tap again to turn off'),'turn off is armed first');
 click('encoff');await wait(60);
 ok(called('enc_disable').length===1&&shtml().includes('memory.enc.bak')&&shtml().includes('unreadable without the key'),'turning off leaves an encrypted backup, explained');
 ok(hhtml().includes('(not encrypted)'),'footer back to not encrypted');

 // ---- demo project & arming times out ----
 click('back');click('sw',{k:'rag'});ok(!hhtml().includes('(encrypted)'),'(demo footer unaffected)');
 console.log(fails?('\n'+fails+' FAILED'):'\nALL PASSED');process.exit(fails?1:0);
})().catch(e=>{console.log('HARNESS ERROR',e);process.exit(2)});
