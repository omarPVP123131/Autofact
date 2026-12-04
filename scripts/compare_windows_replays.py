#!/usr/bin/env python3
"""Compare actual cross-platform replays, and label the historical web oracle."""
from pathlib import Path
import json,hashlib,argparse
p=argparse.ArgumentParser();p.add_argument('--execution',required=True);args=p.parse_args()
R=Path(__file__).resolve().parents[1];A=R/'pruebas-windows'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def rows(file):
 d={}
 for line in file.read_text(encoding="utf-8-sig").splitlines():
  case,index,status,obs=line.split('\t');d[(case,int(index))]=(status,json.loads(obs))
 return d
linux=rows(A/'replay-linux/native.tsv');win=rows(A/'replay-windows/native.tsv');historical=rows(R/'auditoria-funcional/native.tsv')
previous=json.loads((R/'auditoria-funcional/resultados.json').read_text(encoding="utf-8-sig"));web={(x['case'],x['index']):x for x in previous['rows']}
assert len(linux)==len(win)==len(web)==186 and linux.keys()==win.keys()==web.keys()
assert len({c for c,_ in win})==24
records=[]
for (case,index),obs in sorted(win.items()):
 name=f'{case}-{index}.map';lp=A/'replay-linux/native'/name;wp=A/'replay-windows/native'/name;w=web[(case,index)]
 assert wp.read_bytes()==lp.read_bytes(),name
 assert obs==linux[(case,index)]==historical[(case,index)],name+' observations'
 assert sha(wp)==w['web_sha256'],name+' historical web save'
 assert w['observation_differences']==[] and not w['error']
 records.append({'case':case,'index':index,'sha256':sha(wp),'windows_linux_observations_equal':True,'historical_web_map_equal':True,'action_exercised':not w['not_exercised']})
assert sum(not r['action_exercised']for r in records)==6
traces=[]
for lp in sorted((A/'traza-linux').glob('[0-9][0-9]-*.map')):
 wp=A/'traza-windows'/lp.name;assert lp.read_bytes()==wp.read_bytes(),lp.name;traces.append({'file':lp.name,'sha256':sha(lp)})
assert len(traces)==8
provenance=json.loads((R/'auditoria-funcional/antes/procedencia.json').read_text(encoding="utf-8-sig"));reference=provenance['unchanged_game_hashes']['jugar_autofact.html'];assert sha(R/'jugar_autofact.html')==reference
report={'execution':args.execution,'passed':True,'scenarios':24,'checkpoints':186,'actions_exercised':180,'not_exercised':6,'windows_linux_save_and_observation_matches':186,'historical_web_map_and_observation_matches':186,'historical_web_reference_sha256':reference,'browser_rerun':False,'trace_checkpoints':8,'trace_matches':8,'rows':records,'traces':traces,'limitations':['DesktopUi hit-testing + shared Session, not OS-level production gameplay controls','Six absent controls are not exercised actions','Web comparison uses preserved historical browser evidence, not a new browser run','No visual, DPI, audio or universal parity certification']}
(A/'paridad-replay.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print('Scoped Windows replay gate PASS: 186/186 states and observations; 180 actions / 6 unexercised; 8/8 core trace. Web oracle is historical.')
