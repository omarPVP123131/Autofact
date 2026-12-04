#!/usr/bin/env python3
"""Alpha.12 local backup + verify + <=80 MiB split; never uploads/deletes."""
from pathlib import Path
import hashlib,json,zipfile
R=Path(__file__).resolve().parents[1];B=R/'respaldos';B.mkdir(exist_ok=True)
archive=B/'autofact-alpha12-completo.zip';assert not archive.exists()
excluded={'target','node_modules','.git','__pycache__','.cache','.venv','.pytest_cache','.arena'}
files=[p for p in R.rglob('*')if p.is_file()and not any(s in excluded for s in p.relative_to(R).parts)and not p.name.startswith(('autofact-alpha12-completo.zip','backup-alpha12-'))]
files.extend([R/'target/release/autofact',R/'target/x86_64-pc-windows-gnu/release/autofact.exe'])
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
manifest={'version':'alpha.12','excluded_generated_directories':sorted(excluded),'files':[{'path':p.relative_to(R).as_posix(),'size':p.stat().st_size,'sha256':sha(p)}for p in sorted(files)]}
with zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
 for p in sorted(files):z.write(p,p.relative_to(R).as_posix())
 z.writestr('MANIFIESTO_ALPHA12.json',json.dumps(manifest,ensure_ascii=False,indent=2)+'\n')
with zipfile.ZipFile(archive)as z:
 assert z.testzip()is None
 for row in manifest['files']:
  b=z.read(row['path']);assert len(b)==row['size']and hashlib.sha256(b).hexdigest()==row['sha256']
verified={'path':archive.relative_to(R).as_posix(),'size':archive.stat().st_size,'sha256':sha(archive),'verified_files':len(files),'manifest':'MANIFIESTO_ALPHA12.json'}
(B/'backup-alpha12-verificado.json').write_text(json.dumps(verified,indent=2)+'\n')
parts=[]
with archive.open('rb')as f:
 for i in range(1,100):
  b=f.read(80*1024*1024)
  if not b:break
  p=B/(archive.name+'.parte%02d'%i);p.write_bytes(b);parts.append({'path':p.relative_to(R).as_posix(),'size':len(b),'md5':hashlib.md5(b).hexdigest(),'sha256':hashlib.sha256(b).hexdigest()})
h=hashlib.sha256()
for row in parts:h.update((R/row['path']).read_bytes())
assert h.hexdigest()==verified['sha256']and sum(r['size']for r in parts)==verified['size']
(B/'backup-alpha12-partes.json').write_text(json.dumps(parts,indent=2)+'\n');print(json.dumps({'backup':verified,'parts':parts},indent=2))
