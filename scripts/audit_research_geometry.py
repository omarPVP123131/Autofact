#!/usr/bin/env python3
"""Research DOM/native geometry diagnostic; not a screenshot parity certificate."""
from pathlib import Path
import json
A=Path(__file__).resolve().parents[1]/'auditoria'
dom=json.loads((A/'web/investigacion.layout.json').read_text())
byid={r['id']:r for r in dom if r['id']}
ids={'Command(27)':'research-deposit','Command(35)':'research-stop','Command(36)':'research-pause','StartResearch':'research-start','Close':'research-close'}
cards=[r for r in dom if r['tag']=='BUTTON' and 'research-card' in r['cls'].split()]
rows=[]
for line in (A/'desktop-despues/investigacion.hitboxes.tsv').read_text().splitlines():
    action,x,y,w,h,label=line.split('\t',5)
    ref=cards[int(action[9:-1])] if action.startswith('Research(') else byid.get(ids.get(action,''))
    if not ref:continue
    expected=ref['rect'][:]
    if action.startswith('Command(') or action=='StartResearch':
        # The native hitbox must cover only the visible part inside the sidebar.
        rx,ry,rw,rh=expected;bottom=min(ry+rh,799);ry=max(ry,139);expected=[rx,ry,rw,max(0,bottom-ry)]
    actual=list(map(int,[x,y,w,h]));delta=[round(a-b,6) for a,b in zip(actual,expected)]
    rows.append({'action':action,'label':label,'web_rect':ref['rect'],'visible_web_rect':expected,'native_rect':actual,'delta_xywh':delta,'max_abs_delta_px':max(map(abs,delta))})
report={'controls_compared':len(rows),'max_abs_delta_px':max(r['max_abs_delta_px'] for r in rows),'comparisons':rows}
(A/'geometria-investigacion.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')
print(report['controls_compared'],'research controls; max x/y/w/h delta',report['max_abs_delta_px'],'px')
assert len(rows)==9
assert report['max_abs_delta_px']<=1, 'Research geometry regressed by more than integer rounding'
