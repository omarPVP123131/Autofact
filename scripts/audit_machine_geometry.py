#!/usr/bin/env python3
"""Compare native hitboxes with measured authoritative DOM rectangles.
This is a diagnostic, NOT the pixel-parity gate. No alignment or rescaling.
"""
import json
from pathlib import Path
A=Path(__file__).resolve().parents[1]/'auditoria'
MAP={'Command(37)':'machine-feed','Command(36)':'machine-standby','Command(3)':'btn-insp-pip','Command(2)':'btn-insp-dem','Close':'btn-insp-close','Command(18)':'btn-rec-wire','Command(19)':'btn-rec-gear','Command(20)':'btn-rec-mod','Command(28)':'btn-asm-mk2','Command(21)':'btn-insp-collect','DepotChoose':'depot-send','DepotReceive':'depot-receive'}
report={}
for name in ['ensambladora','estacion']:
    dom=json.loads((A/'web'/f'{name}.layout.json').read_text())
    byid={r['id']:r for r in dom if r['id']}; rows=[]
    for line in (A/'desktop-despues'/f'{name}.hitboxes.tsv').read_text().splitlines():
        action,x,y,w,h,label=line.split('\t',5)
        ref=byid.get(MAP.get(action,''))
        if action.startswith('Direction('):
            ref=next((r for r in dom if r['text']==label and r['tag']=='BUTTON'),None)
        if ref:
            native=list(map(int,[x,y,w,h]));delta=[round(v-e,6)for v,e in zip(native,ref['rect'])]
            rows.append({'action':action,'label':label,'web_rect':ref['rect'],'native_rect':native,'delta_xywh':delta,'max_abs_delta_px':max(map(abs,delta))})
    report[name]={'controls_compared':len(rows),'max_abs_delta_px':max(r['max_abs_delta_px']for r in rows),'comparisons':rows}
    print(name,len(rows),'controls; max x/y/w/h difference:',report[name]['max_abs_delta_px'],'px')
(A/'geometria-maquinas.json').write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n')
