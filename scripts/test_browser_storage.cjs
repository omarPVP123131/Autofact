/* Published unchanged WASM: fresh missing slot and corrupt import characterization.
 * Uses real DOM keyboard for F9, exported import API for bytes; no file picker. */
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{pathToFileURL}=require('node:url'),{chromium}=require('playwright');
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--no-sandbox','--use-gl=angle','--use-angle=swiftshader','--enable-unsafe-swiftshader']});
 const page=await browser.newPage({viewport:{width:1100,height:820}}),errors=[];page.on('pageerror',e=>errors.push(String(e)));
 await page.addInitScript(()=>{let n=0;const raf=requestAnimationFrame;window.requestAnimationFrame=cb=>{window.__frame=cb;return n++<2?raf(cb):0;};});
 await page.goto(pathToFileURL(path.resolve('jugar_autofact.html')).href);await page.waitForFunction(()=>document.querySelector('#loading')?.style.display==='none',{},{timeout:90000});
 const before=await page.evaluate(()=>{
  const w=window.__ASM_WASM_EXPORTS,raw=w.autofact_step_3d;w.autofact_step_3d=(...a)=>{a[0]=0;return raw(...a);};
  const gl=document.querySelector('#screen').getContext('webgl2');for(const k of ['drawArrays','drawElements','drawArraysInstanced','drawElementsInstanced'])gl[k]=()=>{};
  window.__save=()=>{w.autofact_prepare_export();return new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.autofact_export_ptr(),w.autofact_export_len()));};
  w.autofact_init();return __save();
 });
 await page.keyboard.press('F9');
 const missing=await page.evaluate(before=>{for(let i=0;i<8;i++)__frame(performance.now());const w=window.__ASM_WASM_EXPORTS;return{world_unchanged:__save()===before,status:new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.autofact_status_ptr(),w.autofact_status_len()))};},before);
 assert(missing.world_unchanged);assert.match(missing.status,/no hay partida guardada/);
 const cases=[['unknown',new TextEncoder().encode('BACKPACK 0 99 0 0 0 0 0 0 0\nUNKNOWN bad\n'),0,true],['invalid_known',new TextEncoder().encode('BACKPACK invalid\n'),0,true],['invalid_utf8',Uint8Array.from([255,254,0]),0,true],['empty',new Uint8Array(),1,false],['header_only',new TextEncoder().encode('# Autofact save v11\n'),1,false],['complete_prefix',new TextEncoder().encode('BACKPACK 0 99 0 0 0 0 0 0 0\n'),1,false]];
 const results=[];
 for(const[name,bytes,rc,unchanged]of cases){
  const r=await page.evaluate(bytes=>{const w=window.__ASM_WASM_EXPORTS;w.autofact_init();const before=__save(),a=new Uint8Array(bytes),p=w.autofact_alloc(a.length);new Uint8Array(w.memory.buffer,p,a.length).set(a);const rc=w.autofact_import_map(p,a.length);w.autofact_dealloc(p,a.length);return{rc,world_unchanged:before===__save()};},Array.from(bytes));
  assert.equal(r.rc,rc,name);assert.equal(r.world_unchanged,unchanged,name);results.push({name,...r,expected_rc:rc,expected_world_unchanged:unchanged,passed:true});
 }
 await browser.close();assert.deepEqual(errors,[]);
 fs.writeFileSync('auditoria-persistencia/browser-storage.json',JSON.stringify({missing_slot:{...missing,passed:true},imports:results,errors,passed:true,limit:'DOM F9 on fresh init; other cases call unchanged published WASM import API, not OS file picker.'},null,2)+'\n');
 console.log('Browser storage: fresh F9 absent slot + 6 import characterizations passed.');
})().catch(e=>{console.error(e);process.exit(1);});
