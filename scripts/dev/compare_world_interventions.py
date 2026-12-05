#!/usr/bin/env python3
"""Validate/analyze R,M,P,S,S,P,M,R test-only shader interventions.
Deltas are compiler/queue/whole-frame interventions, NOT additive component costs.
"""
import argparse
import json
from pathlib import Path

p=argparse.ArgumentParser(description=__doc__)
p.add_argument('evidence',type=Path)
p.add_argument('output',type=Path,help='new JSON report, never overwrite evidence')
a=p.parse_args();assert not a.output.exists()
modes=['reference','materials_off','points_off','pcf_off','pcf_off','points_off','materials_off','reference']
runs={i:json.loads((a.evidence/f'attribution-{i}-{m}'/'SUMMARY.json').read_text())for i,m in enumerate(modes,1)}
source=runs[1]['source_sha256'];cases=runs[1]['cases'];assert len(cases)==6
for i,d in runs.items():
    assert d['diagnostic_mode']==modes[i-1] and d['queries_enabled']
    assert d['source_sha256']==source and set(d['cases'])==set(cases)
    for k,c in d['cases'].items():
        assert c['samples']==24 and len(c['stages'])==8
        assert c['counts']==cases[k]['counts'] and c['save_sha256']==cases[k]['save_sha256']
result={'limits':['Software Mesa, not physical hardware','24 samples per case/run; p99 exploratory','Changed appearance is intentionally diagnostic, never a quality/performance option','Deltas include compiler optimization, changed branch paths and queue waits; do not add/subtract as isolated costs'], 'source_sha256':source,'all_saves_and_counts_equal':True,'cases':{}}
for k in cases:
    ref=sum(runs[i]['cases'][k]['completed_mean_frame_ms']for i in [1,8])/2
    glref=sum(runs[i]['cases'][k]['stages']['opaque']['gl_interval_ms']['p50']for i in [1,8])/2
    row={}
    for mode,ids in [('reference',[1,8]),('materials_off',[2,7]),('points_off',[3,6]),('pcf_off',[4,5])]:
        rs=[runs[i]['cases'][k]for i in ids]
        assert rs[0]['rgba_sha256']==rs[1]['rgba_sha256'],(k,mode,'intervention must repeat exactly')
        if mode!='reference':assert rs[0]['rgba_sha256']!=cases[k]['rgba_sha256'],(k,mode,'ablation did not change pixels')
        means=[r['completed_mean_frame_ms']for r in rs];medians=[r['stages']['opaque']['gl_interval_ms']['p50']for r in rs]
        row[mode]={'completed_means_ms':means,'opaque_gl_p50_ms':medians,'completed_change_percent':100*(sum(means)/2/ref-1),'opaque_change_percent':100*(sum(medians)/2/glref-1),'repeat_rgba_exact':True}
    result['cases'][k]=row
    print(k,[(m,round(r['opaque_change_percent'],2),round(r['completed_change_percent'],2))for m,r in row.items()])
a.output.parent.mkdir(parents=True,exist_ok=True)
a.output.write_text(json.dumps(result,indent=2)+'\n')
print('WORLD_INTERVENTIONS_ANALYSIS_PASS')
