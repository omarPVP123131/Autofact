#!/usr/bin/env python3
"""Stage generated project artifacts for Drive; delete only with verified receipts.
No network credentials are handled here. Upload each ZIP and independently read
Drive size/MD5/parent. Supply these verified records to `clean --receipts PATH`.
Compilation trees are disposable and not archived by this script.
"""
import argparse,hashlib,json,shutil,zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def digest(p,algorithm='sha256'):
 h=hashlib.new(algorithm)
 with p.open('rb')as f:
  while b:=f.read(1024*1024):h.update(b)
 return h.hexdigest()
def candidates():
 for p in sorted(ROOT.iterdir()):
  if p.name.startswith(('pruebas-','auditoria-'))or p.name in ('releases','respaldos')or p.suffix=='.log':
   yield from ([p]if p.is_file()else sorted(q for q in p.rglob('*')if q.is_file()))
 for p in sorted((ROOT/'diseno').rglob('*')):
  if p.is_file()and(p.suffix in ('.png','.jpg','.jpeg')or p.name=='pruebas-maqueta.json'):yield p

def main():
 a=argparse.ArgumentParser(description=__doc__);a.add_argument('action',choices=['stage','clean']);a.add_argument('--staging',type=Path,required=True);a.add_argument('--receipts',type=Path);args=a.parse_args();s=args.staging.resolve()
 if args.action=='stage':
  s.mkdir(parents=True,exist_ok=True);assert not any(s.iterdir()),'Use an empty staging folder'
  files=list(candidates());batches=[];batch=[];size=0
  # Cap uncompressed batches at 80MB, guaranteeing ZIPs fit the upload limit.
  for p in files:
   n=p.stat().st_size;assert n<80_000_000,(p,n)
   if size+n>80_000_000 and batch:batches.append(batch);batch=[];size=0
   batch.append(p);size+=n
  if batch:batches.append(batch)
  records=[];inventory=[]
  for i,batch in enumerate(batches,1):
   out=s/f'autofact-archivo-generados-{i:02d}.zip';entries=[]
   with zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
    for p in batch:
     e={'path':p.relative_to(ROOT).as_posix(),'bytes':p.stat().st_size,'sha256':digest(p)};entries.append(e);z.write(p,e['path'])
    z.writestr('MANIFIESTO_ARCHIVO.json',json.dumps(entries,ensure_ascii=False,indent=2))
   with zipfile.ZipFile(out)as z:
    assert z.testzip()is None
    for e in entries:assert hashlib.sha256(z.read(e['path'])).hexdigest()==e['sha256']
   assert out.stat().st_size<100_000_000
   records.append({'name':out.name,'bytes':out.stat().st_size,'md5':digest(out,'md5'),'sha256':digest(out),'files':len(entries)});inventory.extend(entries)
  manifest={'archives':records,'inventory':inventory,'total_source_bytes':sum(e['bytes']for e in inventory)};(s/'inventory.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2));print(json.dumps({k:v for k,v in manifest.items()if k!='inventory'},indent=2))
 else:
  assert args.receipts;manifest=json.loads((s/'inventory.json').read_text());receipts=json.loads(args.receipts.read_text())
  for a in manifest['archives']:
   r=next(r for r in receipts if r['name']==a['name']);assert r['independent_get_verified']and r['drive_id']and r['parent'];assert int(r['bytes'])==a['bytes']and r['md5']==a['md5'];assert digest(s/a['name'],'md5')==a['md5']
  for e in manifest['inventory']:
   p=ROOT/e['path'];assert p.is_file()and digest(p)==e['sha256'],f'Changed since staging: {p}'
  for e in manifest['inventory']:(ROOT/e['path']).unlink()
  for p in sorted(ROOT.rglob('*'),key=lambda p:len(p.parts),reverse=True):
   if p.is_dir()and(p.name.startswith(('pruebas-','auditoria-'))or any(x.startswith(('pruebas-','auditoria-'))for x in p.relative_to(ROOT).parts)or p.name in ('respaldos','releases')):
    try:p.rmdir()
    except OSError:pass
  print(f"Removed {len(manifest['inventory'])} archived artifacts, {manifest['total_source_bytes']} bytes. Staging must be deleted after remote audit storage.")
if __name__=='__main__':main()
