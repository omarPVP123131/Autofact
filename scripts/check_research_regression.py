#!/usr/bin/env python3
"""Iteration 5 scope check: other native scenes stay byte-identical, research improves.
Improvement is not the exact HTML/native parity gate (which must still fail).
"""
from pathlib import Path
from PIL import Image
import numpy as np
import json
A=Path(__file__).resolve().parents[1]/'auditoria'
checks=[]
for scene in ['mundo','inventario','construccion','ensambladora','estacion']:
    old=A/'iteracion4'/f'{scene}.png'
    if not old.exists():old=A/'iteracion3'/f'{scene}.png'
    if not old.exists(): old=A/'iteracion2'/f'{scene}.png' # world was unchanged in iteration 3
    before=np.asarray(Image.open(old).convert('RGB'))
    after=np.asarray(Image.open(A/'desktop-despues'/f'{scene}.png').convert('RGB'))
    n=int(np.any(before!=after,axis=2).sum())
    checks.append({'scene':scene,'reference':str(old.relative_to(A)),'different_pixels':n,'exactly_preserved':n==0})
    print(scene, n, 'changed pixels')
web=np.asarray(Image.open(A/'web/investigacion.png').convert('RGB')).astype(float)
old=np.asarray(Image.open(A/'iteracion4/investigacion.png').convert('RGB')).astype(float)
new=np.asarray(Image.open(A/'desktop-despues/investigacion.png').convert('RGB')).astype(float)
research={'previous_different_pct':float(np.any(web!=old,axis=2).mean()*100),'current_different_pct':float(np.any(web!=new,axis=2).mean()*100),'previous_mae_same_web_reference':float(np.abs(web-old).mean()),'current_mae':float(np.abs(web-new).mean()),'regions':{}}
for name,(x,y,xx,yy) in {'header':(21,23,1079,139),'sidebar':(21,139,321,799),'tree':(321,139,1079,799)}.items():
    research['regions'][name]={'previous_mae':float(np.abs(web-old)[y:yy,x:xx].mean()),'current_mae':float(np.abs(web-new)[y:yy,x:xx].mean())}
report={'iteration':5,'checks':checks,'research':research,'warning':'Scope regression and MAE diagnostics, NOT exact parity certification.'}
(A/'investigacion-regresion.json').write_text(json.dumps(report,indent=2)+'\n')
assert all(c['exactly_preserved'] for c in checks)
assert research['current_mae']<research['previous_mae_same_web_reference']
print('Research full-screen MAE:', research['previous_mae_same_web_reference'],'->',research['current_mae'])

assert all(r['current_mae']<r['previous_mae'] for r in research['regions'].values()), 'A research region regressed'
