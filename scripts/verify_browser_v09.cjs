const {chromium}=require('playwright'),assert=require('node:assert/strict'),{pathToFileURL}=require('node:url'),path=require('node:path'),fs=require('node:fs');
fs.mkdirSync('.cache/verification-v09',{recursive:true});
(async()=>{
 const browser=await chromium.launch({headless:true,args:['--no-sandbox','--use-gl=angle','--use-angle=swiftshader','--enable-unsafe-swiftshader','--disable-dev-shm-usage']});
 const page=await browser.newPage({viewport:{width:1100,height:820}}),errors=[];
 page.on('pageerror',e=>{errors.push(String(e));console.error(e);});
 await page.addInitScript(()=>{const raf=window.requestAnimationFrame;window.__frames=0;window.requestAnimationFrame=cb=>{window.__frame=cb;if(window.__frames<2)return raf(t=>{window.__frames++;cb(t);});return 0;};window.__advance=()=>{for(let i=0;i<4;i++)window.__frame(performance.now());};});
 await page.goto(pathToFileURL(path.resolve('jugar_autofact.html')).href);await page.waitForFunction(()=>document.querySelector('#loading')?.style.display==='none',{},{timeout:90000});
 global.page=page;page.on('crash',()=>console.log('PAGE CRASH'));
 page.setDefaultTimeout(90000);
 // Las capturas prueban WebGL real. Sin capturas se omiten solo los draw calls,
 // evitando bloqueos intermitentes de SwiftShader en CI; escena/WASM/HUD siguen ejecutándose.
 if(process.env.SCREENSHOTS==='0')await page.evaluate(()=>{const gl=document.querySelector('#screen').getContext('webgl2');for(const k of ['drawElementsInstanced','drawElements','drawArrays','drawArraysInstanced'])gl[k]=()=>{};});
 const advance=()=>page.evaluate(()=>window.__advance());
 async function selectMap(records,x=4.5,y=4.5){return page.evaluate(({records,x,y})=>{
   const w=window.__ASM_WASM_EXPORTS,a=new TextEncoder().encode('# Autofact save v11\n'+records),p=w.autofact_alloc(a.length);new Uint8Array(w.memory.buffer,p,a.length).set(a);if(w.autofact_import_map(p,a.length)!==1)throw Error('bad map '+records);w.autofact_dealloc(p,a.length);
   const r=document.querySelector('#screen').getBoundingClientRect(),vw=Math.round(r.width),vh=Math.round(r.height);
   const step=(mx=0,my=0,click=0)=>{const p=w.autofact_step_3d(.05,vw,vh,0,0,click||mx||my?1:0,mx,my,0,click,click,0,0,0,0,0,1024);return new Float32Array(w.memory.buffer,p,w.autofact_scene3d_len());};
   w.autofact_inspector_action(0);w.autofact_minimap_pan(x,y,vw,vh);let s=step();const cx=s[0]*x+s[4]*y+s[12],cy=s[1]*x+s[5]*y+s[13],cw=s[3]*x+s[7]*y+s[15],px=(cx/cw*.5+.5)*vw,py=(.5-cy/cw*.5)*vh;step(px,py,1);s=step(px,py);const selected=s[103];window.__advance();return selected;
 },{records,x,y});}
 assert.equal(await selectMap('LAB 4 4 E 8 0 1\nBACKPACK 0 0 0 0 0 0 8 0 0\n'),10);
 await advance();assert.match(await page.locator('#research-backdrop').getAttribute('class'),/open/);assert.equal(await page.locator('.research-card').count(),4);
 assert.equal(await page.locator('#research-current').textContent(),'Sin proyecto asignado');assert.equal(await page.locator('#research-start').isDisabled(),true);
 await page.locator('.research-card').nth(1).click();assert.equal(await page.locator('#research-start').isDisabled(),true);assert.match(await page.locator('#research-reward').textContent(),/Primero completa/);
 await page.locator('.research-card').nth(0).click();await advance();assert.equal(await page.evaluate(()=>window.__ASM_WASM_EXPORTS.autofact_machine_info(3)),-1);
 if(process.env.SCREENSHOTS!=='0')await page.screenshot({path:'.cache/verification-v09/research.png',timeout:90000});
 await page.locator('#research-start').click();await advance();assert.equal(await page.evaluate(()=>window.__ASM_WASM_EXPORTS.autofact_machine_info(3)),0);
 await page.locator('#research-pause').click();await advance();assert.match(await page.locator('#research-state').textContent(),/pausado/);
 await page.locator('#research-return').click();await advance();assert.equal(await page.evaluate(()=>window.__ASM_WASM_EXPORTS.autofact_machine_item(6,0)),0);assert.match(await page.locator('#research-backdrop').getAttribute('class'),/open/);
 await page.locator('#research-stop').click();await advance();assert.equal(await page.evaluate(()=>window.__ASM_WASM_EXPORTS.autofact_machine_info(3)),-1);
 await page.keyboard.press('Escape');await advance();assert.doesNotMatch(await page.locator('#research-backdrop').getAttribute('class'),/open/);
 const machines=[
  [1,'BELT 4 4 E plate 0\n','Cinta transportadora'],
  [2,'CONFIG require_veins 1\nVEIN 4 4 ore\nVEIN_STOCK 4 4 18\nMINER 4 4 E 1 ore 0\n','Extractor de mineral'],
  [3,'SMELTER2 4 4 E auto ore 1 0 3 2 0\n','Horno'],
  [4,'SPLITTER 4 4 E none 0 none\n','Divisor de cintas'],
  [5,'SILO2 4 4 3 4 0 0 0 0 0 0 0\n','Almacén'],
  [9,'ASSEMBLER 4 4 1 E wire 0 2 0 0 0 0\nBACKPACK 0 0 0 4 0 0 0 0 0\n','Ensambladora'],
  [7,'UNDERGROUND 4 4 E in none 0\n','Cinta subterránea'],
  [8,'INSERTER 4 4 E none 0 1 none\n','Brazo de carga'],
  [11,'POWER_POLE 4 4\n','Poste eléctrico'],
  [12,'COAL_GEN 4 4 E 3 0 2 4\n','Generador térmico'],
  [13,'DEPOT 4 4 E recv none -2147483648 -2147483648 0 2 0 0 0 0 0 0 0\n','Estación de Camiones']
 ];
 for(const [kind,records,title] of machines){const got=await selectMap(records);console.log(title,kind,got);assert.equal(got,kind);await advance();assert.equal(await page.locator('#insp-title').textContent(),title);assert.match(await page.locator('#machine-backdrop').getAttribute('class'),/open/);assert.ok((await page.locator('.machine-help').textContent()).length>20);
  if(kind===2)assert.match(await page.locator('#insp-val-a').textContent(),/18 minerales/);
  if(kind===9){await page.locator('#machine-feed').click();await advance();await page.locator('#btn-rec-gear').click();await advance();await page.locator('#machine-standby').click();await advance();assert.match(await page.locator('#insp-status').textContent(),/Pausada/);if(process.env.SCREENSHOTS!=='0')await page.screenshot({path:'.cache/verification-v09/assembler.png',timeout:90000});}
  await page.keyboard.press('Escape');await advance();
 }
 assert.equal(await selectMap('',-2.5,9.5),6);await advance();assert.match(await page.locator('#research-title').textContent(),/EV-07/);assert.equal(await page.locator('#research-pause').isVisible(),false);
 await page.keyboard.press('Escape');await advance();await page.keyboard.press('i');await advance();assert.equal(await page.locator('.craft-card').count(),6);await page.keyboard.press('Escape');await advance();
 await page.setViewportSize({width:390,height:844});await advance();assert.equal(await selectMap('LAB 4 4 E 8 0 1\n'),10);await advance();
 assert.equal(await page.evaluate(()=>{const r=document.querySelector('.research-modal').getBoundingClientRect();return r.x>=0&&r.right<=innerWidth&&r.y>=0&&r.bottom<=innerHeight;}),true);
 if(process.env.SCREENSHOTS!=='0')await page.screenshot({path:'.cache/verification-v09/mobile.png',timeout:90000});
 console.log('v0.9 browser OK: 11 máquinas + laboratorio + EV-07, confirmación, bloqueo, pausa/recogida, Escape, inventario y móvil. Errors:',errors);assert.deepEqual(errors,[]);await browser.close();
})().catch(async e=>{console.error(e);if(global.page)console.log(await global.page.evaluate(()=>({url:location.href,title:!!document.querySelector('#insp-title'),body:document.body.innerText.slice(-3000)})).catch(String));process.exit(1);});
