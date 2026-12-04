#!/usr/bin/env python3
"""Build matched Windows pair in the SAME source path, restoring candidate on any failure.
No packaging/promotion. Requires locked Rust deps + Windows GNU target and MinGW.
"""
from pathlib import Path
import os, subprocess as sp, hashlib, json
root=Path(__file__).resolve().parents[1]
out=Path(os.environ.get('AUTOFACT_AB_BUILD_DIR','/home/user/.cache/hud-ab/build')).resolve();out.mkdir(parents=True,exist_ok=True)
p=root/'crates/autofact-render/src/lib.rs';candidate=p.read_bytes();text=candidate.decode();a=text.index('    pub fn pack_minimap(&self,');b=text.index('    pub fn selected_entity_id(',a)
reference=text[:a]+(root/'diseno/hud-r9/minimap_referencia_r8.rs.txt').read_text()+text[b:]
assert reference!=text
manifest={'target':'x86_64-pc-windows-gnu','configuration':['--release','--locked'],'rustc':sp.check_output(['rustc','-Vv'],text=True),'source_path':str(root),'difference':'Only Session::pack_minimap replaced with verbatim archived source reference; same source path/compiler/Cargo.lock/features/dependencies/flags. Test-only modules identical.','variants':{}}
(out/'reference-lib.rs').write_text(reference);(out/'candidate-lib.rs').write_bytes(candidate)
assert not os.environ.get('RUSTFLAGS') and not os.environ.get('CARGO_ENCODED_RUSTFLAGS'),'Unset custom build flags for matched baseline'
try:
 for name,content in [('A-referencia',reference.encode()),('B-candidato',candidate)]:
  p.write_bytes(content)
  with (out/(name+'-build.log')).open('w') as log:
   sp.run(['cargo','build','-p','autofact-game','--target',manifest['target'],'--release','--locked'],cwd=root,stdout=log,stderr=sp.STDOUT,check=True)
  raw=(root/'target/x86_64-pc-windows-gnu/release/autofact.exe').read_bytes()
  (out/(name+'.exe')).write_bytes(raw)
  manifest['variants'][name]={'exe':name+'.exe','bytes':len(raw),'sha256':hashlib.sha256(raw).hexdigest(),'source_lib_sha256':hashlib.sha256(content).hexdigest()}
  print(name,manifest['variants'][name],flush=True)
finally:
 p.write_bytes(candidate)
assert len(manifest['variants'])==2
assert manifest['variants']['A-referencia']['sha256']!=manifest['variants']['B-candidato']['sha256']
(out/'BUILD_PAIR.json').write_text(json.dumps(manifest,indent=2)+'\n')
print('PAIR_BUILT_SOURCE_RESTORED',flush=True)
