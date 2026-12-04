/* Characterizes compatibility and explicit protective differences, not parity.
 * Published HTML/WASM unchanged. Uses exported map import API, no file picker. */
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),crypto=require('node:crypto'),{pathToFileURL}=require('node:url'),{chromium}=require('playwright');
(async()=>{
 const root='auditoria-integridad',cases=JSON.parse(fs.readFileSync(root+'/casos.json')),errors=[];
 const browser=await chromium.launch({headless:true,args:['--no-sandbox','--use-gl=angle','--use-angle=swiftshader','--enable-unsafe-swiftshader']});
 const page=await browser.newPage({viewport:{width:1100,height:820}});page.on('pageerror',e=>errors.push(String(e)));
 await page.addInitScript(()=>{let n=0;const raf=requestAnimationFrame;window.requestAnimationFrame=cb=>n++<2?raf(cb):0;});
 await page.goto(pathToFileURL(path.resolve('jugar_autofact.html')).href);await page.waitForFunction(()=>document.querySelector('#loading')?.style.display==='none',{},{timeout:90000});
 const native=new Map(fs.readFileSync(root+'/native.tsv','utf8').trim().split('\n').map(l=>{const[id,accepted,unchanged,inventory,status]=l.split('\t');return[id,{accepted:accepted==='true',unchanged:unchanged==='true',inventory:inventory==='true',status}];}));
 const rows=[];const sha=t=>crypto.createHash('sha256').update(t).digest('hex');
 for(const c of cases){
  const text=fs.readFileSync(root+'/fixtures/'+c.id+'.map','utf8');
  const r=await page.evaluate(text=>{
   const w=window.__ASM_WASM_EXPORTS;w.autofact_init();const a=new TextEncoder().encode(text),p=w.autofact_alloc(a.length);new Uint8Array(w.memory.buffer,p,a.length).set(a);const rc=w.autofact_import_map(p,a.length);w.autofact_dealloc(p,a.length);
   w.autofact_prepare_export();return{accepted:rc===1,map:new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.autofact_export_ptr(),w.autofact_export_len()))};
  },text);
  const n=native.get(c.id),nativeMap=fs.readFileSync(root+'/'+c.id+'.native.map','utf8');
  assert.equal(n.accepted,c.native_accept,c.id);assert.equal(r.accepted,c.web_accept,c.id);
  if(c.native_accept){assert.equal(nativeMap,r.map,c.id+' canonical parity');}
  else{assert(n.unchanged&&n.inventory,c.id+' transactional native rejection');}
  fs.writeFileSync(root+'/'+c.id+'.web.map',r.map);
  if(c.id==='intacto')fs.writeFileSync(root+'/web-export.map',r.map);
  rows.push({...c,native:n,web:{accepted:r.accepted},canonical_equal:nativeMap===r.map,native_sha256:sha(nativeMap),web_sha256:sha(r.map),expected_protective_difference:n.accepted!==r.accepted,policy_pass:true});
 }
 await browser.close();assert.deepEqual(errors,[]);
 const report={date_local:'2026-11-26',cases:rows.length,policy_passed:rows.filter(r=>r.policy_pass).length,compatible_cases:rows.filter(r=>r.native_accept&&r.web_accept).length,intended_protective_differences:rows.filter(r=>r.expected_protective_difference).length,errors,rows,limits:['Native production disk adapters + Session/menu without OS window','Web exported import API; no OS file picker','Intended native validation differences are reported, never counted as exact parity','CRC32 is accidental-corruption detection, not authentication; legacy completeness cannot be verified']};
 fs.writeFileSync(root+'/resultados.json',JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify({cases:report.cases,policy_passed:report.policy_passed,compatible:report.compatible_cases,protective_differences:report.intended_protective_differences}));
})().catch(e=>{console.error(e);process.exit(1);});
