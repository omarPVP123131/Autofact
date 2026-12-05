import csv,json,statistics,sys
from pathlib import Path
b=Path(sys.argv[1]);cpu=list(csv.DictReader((b/'cpu-frames.csv').open()));gpu=list(csv.DictReader((b/'timestamps.csv').open()));out={}
def stats(v):
 s=sorted(v);return {f'p{p}':s[(len(s)-1)*p//100]for p in [50,95,99]}
for state in sorted({r['state']for r in cpu}):
 rows=[r for r in cpu if r['state']==state];frames={int(r['end_frame'])-1 for r in rows};samples=[r for r in gpu if int(r['frame'])in frames]
 stages={}
 for name in sorted({r['stage']for r in samples}):
  rs=[r for r in samples if r['stage']==name];assert len(rs)==len(rows),(state,name,len(rs),len(rows))
  stages[name]={k:stats([float(r[k])for r in rs])for k in ['cpu_call_ms','gl_interval_ms']}
 out[state]=dict(cpu_frame_ms=stats([float(r['cpu_frame_ms'])for r in rows]),stages=stages,frames=len(rows),skipped=max(int(r['skipped_frames'])for r in samples))
(b/'SUMMARY.json').write_text(json.dumps(out,indent=2)+'\n')
for state,d in out.items():
 print(state,'frame p50/p95',d['cpu_frame_ms'])
 for stage,s in d['stages'].items():print(' ',stage,'CPU p50',round(s['cpu_call_ms']['p50'],3),'GL interval p50',round(s['gl_interval_ms']['p50'],3))
