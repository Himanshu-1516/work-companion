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
global.localStorage={getItem:()=>null,setItem(){}};
global.navigator={clipboard:{writeText:async()=>{}}};

// ---------- mock backend ----------
const calls=[];let mode={};
const db={
 ai_status:()=>mode.status||{enabled:true,has_key:true,model:'gemini-3.5-flash-lite',titles:false},
 mem_projects:()=>[{id:1,name:'Proj',status:'Active',notes:2,sessions:1,checkpoints:0}],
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
 ok(__P.db1&&__P.db1.real,'real project loaded');
 ok(__S.acts.db1.length===1&&__S.acts.db1[0].id===7&&__S.acts.db1[0].f==='note #5','saved action loaded with id and evidence label');
 ok(__P.db1.brief&&__P.db1.brief.stale===true&&__P.db1.stopped==='You were fixing X.','cached briefing overrides plain fallback, flagged stale');
 ok(called('ai_briefing').length===0,'no AI call at start-up while the sidebar is hidden');

 click('sw',{k:'db1'});await wait(700);
 ok(called('ai_briefing').length===1&&called('ai_briefing')[0][1].force===false,'switching to stale real project auto-refreshes (force=false)');
 ok(hhtml().includes('You were tuning the reranker.')&&hhtml().includes('AI draft'),'new briefing rendered with AI draft badge');
 ok(hhtml().includes('Written by AI from your saved notes.')&&!hhtml().includes('Newer notes'),'no longer stale');
 ok(hhtml().includes('New idea')&&hhtml().includes('note #5, session #2')&&hhtml().includes('AI suggested'),'suggested action shows why + evidence');
 click('sw',{k:'db1'});await wait(700);
 ok(called('ai_briefing').length===1,'fresh briefing: no second AI call');

 click('acc',{i:'0'});await wait();
 ok(called('ai_action_update').some(c=>c[1].id===8&&c[1].status==='accepted'),'accept persisted');
 click('snz',{i:'0'});await wait();
 ok(called('ai_action_update').some(c=>c[1].id===8&&c[1].status==='postponed'),'postpone persisted');
 click('dis',{i:'0'});await wait();
 ok(called('ai_action_update').some(c=>c[1].id===8&&c[1].status==='dismissed')&&__S.acts.db1.length===0,'dismiss persisted and removed');

 // ----- session flow with AI draft -----
 reg['#si']={value:'Tune reranker'};click('start');click('dostart');await wait();
 ok(__S.session&&__S.session.id===9,'session started with id');
 mode.sum=async()=>({summary:'You compared two rerankers.',ai:true,used:{notes:1,checkpoints:0}});
 reg['#sm']={value:'Tune reranker',disabled:true};click('endsess');
 ok(__S.sheet==='summary'&&__S.session!==null&&shtml().includes('Reading what you saved'),'end session opens summary sheet, session still open');
 await wait();
 ok(__S.sum&&__S.sum.text==='You compared two rerankers.'&&shtml().includes('You compared two rerankers.')&&shtml().includes('AI draft from what you saved')&&shtml().includes('1 note and 0 checkpoints'),'AI draft shown with basis');
 reg['#sm']={value:'You compared two rerankers.'};click('savesum');await wait();
 ok(called('mem_end_session').slice(-1)[0][1].source==='ai'&&__S.session===null,'unchanged draft stored as source=ai, session ended');

 reg['#si']={value:'Second'};click('start');click('dostart');await wait();
 click('endsess');await wait();
 reg['#sm']={value:'My own wording.'};click('savesum');await wait();
 ok(called('mem_end_session').slice(-1)[0][1].source==='ai-edited'&&called('mem_end_session').slice(-1)[0][1].summary==='My own wording.','edited draft stored as ai-edited with the person\'s text');

 // ----- AI failure never blocks ending a session -----
 reg['#si']={value:'Third'};click('start');click('dostart');await wait();
 mode.sum=async()=>{throw 'The API key was rejected. Check it in Settings.'};
 click('endsess');await wait();
 ok(shtml().includes('The API key was rejected')&&shtml().includes('You can still write a summary'),'AI error shown, still editable');
 reg['#sm']={value:'  '};click('savesum');await wait();
 ok(called('mem_end_session').slice(-1)[0][1].source==='typed'&&called('mem_end_session').slice(-1)[0][1].summary==='Third','blank + error falls back to the typed intent, source=typed');

 // ----- no AI: old behaviour -----
 mode.status={enabled:false,has_key:false,model:'',titles:false};await __R&&0;
 // search
 mode.status=undefined;
 reg['#sq']={value:'switched the ranking model'};reg['#res']={innerHTML:''};
 click('search');
 mode.search=async()=>({mode:'meaning',results:[{kind:'note',ref:'5',when:'2026-11-25',text:'Tried bge reranker',reason:'same idea, different words'}],note:null});
 click('msearch');await wait();
 ok(reg['#res'].innerHTML.includes('Tried bge reranker')&&reg['#res'].innerHTML.includes('Why it matches: same idea')&&reg['#res'].innerHTML.includes('note #5'),'meaning search renders reason + evidence');
 mode.search=async()=>({mode:'keyword',results:[],note:'Could not reach the AI service.'});
 click('msearch');await wait();
 ok(reg['#res'].innerHTML.includes('Showing keyword matches instead'),'fallback is announced');
 // stale-response guard
 let release;mode.search=()=>new Promise(r=>release=()=>r({mode:'meaning',results:[{kind:'note',ref:'1',when:'w',text:'OLD',reason:''}]}));
 click('msearch');await wait(5);
 mode.search=async()=>({mode:'meaning',results:[{kind:'note',ref:'2',when:'w',text:'NEW',reason:''}]});
 click('msearch');await wait();release();await wait();
 ok(reg['#res'].innerHTML.includes('NEW')&&!reg['#res'].innerHTML.includes('OLD'),'stale search response ignored');

 // ----- settings -----
 click('back');click('set');
 ok(shtml().includes('Use AI')&&shtml().includes('Saved in Windows Credential Manager')&&shtml().includes('type="password"'),'settings AI block renders');
 ok(!/sk-ant/.test(shtml().replace('placeholder="Replace key"','')),'no key material in the DOM');
 reg['[data-n="ai-enabled"]']={checked:true};reg['[data-n="ai-titles"]']={checked:true};reg['[data-n="ai-model"]']={value:'gemini-3.8-flash'};
 sb._h.input({target:{dataset:{n:'ai-titles'}}});await wait();
 ok(called('ai_configure').slice(-1)[0][1].titles===true&&called('ai_configure').slice(-1)[0][1].model==='gemini-3.8-flash','settings change sent to backend');
 reg['#aik']={value:'short'};click('aikey');await wait();
 ok(called('ai_set_key').length===0,'short key rejected client-side');
 reg['#aik']={value:'sk-ant-'+'x'.repeat(30)};click('aikey');await wait();
 ok(called('ai_set_key').length===1&&reg['#aik'].value==='','key sent once and the field is cleared');
 console.log(fails?('\n'+fails+' FAILED'):'\nALL PASSED');process.exit(fails?1:0);
})().catch(e=>{console.log('HARNESS ERROR',e);process.exit(2)});
