#!/usr/bin/env python3
"""Package scoped functional corrections, current source and Linux development release."""
from pathlib import Path
import hashlib,json,zipfile,gzip,shutil,tarfile
R=Path(__file__).resolve().parents[1];A=R/'auditoria-funcional'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
r=json.loads((A/'resultados.json').read_text());coverage=json.loads((A/'cobertura.json').read_text())
assert (r['cases'],r['checkpoints'],r['failed'],r['not_exercised'])==(24,186,0,6)
assert coverage['scoped_gate_pass']and coverage['original_points_retained']==178
assert json.loads((A/'visor-test.json').read_text())['passed']
old=json.loads((A/'antes/procedencia.json').read_text())['unchanged_game_hashes']
changed={p:{'before':h,'after':sha(R/p)}for p,h in old.items()if sha(R/p)!=h}
assert set(changed)=={'crates/autofact-render/src/desktop_ui.rs','crates/autofact-render/src/gpu_gl.rs'},changed
# lib.rs was not in the historical hash set; anchor it to the exact delivered
# pre-extension file. New adapter is explicitly recorded, never called unchanged.
changed['crates/autofact-render/src/lib.rs']={'before':'61ae84ee805068a8692f75723862ad149f27b7b20ca5282cdcb444e9b075c86c','after':sha(R/'crates/autofact-render/src/lib.rs')}
changed['crates/autofact-render/src/native_storage.rs']={'before':None,'after':sha(R/'crates/autofact-render/src/native_storage.rs')}
P=R/'auditoria-persistencia';extension=json.loads((P/'resumen.json').read_text())
assert extension['scoped_gate_pass'] and extension['additional_checkpoints']==30 and extension['rust_library_tests_passed']==89
assert json.loads((P/'visor-test.json').read_text())['passed']
I=R/'auditoria-integridad';integrity=json.loads((I/'resumen.json').read_text())
assert integrity['scoped_gate_pass'] and integrity['policy_cases_passed']==11 and integrity['intended_protective_differences']==8
assert json.loads((I/'visor-test.json').read_text())['passed']
release=R/'releases/autofact-linux-x86_64-native-dev';release.mkdir(exist_ok=True,parents=True)
shutil.copy2(R/'target/release/autofact',release/'autofact');shutil.copy2(R/'ESCRITORIO_NATIVO.md',release/'ESTADO_Y_PRUEBAS.md');shutil.copy2(A/'LEEME.md',release/'AUDITORIA_FUNCIONAL.md');shutil.copy2(P/'LEEME.md',release/'AUDITORIA_PERSISTENCIA.md');shutil.copy2(I/'LEEME.md',release/'AUDITORIA_INTEGRIDAD.md')
with tarfile.open(release.with_suffix('.tar.gz'),'w:gz')as t:t.add(release,arcname=release.name)
sources=['scripts/functional_cases.py','scripts/audit_functional_browser.cjs','scripts/build_functional_audit.py','scripts/run_functional_audit.sh','scripts/package_functional_audit.py','scripts/test_functional_report.cjs','scripts/verify_native_web_trace.cjs','scripts/verify_v08.cjs','scripts/verify_v09.cjs','crates/autofact-render/examples/functional_audit.rs','crates/autofact-render/examples/parity_trace.rs','crates/autofact-render/src/desktop_ui.rs']
sources += ['crates/autofact-render/src/lib.rs','crates/autofact-render/src/gpu_gl.rs','crates/autofact-render/src/native_storage.rs','scripts/persistence_cases.py','scripts/build_persistence_audit.py','scripts/run_persistence_audit.sh','scripts/test_browser_storage.cjs','scripts/test_persistence_report.cjs']
sources += ['crates/autofact-render/examples/integrity_audit.rs','scripts/integrity_cases.py','scripts/audit_integrity_browser.cjs','scripts/build_integrity_audit.py','scripts/run_integrity_audit.sh','scripts/test_integrity_report.cjs']
critical=['crates/autofact-core/src/world.rs','crates/autofact-core/src/recipes.rs','crates/autofact-core/src/power.rs','crates/autofact-render/src/controls.rs','crates/autofact-web/src/lib.rs','crates/autofact-web/static/autofact_web.wasm','Cargo.lock']
provenance={'date_local':'2026-11-26','revision':'native-integrity-3','verdict':'NO DIVERGENCES IN COVERED BATTERY; FULL PARITY NOT CERTIFIED','game_sources_unchanged_since_visual_iteration_5':False,'changed_game_sources':changed,'reference_html_unchanged':True,'unchanged_game_hashes':{p:h for p,h in old.items()if p not in changed},'critical_source_hashes':{p:sha(R/p)for p in critical},'audit_tool_and_fixed_source_hashes':{p:sha(R/p)for p in sources},'native_release_sha256':sha(release/'autofact'),'historical_audit_zip_sha256':sha(R.parent/'autofact_auditoria_funcional_antes.zip'),'checks':{'scenarios':r['cases'],'checkpoints':r['checkpoints'],'conformes':r['passed'],'divergences':r['failed'],'unexercised':r['not_exercised'],'canonical_save_matches':r['exact_save_matches'],'rust_library_tests_passed':89,'original_checkpoints_retained':178},'persistence_keyboard_extension':extension,'native_integrity_extension':integrity,'oracle_note':'Eight original copy steps now require modal=true, matching the HTML behavior recorded in the original audit. Exact cross-client observations remain compared. Historical cases preserved.','evidence_note':'Matching web states alias the native map with identical SHA-256. Separate web maps are stored only for mismatches. Gzip is lossless. Historical evidence lives under antes/.','limitations':r['limits']+['Native integrity extension deliberately rejects 8 matrix cases that unchanged web accepts; not universal parity','Legacy unmarked complete-record prefixes remain accepted; CRC32 is not authentication','Strict HTML visual parity remains failed']}
(A/'procedencia.json').write_text(json.dumps(provenance,ensure_ascii=False,indent=2)+'\n')
p=A/'resultados-parciales.json'
if p.exists():p.unlink()
extra=[p for p in sorted(P.rglob('*'))if p.is_file()and p.name!='SHA256SUMS.txt']
(P/'SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+str(p.relative_to(P))+'\n'for p in extra))
extra.append(P/'SHA256SUMS.txt')
integrity_files=[p for p in sorted(I.rglob('*'))if p.is_file()and p.name!='SHA256SUMS.txt']
(I/'SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+str(p.relative_to(I))+'\n'for p in integrity_files))
integrity_files.append(I/'SHA256SUMS.txt')
evidence=[p for p in sorted(A.rglob('*'))if p.is_file()and p.name!='SHA256SUMS.txt']
(A/'SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+str(p.relative_to(A))+'\n'for p in evidence))
package=R.parent/'autofact_auditoria_funcional.zip'
with zipfile.ZipFile(package,'w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
 for p in[*evidence,A/'SHA256SUMS.txt']:z.write(p,'auditoria-funcional/'+str(p.relative_to(A)))
 for p in extra:z.write(p,'auditoria-persistencia/'+str(p.relative_to(P)))
 for p in integrity_files:z.write(p,'auditoria-integridad/'+str(p.relative_to(I)))
 for p in sources:z.write(R/p,'herramientas/'+p)
with zipfile.ZipFile(package)as z:
 assert z.testzip()is None
 for line in z.read('auditoria-funcional/SHA256SUMS.txt').decode().splitlines():
  h,n=line.split('  ',1);assert hashlib.sha256(z.read('auditoria-funcional/'+n)).hexdigest()==h,n
 for line in z.read('auditoria-persistencia/SHA256SUMS.txt').decode().splitlines():
  h,n=line.split('  ',1);assert hashlib.sha256(z.read('auditoria-persistencia/'+n)).hexdigest()==h,n
 for line in z.read('auditoria-integridad/SHA256SUMS.txt').decode().splitlines():
  h,n=line.split('  ',1);assert hashlib.sha256(z.read('auditoria-integridad/'+n)).hexdigest()==h,n
 for p,h in provenance['audit_tool_and_fixed_source_hashes'].items():assert hashlib.sha256(z.read('herramientas/'+p)).hexdigest()==h,p
 for x in r['rows']:
  native=gzip.decompress(z.read('auditoria-funcional/native/'+x['case']+'-'+str(x['index'])+'.map.gz'));assert hashlib.sha256(native).hexdigest()==x['native_sha256']
  web=native if x['state_equal']else gzip.decompress(z.read('auditoria-funcional/web-divergencias/'+x['case']+'-'+str(x['index'])+'.map.gz'))
  assert hashlib.sha256(web).hexdigest()==x['web_sha256']
 print(package.name,len(z.infolist()),'files;',package.stat().st_size,'bytes; CRC, hashes and all checkpoint pairs verified.')
# Refresh source delivery without bundling duplicate screenshot evidence or generated build products.
source=[]
for folder in['crates','scripts','.github','verification']:
 source +=[p for p in(R/folder).rglob('*')if p.is_file()and p.suffix!='.ppm'and not any(n in['node_modules','target','__pycache__']for n in p.relative_to(R).parts)]
source +=[p for p in R.iterdir()if p.is_file()and(p.suffix in['.md','.toml','.lock','.html']or p.name=='.gitignore')]
source +=[p for p in(R/'auditoria').iterdir()if p.is_file()and p.suffix in['.md','.json','.txt','.map']]
source +=[p for p in A.iterdir()if p.is_file()and p.suffix in['.md','.json','.txt','.patch']]
source +=[p for p in P.iterdir()if p.is_file()and p.suffix in['.md','.json','.txt','.patch','.html']]
source +=[p for p in I.iterdir()if p.is_file()and p.suffix in['.md','.json','.txt','.patch','.html']]
source +=[I/'antes/procedencia-revision2.json']
source +=[A/'antes/resultados.json',A/'antes/casos.json',A/'antes/procedencia.json']
with zipfile.ZipFile(R.parent/'autofact_escritorio_fuentes.zip','w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
 for p in sorted(set(source)):z.write(p,'autofact/'+str(p.relative_to(R)))
with zipfile.ZipFile(R.parent/'autofact_escritorio_fuentes.zip')as z:
 assert z.testzip()is None
 for p,h in provenance['audit_tool_and_fixed_source_hashes'].items():assert hashlib.sha256(z.read('autofact/'+p)).hexdigest()==h,p
 print('Updated source ZIP: CRC and fixed source/tool hashes verified.')
assert sha(release/'autofact')==sha(R/'target/release/autofact')
print('Linux development tar refreshed. Full functional and visual parity remain uncertified.')
