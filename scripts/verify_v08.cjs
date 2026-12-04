/* Ejecutar desde la raíz: node scripts/verify_v08.cjs */
const fs=require('node:fs'),assert=require('node:assert/strict');
(async()=>{
 const {instance}=await WebAssembly.instantiate(fs.readFileSync('crates/autofact-web/static/autofact_web.wasm'),{});const w=instance.exports;
 w.autofact_init();
 const importMap=text=>{const data=new TextEncoder().encode(text),ptr=w.autofact_alloc(data.length);new Uint8Array(w.memory.buffer,ptr,data.length).set(data);assert.equal(w.autofact_import_map(ptr,data.length),1);w.autofact_dealloc(ptr,data.length);};
 const exportMap=()=>{w.autofact_prepare_export();return new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.autofact_export_ptr(),w.autofact_export_len()));};
 const step=(hk=-1,mx=0,my=0,pressed=0)=>{const p=w.autofact_step_3d(.05,960,640,0,0,(mx||my||pressed)?1:0,mx,my,0,pressed,pressed,0,hk,0,0,0,1024);return new Float32Array(w.memory.buffer,p,w.autofact_scene3d_len());};
 assert.equal(w.autofact_mesh3d_init(),60);
 importMap('# Autofact save v10\nBACKPACK 2 0 1 0 0 0 0 0 0\n');
 assert.equal(w.autofact_smart_available(5),1);assert.equal(w.autofact_hand_craft(5,1),1);assert.equal(w.autofact_available_item(0),0);
 const mid=exportMap();assert.match(mid,/CRAFT_STAGING/);importMap(mid);
 for(let i=0;i<120;i++)step();assert.equal(w.autofact_available_item(6),1);assert.doesNotMatch(exportMap(),/HAND_CRAFT/);
 importMap('# Autofact save v10\nDEPOT 2 2 E send none 20 2 50 0 0 0 0 0 0 0 0\nDEPOT 20 2 E recv none -2147483648 -2147483648 0 0 0 0 0 0 0 0 0\n');
 assert.equal(w.autofact_depot_count(),2);step(14);assert.equal(w.autofact_active_tool_index(),14);step(0);
 w.autofact_minimap_pan(3,3,960,640);let s=step();
 // Proyectar el centro del suelo de la estación al canvas para comprobar selección real por clic.
 const x=2.5,y=2.5;const cx=s[0]*x+s[4]*y+s[12],cy=s[1]*x+s[5]*y+s[13],cw=s[3]*x+s[7]*y+s[15];
 const px=(cx/cw*.5+.5)*960,py=(.5-cy/cw*.5)*640;step(0,px,py,1);s=step(0,px,py);
 assert.equal(s[103],13);assert.equal(w.autofact_depot_info(0,2),1);
 assert.equal(w.autofact_depot_link(20,2),1);
 for(let i=0;i<30;i++)step();const saved=exportMap();assert.match(saved,/TRUCK/);importMap(saved);
 for(let i=0;i<700;i++)s=step();
 assert.equal(w.autofact_depot_info(1,6),50);assert.ok(s[184+55]>=2);assert.equal(s[184+56],1);
 assert.ok(s.every(Number.isFinite));
 console.log('v0.8 WASM OK: 60 mallas, creación automática, reserva/guardado, selección por clic, enlace, camión y entrega de 50 materiales.');
})();
