#!/usr/bin/env python3
"""Restore archived visual/verification evidence only on demand; never clobber.
Archive entries are selected exclusively by the cleanup inventory and SHA256.
"""
from pathlib import Path
import json,zipfile,hashlib
HOME=Path(__file__).resolve().parents[2];archive=HOME/'archivo-historico'
manifest=json.loads((archive/'inventario-restauracion.json').read_text())
for item in manifest['files']:
 target=HOME/item['path'];assert target.is_relative_to(HOME/'autofact')
 if target.exists():
  assert hashlib.sha256(target.read_bytes()).hexdigest()==item['sha256'],f'Existing modified file: {target}'
  continue
 with zipfile.ZipFile(archive/item['archive'])as z:data=z.read(item['entry'])
 assert hashlib.sha256(data).hexdigest()==item['sha256']
 target.parent.mkdir(parents=True,exist_ok=True)
 with target.open('xb')as f:f.write(data)
print('Historical evidence restored and verified; no existing files replaced.')
