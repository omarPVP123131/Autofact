#!/usr/bin/env python3
"""Package the exact matched pair and audited derivative of user's corrected pilot."""
from pathlib import Path
import os,shutil,json,hashlib,zipfile
root=Path(__file__).resolve().parents[2]
build=Path(os.environ.get('AUTOFACT_AB_BUILD_DIR',str(Path.home()/'.cache/hud-ab/build')))
out=Path(os.environ.get('AUTOFACT_AB_PACKAGE_DIR',str(Path.home()/'.cache/hud-ab/package')));out.mkdir(parents=True,exist_ok=True)
kit=out/'Autofact-HUD-AB-r9-piloto1'
assert not kit.exists(),'Use a new staging directory, never overwrite an uncertain package'
(kit/'bin').mkdir(parents=True)
buildmeta=json.loads((build/'BUILD_PAIR.json').read_text())
assert hashlib.sha256((root/'crates/autofact-render/src/session/minimap.rs').read_bytes()).hexdigest()==buildmeta['variants']['B-candidato']['source_module_sha256']
# Publish no absolute source/sandbox paths.
buildmeta['source_path']='<MISMA_RUTA_DE_FUENTES_PARA_AMBOS>'
variants={}
for label,name in [('A','A-referencia'),('B','B-candidato')]:
 data=(build/(name+'.exe')).read_bytes();r=buildmeta['variants'][name]
 assert len(data)==r['bytes'] and hashlib.sha256(data).hexdigest()==r['sha256']
 (kit/'bin'/(name+'.exe')).write_bytes(data)
 variants[label]={'path':'bin/'+name+'.exe','sha256':r['sha256'],'bytes':r['bytes'],'meaning':'matched source reference' if label=='A' else 'radar lookup candidate'}
(kit/'BUILD_PAIR.json').write_text(json.dumps(buildmeta,ensure_ascii=False,indent=2)+'\n')
for name in ['01_COMPARAR_HUD_AB.cmd','00_VERIFICAR_AB.cmd']:
 shutil.copy2(root/'scripts/windows/hud-ab'/name,kit/name)
# UTF-8 BOM ensures Windows PowerShell5.1 interprets the source as UTF-8.
text=(root/'scripts/windows/hud-ab/Medir-AB.ps1').read_text()
assert '$null=$Game.Handle' in text and 'Assert-True ($Game.ExitCode -eq 0)' in text
(kit/'Medir-AB.ps1').write_bytes(b'\xef\xbb\xbf'+text.replace('\r\n','\n').replace('\n','\r\n').encode('utf-8'))
(kit/'LEEME.txt').write_bytes(b'\xef\xbb\xbf'+(root/'scripts/windows/hud-ab/LEEME.txt').read_text().replace('\n','\r\n').encode())
prep=kit/'validacion-preparacion';prep.mkdir()
evidence=Path(os.environ['AUTOFACT_AB_EVIDENCE_DIR']).resolve() # explicit verified external evidence, not design inputs
for name in ['ESTADO.json','NOTAS_PREPARACION.md']:
 shutil.copy2(evidence/name,prep/name)
for name in ['powershell-parser-selftests.log','powershell-exit-mock.log']:
 shutil.copy2(evidence/'evidencia'/name,prep/name)
for name in ['test_windows_pc.ps1','test_windows_click_exit.ps1']:
 text=(root/'scripts/tests'/name).read_text(encoding='utf-8-sig').replace('$PSScriptRoot/../windows/pc/Medir-PC.ps1','$PSScriptRoot/../Medir-AB.ps1')
 (prep/name).write_bytes(b'\xef\xbb\xbf'+text.replace('\r\n','\n').replace('\n','\r\n').encode('utf-8'))
files=[]
for p in sorted(kit.rglob('*')):
 if p.is_file():
  data=p.read_bytes();files.append({'path':p.relative_to(kit).as_posix(),'bytes':len(data),'sha256':hashlib.sha256(data).hexdigest()})
manifest={'package':kit.name,'schema':1,'variants':variants,'files':files,'acceptance':'Collection only; no optimization accepted. Physical Windows/PowerShell5.1 pending. A is not archived r7.'}
(kit/'MANIFIESTO.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n')
dest=out/'Autofact-HUD-AB-r9-piloto1.zip'
with zipfile.ZipFile(dest,'w',zipfile.ZIP_DEFLATED,compresslevel=6) as z:
 for p in sorted(kit.rglob('*')):
  if p.is_file():z.write(p,p.relative_to(out).as_posix())
with zipfile.ZipFile(dest) as z:
 assert z.testzip() is None
 for r in files:
  data=z.read(kit.name+'/'+r['path']);assert len(data)==r['bytes'] and hashlib.sha256(data).hexdigest()==r['sha256']
 assert not any('datos-aislados' in n or '/resultados/' in n or n.endswith('.map') for n in z.namelist())
 assert sorted(n for n in z.namelist() if n.endswith('.exe'))==[kit.name+'/bin/A-referencia.exe',kit.name+'/bin/B-candidato.exe']
b=dest.read_bytes();receipt={'zip':dest.name,'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest(),'md5':hashlib.md5(b).hexdigest(),'members':len(files)+1,'crc_ok':True,'all_manifest_hashes_verified':True,'variants':variants,'new_exes':True,'promoted_release':False,'physical_windows_tested':False}
(evidence/'RECIBO_PAQUETE.json').write_text(json.dumps(receipt,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(receipt,indent=2))
