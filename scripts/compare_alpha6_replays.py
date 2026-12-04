#!/usr/bin/env python3
"""Compare current platforms; explicitly bound the intentional terrain-generation delta.
Does not overwrite/relabel the frozen historical browser oracle as current PASS.
"""
from pathlib import Path
import json,gzip,hashlib,collections,argparse
parser=argparse.ArgumentParser();parser.add_argument('--execution',default='alpha.6 Linux and Windows PE/Wine; no OS input in this replay layer');parser.add_argument('--output',default='pruebas-alpha6/replay-comparado.json');parser.add_argument('--replay-root',default='pruebas-windows');args=parser.parse_args()
R=Path(__file__).resolve().parents[1];A=R/args.replay_root
def rows(p):
 d={}
 for l in p.read_text(encoding='utf-8-sig').splitlines():
  case,i,status,obs=l.split('\t');d[(case,int(i))]=(status,json.loads(obs))
 return d
a=rows(A/'replay-linux/native.tsv');b=rows(A/'replay-windows/native.tsv');old=rows(R/'auditoria-funcional/native.tsv');assert len(a)==len(b)==len(old)==186 and a.keys()==b.keys()==old.keys();assert len({k[0]for k in a})==24
changed=[];records=[]
for k in sorted(a):
 name=f'{k[0]}-{k[1]}.map';p=A/'replay-linux/native'/name;q=A/'replay-windows/native'/name;raw=p.read_bytes();assert raw==q.read_bytes(),name+' current platforms';assert a[k]==b[k]==old[k],name+' observations'
 previous=gzip.decompress((R/'auditoria-funcional/native'/(name+'.gz')).read_bytes()).decode().splitlines();current=raw.decode().splitlines();delta=set(previous)^set(current);prefixes={l.split()[0]for l in delta if l};assert prefixes<={'GENERATED','VEIN'},(name,prefixes)
 if delta:changed.append({'checkpoint':name,'changed_record_types':sorted(prefixes)})
 records.append({'checkpoint':name,'sha256':hashlib.sha256(raw).hexdigest(),'current_platforms_and_historical_observations_equal':True})
traces=[]
for p in sorted((A/'traza-linux').glob('[0-9][0-9]-*.map')):
 q=A/'traza-windows'/p.name;assert p.read_bytes()==q.read_bytes();traces.append(p.name)
assert len(traces)==8
report={'passed':True,'execution':args.execution,'scenarios':24,'checkpoints':186,'current_platform_map_matches':186,'historical_observation_matches':186,'historical_maps_unchanged':186-len(changed),'intentional_generation_delta':changed,'reason':'Persistent generation follows the engineer with fixed radius 3, no longer the render camera. Only GENERATED and VEIN records differ from historical saves. No map format change.','trace_matches':8,'trace_files':traces,'rows':records,'limits':['historical browser evidence was not rerun','six absent controls remain unexercised, 180 exercised actions','not Windows real, GPU/DPI or full visual/gameplay certification']}
output=R/args.output;output.parent.mkdir(parents=True,exist_ok=True)
output.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print('PASS: 186/186 current platform states, 186/186 historical observations; historical map differences bounded to GENERATED/VEIN:',len(changed))
