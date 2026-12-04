/* Functional DOM/native audit. Draw calls suppressed for software-GPU speed;
 * JavaScript UI, DOM events, WASM and simulation remain real. Not visual proof. */
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto'),{pathToFileURL}=require('node:url'),{chromium}=require('playwright');
const sha=s=>crypto.createHash('sha256').update(s).digest('hex');
(async()=>{
 const root=path.resolve(process.argv[2]||'auditoria-funcional');fs.mkdirSync(path.join(root,'web-divergencias'),{recursive:true});
 for(const name of fs.readdirSync(path.join(root,'web-divergencias')))if(!process.env.CASE_ONLY||name.startsWith(process.env.CASE_ONLY+'-'))fs.unlinkSync(path.join(root,'web-divergencias',name));
 const cases=JSON.parse(fs.readFileSync(path.join(root,'casos.json'))),native=new Map(fs.readFileSync(path.join(root,'native.tsv'),'utf8').trim().split('\n').map(line=>{const[c,i,status,obs]=line.split('\t');return[c+'/'+i,{status,obs:JSON.parse(obs)}]}));
 const browser=await chromium.launch({headless:true,args:['--no-sandbox','--use-gl=angle','--use-angle=swiftshader','--enable-unsafe-swiftshader','--disable-dev-shm-usage']});
 const only=process.env.CASE_ONLY;const previous=only?JSON.parse(fs.readFileSync(path.join(root,'resultados.json'))):null;
 const rows=previous?previous.rows.filter(r=>r.case!==only):[],errors=previous?previous.errors.filter(e=>e.case!==only):[];
 for(const c of cases){
  if(only&&c.id!==only)continue;
  const page=await browser.newPage({viewport:{width:1100,height:820},deviceScaleFactor:1});page.setDefaultTimeout(30000);page.on('pageerror',e=>errors.push({case:c.id,error:String(e)}));
  await page.addInitScript(()=>{let n=0;const raf=requestAnimationFrame;window.requestAnimationFrame=cb=>{window.__auditFrame=cb;if(n++<2)return raf(cb);return 0;};});
  await page.goto(pathToFileURL(path.resolve('jugar_autofact.html')).href);await page.waitForFunction(()=>document.querySelector('#loading')?.style.display==='none',{},{timeout:90000});
  await page.evaluate(fixture=>{
   const w=window.__ASM_WASM_EXPORTS,raw=w.autofact_step_3d;w.autofact_step_3d=(...a)=>{a[0]=0;return raw(...a);};
   const gl=document.querySelector('#screen').getContext('webgl2');for(const k of ['drawArrays','drawElements','drawArraysInstanced','drawElementsInstanced'])gl[k]=()=>{};
   const load=text=>{const a=new TextEncoder().encode(text),p=w.autofact_alloc(a.length);new Uint8Array(w.memory.buffer,p,a.length).set(a);const ok=w.autofact_import_map(p,a.length);w.autofact_dealloc(p,a.length);if(ok!==1)throw Error('fixture import failed');};
   const save=()=>{w.autofact_prepare_export();return new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.autofact_export_ptr(),w.autofact_export_len()));};
   const step=(dt=0,mx=0,my=0,pressed=0,hk=-1)=>{const p=raw(dt,1100,820,0,0,mx||my||pressed?1:0,mx,my,0,pressed,pressed,0,hk,0,0,0,1024);return Array.from(new Float32Array(w.memory.buffer,p,w.autofact_scene3d_len()));};
   const sync=()=>{for(let i=0;i<8;i++)window.__auditFrame(performance.now());};
   w.autofact_init();load(fixture);step();sync();window.__fa={w,load,save,step,sync};
  },c.fixture);
  for(let i=0;i<c.steps.length;i++){
   const s=c.steps[i];let status='ok',error=null;
   try{
    if(s.op==='absent'){
     status=await page.locator(s.web).evaluateAll(els=>els.some(el=>el.getClientRects().length&&getComputedStyle(el).visibility!=='hidden')?'present':'absent');
    }else if(s.op==='click'){
     status=await page.locator(s.web).evaluateAll(els=>{const el=els[0];if(!el||!el.getClientRects().length||getComputedStyle(el).visibility==='hidden')return 'missing';if(el.disabled)return 'disabled';el.click();return 'ok';});
    }else if(s.op==='key')await page.keyboard.press(s.arg);
    else if(s.op==='inventory')await page.keyboard.press('i');
    else if(s.op==='escape')await page.keyboard.press('Escape');
    else if(s.op==='select'||s.op==='world_click')await page.evaluate(({op,arg})=>{
     const {w,step}=window.__fa;if(op==='select'){w.autofact_inspector_action(0);step(0,0,0,0,0);}
     const[x,y]=arg.split(',').map(Number);w.autofact_minimap_pan(x,y,1100,820);const a=step(),cx=a[0]*x+a[4]*y+a[12],cy=a[1]*x+a[5]*y+a[13],cw=a[3]*x+a[7]*y+a[15],mx=(cx/cw*.5+.5)*1100,my=(.5-cy/cw*.5)*820;step(0,mx,my,1);step(0,mx,my);
    },s);
    else if(s.op==='tick')await page.evaluate(n=>{for(let i=0;i<n;i++)window.__fa.step(.05);},Number(s.arg));
    else if(s.op==='reload')await page.evaluate(()=>window.__fa.load(window.__fa.save()));
   }catch(e){status='error';error=String(e);}
   const actual=await page.evaluate(()=>{
    const f=window.__fa;f.sync();const a=f.step(),w=f.w,kind=a[103]|0;
    const cards=[...document.querySelectorAll('.research-card')];
    const open=q=>document.querySelector(q)?.classList.contains('open')||false;
    const obs={kind,info:Array.from({length:8},(_,i)=>w.autofact_machine_info(i)),items:Array.from({length:18},(_,i)=>w.autofact_machine_item(i%9,Math.floor(i/9))),bag:[],tool:w.autofact_active_tool_index(),paused:!!a[52],inventory:open('#inv-backdrop'),modal:open('#inv-backdrop')||open('#research-backdrop')||open('#machine-backdrop'),choice:kind===6||kind===10?cards.findIndex(el=>el.classList.contains('selected')):-2};
    const map=f.save(),line=map.split('\n').find(l=>l.startsWith('BACKPACK '));obs.bag=line?line.split(' ').slice(1).map(Number):Array(9).fill(0);
    return{obs,map};
   });
   const n=native.get(c.id+'/'+i),expectedMap=fs.readFileSync(path.join(root,'native',c.id+'-'+i+'.map'),'utf8');
   const differences=[];for(const k of Object.keys(actual.obs))if(JSON.stringify(n.obs[k])!==JSON.stringify(actual.obs[k]))differences.push({field:k,native:n.obs[k],web:actual.obs[k]});
   const assertions=[];for(const[k,v]of Object.entries(s.expect||{})){
    const value=(o,st,map)=>k==='save_has'?new RegExp(v,'m').test(map):k==='save_lacks'?!new RegExp(v,'m').test(map):k==='status'?st:k==='project'?o.info[3]:k==='standby'?o.info[0]:k.startsWith('item')?o.items[Number(k.slice(4))]:k.startsWith('bag')?o.bag[Number(k.slice(3))]:k.startsWith('info')?o.info[Number(k.slice(4))]:o[k];
    const target=k==='save_has'||k==='save_lacks'?true:v;assertions.push({field:k,expected:target,pattern:target===true&&typeof v==='string'?v:undefined,native:value(n.obs,n.status,expectedMap),web:value(actual.obs,status,actual.map),native_pass:value(n.obs,n.status,expectedMap)===target,web_pass:value(actual.obs,status,actual.map)===target});
   }
   const stateEqual=expectedMap===actual.map,availabilityEqual=status===n.status;
   let firstDiff=null;if(!stateEqual){const a=expectedMap.split('\n'),b=actual.map.split('\n');let j=0;while(j<Math.max(a.length,b.length)&&a[j]===b[j])j++;firstDiff={line:j+1,native:a[j]??null,web:b[j]??null};fs.writeFileSync(path.join(root,'web-divergencias',c.id+'-'+i+'.map'),actual.map);}
   const notExercised=status==='missing'&&n.status==='missing'&&stateEqual&&differences.length===0&&assertions.every(a=>a.native_pass&&a.web_pass);
   const row={not_exercised:notExercised,case:c.id,index:i,name:s.name,op:s.op,native_action:s.native,web_selector:s.web,native_status:n.status,web_status:status,state_equal:stateEqual,native_sha256:sha(expectedMap),web_sha256:sha(actual.map),observation_differences:differences,availability_equal:availabilityEqual,assertions,first_save_difference:firstDiff,error,pass:stateEqual&&availabilityEqual&&differences.length===0&&assertions.every(a=>a.native_pass&&a.web_pass)&&status!=='error'&&status!=='missing'};
   rows.push(row);console.log(c.id+'/'+i,row.pass?'PASS':'FAIL',s.name,stateEqual?'state=':'STATE≠',differences.map(d=>d.field).join(','),n.status+'/'+status);
  }
  await page.close();fs.writeFileSync(path.join(root,'resultados-parciales.json'),JSON.stringify({rows,errors},null,2));
 }
 await browser.close();rows.sort((a,b)=>cases.findIndex(c=>c.id===a.case)-cases.findIndex(c=>c.id===b.case)||a.index-b.index);const report={date_local:'2026-11-26',cases:cases.length,checkpoints:rows.length,passed:rows.filter(r=>r.pass).length,failed:rows.filter(r=>!r.pass&&!r.not_exercised).length,not_exercised:rows.filter(r=>r.not_exercised).length,exact_save_matches:rows.filter(r=>r.state_equal).length,errors,limits:['Native DesktopUi/input harness without OS window','Browser draw calls suppressed; no screenshot/pixel claims','Programmatic DOM button.click() executes real UI handlers, not native OS pointer input; no occlusion/hit-target certification','Simulation frozen for UI steps and advanced in explicit 50ms ticks','World selection uses projected pointer input via Session/WASM adapters, not OS mouse events',cases.some(c=>c.steps.some(s=>s.op==='key'&&s.arg==='F5'))?'Additional keyboard/menu cases: native real disk adapter; web memory slot. Error modes covered separately; no OS file dialog tested':'Save/load tested by in-memory import/export, not OS file dialog or disk failure modes','Canonical saves and selected observations, not entire process memory or every game behavior'],rows};
 fs.writeFileSync(path.join(root,'resultados.json'),JSON.stringify(report,null,2)+'\n');console.log('AUDIT:',report.passed,'passed,',report.failed,'failed,',report.exact_save_matches,'exact saves of',rows.length);
})().catch(e=>{console.error(e);process.exit(1)});
