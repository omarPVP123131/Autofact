#!/usr/bin/env python3
"""Package existing built binary and measured evidence; never fabricates captures.
Run the tests/captures/gates first. This script only packages their outputs.
"""
from pathlib import Path
import hashlib,json,shutil,tarfile,zipfile
R=Path(__file__).resolve().parents[1]; A=R/'auditoria'; release=R/'releases/autofact-linux-x86_64-native-dev'
assert json.loads((A/'resultados.json').read_text())['iteration']==5
assert json.loads((A/'comparador-test.json').read_text())['passed']
assert (R/'target/release/autofact').exists()
release.mkdir(parents=True,exist_ok=True)
shutil.copy2(R/'target/release/autofact',release/'autofact')
shutil.copy2(R/'ESCRITORIO_NATIVO.md',release/'ESTADO_Y_PRUEBAS.md')
shutil.copy2(A/'LEEME_AUDITORIA.md',release/'AUDITORIA_VISUAL.md')
with tarfile.open(release.with_suffix('.tar.gz'),'w:gz') as t:t.add(release,arcname=release.name)
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
paths=['jugar_autofact.html','crates/autofact-web/static/index.template.html','crates/autofact-render/src/desktop_ui.rs','crates/autofact-render/src/desktop_research.rs','crates/autofact-render/src/desktop_shapes.rs','crates/autofact-render/src/ui_type.rs','crates/autofact-render/src/desktop_machine.rs','crates/autofact-render/src/desktop_composite.rs','crates/autofact-render/src/gpu_gl.rs','crates/autofact-render/shaders/modal_blur.frag.glsl','crates/autofact-render/ui-assets/type.alpha','crates/autofact-render/ui-assets/research.rgba','crates/autofact-render/ui-assets/type-reference.json','Cargo.lock','target/release/autofact']
paths += [str(p.relative_to(R)) for p in sorted((R/'scripts').glob('*')) if p.is_file()]
provenance={'iteration':5,'local_date':'2026-11-26','date_note':'Authoritative local session date, not sandbox filesystem timestamps.','native_capture':'Actual OpenGL/EGL offscreen Linux presentation framebuffer, llvmpipe; not an OS-window capture','browser_capture':'New real Chromium/SwiftShader page captures; unchanged authoritative HTML','sha256':{p:sha(R/p) for p in paths},'standalone_comparator_sha256':sha(A/'comparador.html'),'strict_gate_expected_exit':1,'note':'Integrity/provenance manifest, not a claim of visual parity or verified OS-window behavior.'}
(A/'procedencia.json').write_text(json.dumps(provenance,ensure_ascii=False,indent=2)+'\n')
evidence=[p for p in sorted(A.rglob('*')) if p.is_file() and p.name not in ['comparador.html','SHA256SUMS.txt']]
(A/'SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+str(p.relative_to(A))+'\n' for p in evidence))
evidence.append(A/'SHA256SUMS.txt')
tools=[p for p in sorted((R/'scripts').iterdir()) if p.is_file() and (p.suffix in ['.py','.cjs'])]
tools.append(R/'crates/autofact-render/examples/audit_fixture.rs')
with zipfile.ZipFile(R.parent/'autofact_auditoria_visual.zip','w',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as z:
    for p in evidence:z.write(p,'auditoria/'+str(p.relative_to(A)))
    for p in tools:z.write(p,'herramientas/'+str(p.relative_to(R)))
source=[]
for folder in ['crates','scripts','.github','verification']:
    source += [p for p in (R/folder).rglob('*') if p.is_file() and p.suffix != '.ppm' and not any(n in ['node_modules','target','__pycache__'] for n in p.relative_to(R).parts)]
source += [p for p in R.iterdir() if p.is_file() and (p.suffix in ['.md','.toml','.lock','.html'] or p.name=='.gitignore')]
source += [p for p in A.iterdir() if p.is_file() and p.suffix in ['.md','.json','.txt','.map']]
with zipfile.ZipFile(R.parent/'autofact_escritorio_fuentes.zip','w',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as z:
    for p in sorted(set(source)):z.write(p,'autofact/'+str(p.relative_to(R)))
for p in [R.parent/'autofact_auditoria_visual.zip',R.parent/'autofact_escritorio_fuentes.zip']:
    with zipfile.ZipFile(p) as z:
        assert z.testzip() is None
        print(p.name,len(z.infolist()),'files;',p.stat().st_size,'bytes; CRC OK')
for line in (A/'SHA256SUMS.txt').read_text().splitlines():
    expected,name=line.split('  ',1);assert sha(A/name)==expected,name
print('All evidence hashes verified. Exact visual parity remains FAIL.')
