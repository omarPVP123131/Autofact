/* Regresiones v0.9; ejecutar desde la raíz, después de bundle_web.py. */
const fs=require('node:fs'),assert=require('node:assert/strict');
(async()=>{
 const {instance}=await WebAssembly.instantiate(fs.readFileSync('crates/autofact-web/static/autofact_web.wasm'),{}),w=instance.exports;
 w.autofact_init();
 const load=text=>{const a=new TextEncoder().encode(text),p=w.autofact_alloc(a.length);new Uint8Array(w.memory.buffer,p,a.length).set(a);assert.equal(w.autofact_import_map(p,a.length),1);w.autofact_dealloc(p,a.length);};
 const save=()=>{w.autofact_prepare_export();return new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.autofact_export_ptr(),w.autofact_export_len()));};
 const step=(x=0,y=0,click=0)=>{const p=w.autofact_step_3d(.05,960,640,0,0,click||x||y?1:0,x,y,0,click,click,0,0,0,0,0,1024);return new Float32Array(w.memory.buffer,p,w.autofact_scene3d_len());};
 const select=(x,y)=>{w.autofact_inspector_action(0);w.autofact_minimap_pan(x,y,960,640);const s=step(),cx=s[0]*x+s[4]*y+s[12],cy=s[1]*x+s[5]*y+s[13],cw=s[3]*x+s[7]*y+s[15];const px=(cx/cw*.5+.5)*960,py=(.5-cy/cw*.5)*640;step(px,py,1);return step(px,py);};
 load('# Autofact save v11\nBACKPACK 0 0 0 0 0 0 8 0 0\nLAB 4 4 E 0 0 1\nLAB 8 4 E 0 0 1\n');
 let s=select(4.5,4.5);assert.equal(s[103],10);assert.equal(w.autofact_machine_info(3),-1);
 w.autofact_inspector_action(27);assert.equal(w.autofact_machine_item(6,0),8);
 for(let i=0;i<80;i++)step();assert.equal(w.autofact_machine_item(6,0),8);assert.equal(w.autofact_factory_issue(1),2);
 w.autofact_inspector_action(23);assert.equal(w.autofact_machine_info(3),0);
 for(let i=0;i<180;i++)s=step();assert.equal(s[136]&1,1);assert.equal(w.autofact_machine_info(3),-1);
 assert.equal(w.autofact_machine_item(6,0),0);assert.equal(s[137],-1);
 w.autofact_inspector_action(24);assert.equal(w.autofact_machine_info(3),1);
 select(8.5,4.5);assert.equal(w.autofact_machine_info(3),-1);w.autofact_inspector_action(25);
 assert.equal(w.autofact_machine_info(3),2);w.autofact_inspector_action(36);assert.equal(w.autofact_machine_info(0),1);
 const snapshot=save();assert.match(snapshot,/LAB_PROJECT 4 4 logistic_net/);assert.match(snapshot,/STANDBY 8 4/);load(snapshot);select(8.5,4.5);assert.equal(w.autofact_machine_info(3),2);assert.equal(w.autofact_machine_info(0),1);
 w.autofact_inspector_action(35);assert.equal(w.autofact_machine_info(3),-1);
 load('# Autofact save v11\nCONFIG require_veins 1\nVEIN 4 4 ore\nVEIN_STOCK 4 4 2\nMINER 4 4 E 0.1 ore 0\n');
 select(4.5,4.5);assert.equal(w.autofact_machine_info(1),2);for(let i=0;i<20;i++)step();assert.equal(w.autofact_machine_info(1),2);
 load(save()+'SILO2 5 4 0 0 0 0 0 0 0 0 0\n');for(let i=0;i<20;i++)step();
 const exhausted=save();assert.match(exhausted,/VEIN_STOCK 4 4 0/);assert.doesNotMatch(exhausted,/\nVEIN 4 4 /);load(exhausted);select(4.5,4.5);assert.equal(w.autofact_machine_info(1),0);assert.equal(w.autofact_factory_issue(0),1);
 console.log('v0.9 WASM OK: asignación explícita/local, ningún auto-siguiente, pausa, inventario y agotamiento persistentes.');
})();
