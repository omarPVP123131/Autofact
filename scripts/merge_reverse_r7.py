#!/usr/bin/env python3
"""Integrate independently recorded reverse-night retakes; retain excluded originals.
Usage: merge_reverse_r7.py EVIDENCE RETAKE_DIR [RETAKE_DIR...]
Then run review_assembled_r7.py with RESUME and no filter to consolidate all cases.
"""
from pathlib import Path
import json,sys,shutil
W=Path(sys.argv[1]).resolve();archive=W/'attempt04-reverse-mk3-clipped-base';archive.mkdir(exist_ok=True)
for root in map(Path,sys.argv[2:]):
 result=json.loads((root/'resultados.json').read_text());assert result['passed']
 for rec in result['cases']:
  assert rec['tier']==3 and rec['mode']=='flow'and len(rec['stages'])==1
  name=rec['case'];src=root/name;dst=W/'matriz'/name;old=json.loads((dst/'observaciones.json').read_text());assert old['binary_sha256']==rec['binary_sha256'];assert (src/'fixture.map').read_bytes()==(dst/'fixture.map').read_bytes()
  stage=rec['stages'][0];assert stage['label']=='noche-entrada'and stage['moving_cargo_samples']>2 and stage['stored_final']>stage['stored_initial'];stage['retake_origin']=root.name;stage['fresh_fixture_independent_recording']=True
  backup=archive/name;backup.mkdir();shutil.copy2(dst/'observaciones.json',backup/'observaciones-antes.json')
  for p in src.glob('noche-entrada-*'):
   if(dst/p.name).exists():shutil.move(str(dst/p.name),backup/p.name)
   shutil.copy2(p,dst/p.name)
  shutil.copy2(src/'observaciones.json',dst/'noche-entrada-observaciones.json');shutil.copy2(src/'final.map',dst/'noche-entrada-final.map')
  old['stages']=[stage if s['label']=='noche-entrada'else s for s in old['stages']];old['reverse_retake_note']='Fresh isolated fixture and 11s of real night transit; corrected whole-machine framing. Not a continuation of the earlier clip.'
  (dst/'observaciones.json').write_text(json.dumps(old,ensure_ascii=False,indent=2)+'\n');print(name,'reverse-night replaced, original archived')
