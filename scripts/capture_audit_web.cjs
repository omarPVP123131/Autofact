/* Captures the actual standalone game: no hidden world, final capture frames use all real draw calls.
 * RAF and dt are controlled for reproducibility. The native renderer receives the
 * exported save and camera telemetry, NOT a browser screenshot or a scene override. */
const fs=require('node:fs'),path=require('node:path'),{pathToFileURL}=require('node:url'),{chromium}=require('playwright');
(async()=>{const dir=path.resolve(process.argv[2]||'auditoria/web');fs.mkdirSync(dir,{recursive:true});
const browser=await chromium.launch({headless:true,args:['--no-sandbox','--use-gl=angle','--use-angle=swiftshader','--enable-unsafe-swiftshader','--disable-dev-shm-usage']});
const page=await browser.newPage({viewport:{width:1100,height:820},deviceScaleFactor:1});page.setDefaultTimeout(90000);const errors=[];page.on('pageerror',e=>errors.push(String(e)));
await page.addInitScript(()=>{let n=0;const raf=requestAnimationFrame;window.requestAnimationFrame=cb=>{window.__auditFrame=cb;if(n++<2)return raf(cb);return 0;};});
await page.goto(pathToFileURL(path.resolve('jugar_autofact.html')).href);await page.waitForFunction(()=>document.querySelector('#loading')?.style.display==='none');
await page.evaluate(()=>{const gl=document.querySelector("#screen").getContext("webgl2");window.__auditDrawing=false;for(const k of ["drawArrays","drawElements","drawArraysInstanced","drawElementsInstanced"]){const fn=gl[k].bind(gl);gl[k]=(...a)=>{if(window.__auditDrawing)fn(...a);};}window.__auditDraw=()=>{window.__auditDrawing=true;window.__auditFrame(performance.now());gl.finish();const w=gl.drawingBufferWidth,h=gl.drawingBufferHeight,raw=new Uint8Array(w*h*4);gl.readPixels(0,0,w,h,gl.RGBA,gl.UNSIGNED_BYTE,raw);const cvs=document.createElement("canvas");cvs.width=w;cvs.height=h;const cx=cvs.getContext("2d"),im=cx.createImageData(w,h);for(let y=0;y<h;y++)im.data.set(raw.subarray((h-y-1)*w*4,(h-y)*w*4),y*w*4);cx.putImageData(im,0,0);window.__auditWorld=cvs.toDataURL("image/png");window.__auditDrawing=false;};});
const fixture=fs.readFileSync('auditoria/partida.map','utf8');
await page.evaluate(()=>{const w=window.__ASM_WASM_EXPORTS,original=w.autofact_step_3d;w.autofact_step_3d=(...args)=>{args[0]=0;args[3]=args[4]=0;const ptr=original(...args);window.__auditScene=Array.from(new Float32Array(w.memory.buffer,ptr,w.autofact_scene3d_len()));return ptr;};window.__auditAdvance=()=>{for(let i=0;i<4;i++)window.__auditFrame(performance.now());};});
for(const name of ['mundo','inventario','construccion','investigacion','ensambladora','estacion']){
 await page.keyboard.press('Escape');await page.evaluate(()=>window.__auditAdvance());
 await page.evaluate(({fixture,name})=>{const w=window.__ASM_WASM_EXPORTS;w.autofact_init();const a=new TextEncoder().encode(fixture),p=w.autofact_alloc(a.length);new Uint8Array(w.memory.buffer,p,a.length).set(a);if(w.autofact_import_map(p,a.length)!==1)throw Error('import');w.autofact_dealloc(p,a.length);
  const step=(mx=0,my=0,click=0)=>{const ptr=w.autofact_step_3d(0,1100,820,0,0,mx||my||click?1:0,mx,my,0,click,click,0,0,0,0,0,2048);return new Float32Array(w.memory.buffer,ptr,w.autofact_scene3d_len());};
  const select=(x,y)=>{w.autofact_minimap_pan(x,y,1100,820);let s=step();const cx=s[0]*x+s[4]*y+s[12],cy=s[1]*x+s[5]*y+s[13],cw=s[3]*x+s[7]*y+s[15];const mx=(cx/cw*.5+.5)*1100,my=(.5-cy/cw*.5)*820;step(mx,my,1);step(mx,my);};
  w.autofact_inspector_action(0);w.autofact_minimap_pan(14,9,1100,820);step();
  if(name==='investigacion')select(26.5,7.5);
  if(name==='ensambladora')select(21.5,8.5);
  if(name==='estacion')select(32.5,16.5);
  window.__auditAdvance();
 },{fixture,name});
 if(name==='inventario'||name==='construccion'){await page.keyboard.press('i');await page.evaluate(()=>window.__auditAdvance());await page.locator(name==='construccion'?'#tab-btn-cat':'#tab-btn-craft').click();await page.evaluate(()=>window.__auditAdvance());}
 if(name==='investigacion'){await page.locator('.research-card').nth(1).click();await page.evaluate(()=>window.__auditAdvance());}
 await page.mouse.move(1110,0);await page.evaluate(()=>window.__auditAdvance());
 await page.evaluate(()=>window.__auditDraw());
 await page.screenshot({path:path.join(dir,name+'.png'),timeout:90000});
 const state=await page.evaluate(()=>{const w=window.__ASM_WASM_EXPORTS;w.autofact_prepare_export();const map=new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.autofact_export_ptr(),w.autofact_export_len()));const gl=document.querySelector('#screen').getContext('webgl2');const info=gl.getExtension('WEBGL_debug_renderer_info');const layout=Array.from(document.querySelectorAll('.inv-modal,.inv-modal *,.research-modal,.research-modal *,.inspector-card,.inspector-card *,.hud-top,.hud-top *, .hotbar-dock,.hotbar-dock *')).filter(e=>e.getClientRects().length).map(e=>{const r=e.getBoundingClientRect(),s=getComputedStyle(e);return{id:e.id,cls:typeof e.className==='string'?e.className:'svg',tag:e.tagName,text:e.children.length?'':e.textContent,rect:[r.x,r.y,r.width,r.height],font:s.font,color:s.color,background:s.backgroundColor,letterSpacing:s.letterSpacing};});return{map,world:window.__auditWorld,scene:window.__auditScene,layout,renderer:info?gl.getParameter(info.UNMASKED_RENDERER_WEBGL):gl.getParameter(gl.RENDERER)};});
 fs.writeFileSync(path.join(dir,name+'.mundo.png'),Buffer.from(state.world.split(',')[1],'base64'));
 fs.writeFileSync(path.join(dir,name+'.map'),state.map);fs.writeFileSync(path.join(dir,name+'.scene.f32'),Buffer.from(new Float32Array(state.scene).buffer));fs.writeFileSync(path.join(dir,name+'.layout.json'),JSON.stringify(state.layout,null,2));fs.writeFileSync(path.join(dir,name+'.json'),JSON.stringify({name,width:1100,height:820,deviceScaleFactor:1,renderer:state.renderer,simTime:state.scene[41],solarHours:state.scene[114],selectedKind:state.scene[103],selectedCell:state.scene.slice(104,106),sceneFloats:state.scene.length},null,2));
 console.log('HTML captured',name,state.scene[103],state.scene.length);
}
fs.writeFileSync(path.join(dir,'errors.json'),JSON.stringify(errors));await browser.close();if(errors.length)throw Error(errors.join('\n'));})().catch(e=>{console.error(e);process.exit(1);});
