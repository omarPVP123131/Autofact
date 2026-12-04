#!/usr/bin/env python3
"""Regression against preserved iteration-2 native captures, NOT web parity.
The opaque modal interior and the no-modal frame must not change when adding
backdrop blur/shadow. Original images are compared without rescaling.
"""
from pathlib import Path
import json
import numpy as np
from PIL import Image
A=Path(__file__).resolve().parents[1]/'auditoria'
PANELS={'inventario':(22,60,1056,700),'construccion':(22,60,1056,700),'investigacion':(20,20,1060,780),'ensambladora':(100,46,900,728),'estacion':(100,49,900,722)}
report={'reference':'Preserved native iteration 2, not the HTML','checks':[]}
for scene in ['mundo',*PANELS]:
    old=np.asarray(Image.open(A/'iteracion2'/f'{scene}.png').convert('RGB'))
    new=np.asarray(Image.open(A/'desktop-despues'/f'{scene}.png').convert('RGB'))
    rect=[0,0,1100,820]
    if scene in PANELS:
        x,y,w,h=PANELS[scene];rect=[x+16,y+16,x+w-16,y+h-16]
    x,y,xx,yy=rect
    diff=np.any(old[y:yy,x:xx]!=new[y:yy,x:xx],axis=2)
    row={'scene':scene,'region_xyxy':rect,'pixels_checked':int(diff.size),'different_pixels':int(diff.sum()),'exactly_preserved':not bool(diff.any())}
    report['checks'].append(row)
    print(scene,'unchanged' if row['exactly_preserved'] else 'CHANGED',row['different_pixels'],'different pixels')
(A/'composicion-regresion.json').write_text(json.dumps(report,indent=2)+'\n')
if not all(r['exactly_preserved']for r in report['checks']):raise SystemExit(1)
