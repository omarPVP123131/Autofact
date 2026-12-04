/* Runs against real WASM, compares exact canonical save bytes to native checkpoints.
 * Generate native checkpoints with cargo run -p autofact-render --example parity_trace.
 * Canonical .map equality is NOT a pixel-parity or whole-memory bitwise claim. */
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
(async()=>{const root=process.argv[2]||'verification/trace';const {instance}=await WebAssembly.instantiate(fs.readFileSync('crates/autofact-web/static/autofact_web.wasm'),{}),w=instance.exports;w.autofact_init();
const load=text=>{const a=new TextEncoder().encode(text),p=w.autofact_alloc(a.length);new Uint8Array(w.memory.buffer,p,a.length).set(a);assert.equal(w.autofact_import_map(p,a.length),1);w.autofact_dealloc(p,a.length);};
const save=()=>{w.autofact_prepare_export();return new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.autofact_export_ptr(),w.autofact_export_len()));};
const check=name=>assert.equal(save(),fs.readFileSync(path.join(root,name+'.map'),'utf8'),name+' state divergence');
const step=(mx=0,my=0,click=0)=>{const p=w.autofact_step_3d(.05,960,640,0,0,mx||my||click?1:0,mx,my,0,click,click,0,0,0,0,0,1024);return new Float32Array(w.memory.buffer,p,w.autofact_scene3d_len());};
const select=(x,y)=>{w.autofact_inspector_action(0);w.autofact_minimap_pan(x,y,960,640);let s=step();const cx=s[0]*x+s[4]*y+s[12],cy=s[1]*x+s[5]*y+s[13],cw=s[3]*x+s[7]*y+s[15],px=(cx/cw*.5+.5)*960,py=(.5-cy/cw*.5)*640;step(px,py,1);step(px,py);};
load(fs.readFileSync(path.join(root,'input.map'),'utf8'));check('00-initial');for(let i=0;i<40;i++)step();check('01-idle');
w.autofact_inspector_action(29);w.autofact_inspector_action(23);for(let i=0;i<260;i++)step();check('02-pod-complete');
select(8.5,4.5);w.autofact_inspector_action(24);for(let i=0;i<45;i++)step();check('03-local-lab');
w.autofact_inspector_action(36);for(let i=0;i<40;i++)step();check('04-paused');
select(12.5,4.5);w.autofact_inspector_action(25);w.autofact_inspector_action(37);for(let i=0;i<45;i++)step();check('05-other-project');
w.autofact_inspector_action(35);w.autofact_inspector_action(21);check('06-stop-collect');load(save());check('07-reload');console.log('Native / WASM replay: 8 canonical checkpoints byte-identical.');
})().catch(e=>{console.error(e);process.exit(1);});
