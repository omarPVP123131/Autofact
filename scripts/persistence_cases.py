#!/usr/bin/env python3
"""Separate additional scope; preserves the delivered 24-case baseline."""
from pathlib import Path
import json
R=Path(__file__).resolve().parents[1];A=R/'auditoria-persistencia';(A/'fixtures').mkdir(parents=True,exist_ok=True)
def op(name,kind='key',arg='',native='',web='',expect=None):return dict(name=name,op=kind,arg=arg,native=native,web=web,expect=expect or {})
def click(name,native,web):return op(name,'click',native=native,web=web)
cs=[]
def case(id,fixture,steps):cs.append(dict(id=id,fixture='# Autofact save v11\n'+fixture,steps=[op('estado inicial','noop')]+steps))
sel=op('abrir inspector','select','4.5,4.5')
case('teclado_copiar_cinta','BELT 4 4 E plate 0\n',[sel,op('Q copia y cierra','key','q',expect={'modal':False,'tool':1})])
case('teclado_recoger_horno','SMELTER2 4 4 E auto ore 1 0 8 2 0\n',[sel,op('G recoge con inspector','key','g',expect={'bag1':2,'modal':True})])
case('teclado_cerrar_investigacion','LAB 4 4 E 0 0 1\n',[sel,op('T cierra investigación','key','t',expect={'modal':False})])
case('teclado_rotar','BELT 4 4 E plate 0\n',[sel,op('R gira conservando inspector','key','r',expect={'modal':True})])
case('teclado_guardar_cargar_modal','SMELTER2 4 4 E auto ore 1 0 8 2 0\n',[sel,op('F5 guarda con inspector','key','F5'),click('recoger salida','Command(21)','#btn-insp-collect'),op('F9 restaura','key','F9',expect={'bag1':0})])
case('menu_y_teclado','BELT 4 4 E plate 0\n',[click('abrir menú','System','#btn-sys-toggle'),click('guardar por menú','Save','#btn-save'),sel,op('rotar tras guardar','key','r'),op('cargar por F9','key','F9')])
case('teclado_y_menu','BELT 4 4 E plate 0\n',[op('guardar por F5','key','F5'),sel,op('rotar tras guardar','key','r'),op('cerrar inspector','escape'),click('abrir menú','System','#btn-sys-toggle'),click('cargar por menú','Load','#btn-load')])
(A/'casos.json').write_text(json.dumps(cs,ensure_ascii=False,indent=2)+'\n');lines=[]
for c in cs:
 (A/'fixtures'/f"{c['id']}.map").write_text(c['fixture'])
 for i,s in enumerate(c['steps']):lines.append('\t'.join([c['id'],str(i),s['op'],s['arg'],s['native'],s['web']]))
(A/'casos.tsv').write_text('\n'.join(lines)+'\n');print(len(cs),'cases',len(lines),'checkpoints')
