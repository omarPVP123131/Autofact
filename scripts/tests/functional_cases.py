#!/usr/bin/env python3
"""Defines reproducible functional-audit fixtures; never edits the game."""
from pathlib import Path
import json
R=Path(__file__).resolve().parents[2];A=R/'auditoria-funcional';(A/'fixtures').mkdir(parents=True,exist_ok=True)
cases=[]
def op(name,kind,arg='',native='',web='',expect=None):return dict(name=name,op=kind,arg=str(arg),native=native,web=web,expect=expect or {})
def click(name,n,w,expect=None):return op(name,'click','',n,w,expect)
def case(name,fixture,steps):
 cases.append(dict(id=name,fixture='# Autofact save v11\n'+fixture,steps=[op('estado inicial','noop')]+steps))
openlab=op('abrir laboratorio por selección del mundo','select','4.5,4.5')
case('investigacion','LAB 4 4 E 0 0 1\nBACKPACK 0 0 0 0 0 0 8 0 0\n',[
 openlab,click('elegir tecnología bloqueada','Research(1)','.research-card >> nth=1'),click('confirmación bloqueada','StartResearch','#research-start',{'status':'disabled','project':-1}),
 click('elegir Laboratorios no inicia','Research(0)','.research-card >> nth=0',{'project':-1}),click('depositar 8 Chips','Command(27)','#research-deposit',{'item6':8}),
 op('dos segundos sin asignación','tick',40,expect={'project':-1,'item6':8}),click('confirmar investigación','StartResearch','#research-start',{'project':0}),
 op('avance científico','tick',60),click('pausar laboratorio','Command(36)','#research-pause',{'standby':1}),op('tiempo en pausa','tick',40),
 click('reanudar laboratorio','Command(36)','#research-pause',{'standby':0}),op('completar tecnología sin siguiente automático','tick',140,expect={'project':-1,'item6':0}),
 click('detener sin proyecto está deshabilitado','Command(35)','#research-stop',{'status':'disabled'}),op('persistencia de progreso','reload')])
case('laboratorios_independientes','RESEARCH 1 none 8 0 0 0 8\nLAB 4 4 E 8 0 1\nLAB 8 4 E 8 0 1\n',[
 openlab,click('elegir Logística','Research(1)','.research-card >> nth=1'),click('confirmar en primer laboratorio','StartResearch','#research-start',{'project':1}),op('avance primer laboratorio','tick',45),
 op('abrir segundo laboratorio','select','8.5,4.5',expect={'project':-1}),click('elegir Producción','Research(2)','.research-card >> nth=2'),click('confirmar segundo laboratorio','StartResearch','#research-start',{'project':2}),op('avance en paralelo','tick',45),click('detener segundo','Command(35)','#research-stop',{'project':-1}),click('recoger sobrantes','Command(21)','#research-return',{'item6':0}),op('recargar ambos proyectos','reload')])
case('crafteo_cadena','BACKPACK 2 0 1 0 0 0 0 0 0\n',[
 op('abrir mochila','inventory'),click('fabricar Chip con pasos automáticos','Craft(5)','.craft-card >> nth=5'),op('guardar y cargar cola con staging','reload'),op('terminar cadena','tick',120,expect={'bag6':1}),op('cerrar mochila','escape')])
case('cancelar_lote','BACKPACK 0 12 0 0 0 0 0 0 0\n',[
 op('abrir mochila','inventory'),click('encolar engranaje 1','Craft(4)','.craft-card >> nth=4'),click('encolar engranaje 2','Craft(4)','.craft-card >> nth=4'),
 click('cancelar lote desde su píldora','Cancel(0)','.q-pill >> nth=0'),op('tiempo tras cancelación','tick',80),op('persistencia tras cancelar','reload')])
case('crafteo_sin_material','BACKPACK 0 0 0 0 0 0 0 0 0\n',[op('abrir mochila','inventory'),click('Chip deshabilitado sin materiales','Craft(5)','.craft-card >> nth=5',{'status':'disabled'}),op('cerrar con Escape','escape')])
machines=[
 ('cinta','BELT 4 4 E plate 0\n',[]),
 ('extractor','CONFIG require_veins 1\nVEIN 4 4 ore\nVEIN_STOCK 4 4 2\nMINER 4 4 E 0.1 ore 0\n',[op('sin salida no consume veta','tick',40),]),
 ('horno','SMELTER2 4 4 E auto ore 1 0 3 2 0\nBACKPACK 5 0 4 0 0 0 0 0 0\n',[click('solo cobre','Command(17)','#btn-sm-cu'),click('solo hierro','Command(16)','#btn-sm-fe'),click('automático','Command(15)','#btn-sm-auto'),click('alimentar horno','Command(37)','#machine-feed')]),
 ('divisor','SPLITTER 4 4 E none 0 none\n',[click('filtro Chip','Command(14)','#btn-flt-7'),click('filtro Madera','Command(34)','#btn-flt-9'),click('quitar filtro','Command(4)','#btn-flt-0')]),
 ('brazo','INSERTER 4 4 E none 0 1 none\n',[click('filtro Cobre','Command(10)','#btn-flt-3'),click('filtro Carbón','Command(30)','#btn-flt-8')]),
 ('subterranea','UNDERGROUND 4 4 E in none 0\n',[click('salida subterránea','Command(8)','#btn-ug-out'),click('entrada subterránea','Command(7)','#btn-ug-in')]),
 ('ensambladora','ASSEMBLER 4 4 1 E wire 0 2 0 0 0 0\nBACKPACK 0 8 0 4 0 0 0 0 0\n',[click('depositar ingredientes','Command(37)','#machine-feed'),click('elegir Engranaje','Command(19)','#btn-rec-gear'),click('elegir Chip','Command(20)','#btn-rec-mod'),click('mejora bloqueada','Command(28)','#btn-asm-mk2',{'status':'disabled'})]),
 ('generador','CONFIG require_power 1\nCOAL_GEN 4 4 E 0 0 0 0\nPOWER_POLE 6 4\nBACKPACK 0 0 0 0 0 0 0 5 8\n',[click('depositar combustible compatible','Command(37)','#machine-feed'),op('quemar combustible y actualizar red','tick',80)]),
]
for name,fixture,extra in machines:
 case('maquina_'+name,fixture,[op('abrir máquina','select','4.5,4.5')]+extra+[
 click('pausar','Command(36)','#machine-standby',{'standby':1}),op('tiempo de máquina pausada','tick',20),click('reanudar','Command(36)','#machine-standby',{'standby':0}),
 click('orientar al norte','Direction(3)','.direction-box [data-dir="3"]'),click('recoger materiales','Command(21)','#btn-insp-collect'),click('copiar conserva inspector abierto como web','Command(3)','#btn-insp-pip',{'modal':True})])
for name,fixture in [('almacen','SILO2 4 4 3 4 0 0 0 0 0 0 0\nBACKPACK 2 5 0 0 0 0 0 0 0\n'),('poste','POWER_POLE 4 4\n')]:
 steps=[op('abrir máquina','select','4.5,4.5')]
 if name=='almacen':steps += [click('depositar mochila','Command(37)','#machine-feed'),click('recoger contenido','Command(21)','#btn-insp-collect')]
 steps += [click('desmontar y cerrar','Command(2)','#btn-insp-dem',{'kind':0,'modal':False}),op('persistir desmontaje','reload')]
 case('maquina_'+name,fixture,steps)
case('veta_agotada','CONFIG require_veins 1\nVEIN 4 4 ore\nVEIN_STOCK 4 4 2\nMINER 4 4 E 0.1 ore 0\nSILO2 5 4 0 0 0 0 0 0 0 0 0\n',[op('abrir extractor','select','4.5,4.5'),op('extraer las dos unidades','tick',30,expect={'info1':0}),op('verificar agotamiento persistente','reload')])
case('rutas_camion','DEPOT 4 4 E recv none -2147483648 -2147483648 0 50 0 0 0 0 0 0 0\nDEPOT 20 4 E recv none -2147483648 -2147483648 0 0 0 0 0 0 0 0 0\n',[op('abrir estación origen','select','4.5,4.5'),click('elegir enviar','DepotChoose','#depot-send'),click('enlazar destino','DepotTarget(20, 4)','.depot-destinations button >> nth=0'),op('camión en tránsito','tick',30),op('guardar y cargar camión','reload'),op('entrega y regreso','tick',700),click('cambiar a recibir','DepotReceive','#depot-receive'),op('persistir ruta retirada','reload')])
case('catalogo_construccion','BACKPACK 0 100 0 100 100 100 100 0 0\n',[op('abrir mochila','inventory'),click('pestaña construir','Tab(true)','#tab-btn-cat'),click('elegir estación','Tool(14)','.cat-card:has-text("Estación de Camiones")',{'tool':14,'modal':False}),op('colocar estación','world_click','40.5,30.5'),op('seleccionar edificio colocado','select','40.5,30.5',expect={'kind':13}),click('desmontar estación','Command(2)','#btn-insp-dem',{'kind':0})])
case('cancelar_lote_persistido','BACKPACK 0 0 0 0 0 0 0 0 0\nHAND_CRAFT 0.0000 hand_gear:3\n',[op('abrir mochila','inventory'),click('cancelar lote persistido de tres unidades','Cancel(0)','.q-pill >> nth=0',{'bag1':6,'save_lacks':'^HAND_CRAFT '}),op('tiempo después de cancelar lote','tick',80,expect={'bag1':6,'bag5':0}),op('recargar resultado','reload')])
case('seis_recetas','BACKPACK 2 8 2 4 4 2 0 0 6\n',[op('abrir mochila','inventory')]+[click('encolar receta '+str(i),'Craft('+str(i)+')','.craft-card >> nth='+str(i)) for i in range(6)]+[op('finalizar seis recetas','tick',160)])
case('mejora_mk2','RESEARCH 7 none 8 15 25 0 48\nASSEMBLER 4 4 1 E wire 0 0 0 0 0 0\nBACKPACK 0 12 0 10 0 0 0 0 0\n',[op('abrir ensambladora desbloqueada','select','4.5,4.5'),click('mejorar a Mk.2','Command(28)','#btn-asm-mk2',{'save_has':'^ASSEMBLER 4 4 2 '}),op('persistir mejora','reload')])
case('sin_electricidad','CONFIG require_power 1\nASSEMBLER 40 40 1 E wire 0 5 0 0 0 0\n',[op('abrir ensambladora sin red','select','40.5,40.5'),op('sin electricidad no fabrica','tick',120,expect={'item3':5,'save_has':'^ASSEMBLER 40 40 1 E wire 0.0000 5 0 0 0 0$'}),op('persistir estado sin energía','reload')])
# Independent outcome: destination really receives cargo, not merely an identical route string.
for c in cases:
 if c['id']=='rutas_camion':
  for st in c['steps']:
   if st['name']=='entrega y regreso':st['expect']={'save_has':'^DEPOT 20 4 E recv none .* 0 50 0 0 0 0 0 0 0$'}
case('horno_salida_y_retirada','SMELTER2 4 4 E auto ore 1 0 8 2 0\n',[op('abrir horno con salida','select','4.5,4.5'),click('recoger dos placas producidas','Command(21)','#btn-insp-collect',{'bag1':2}),op('no ofrecer recogida si solo queda entrada','absent','', 'Command(21)','#btn-insp-collect',{'status':'absent'}),op('persistir retirada de salida','reload')])
case('copiar_laboratorio','LAB 4 4 E 0 0 1\n',[op('abrir laboratorio','select','4.5,4.5'),click('copiar laboratorio sí cierra modal especial','Command(3)','#research-copy',{'modal':False,'kind':0,'tool':9})])
lines=[]
for c in cases:
 (A/'fixtures'/f"{c['id']}.map").write_text(c['fixture'])
 for i,s in enumerate(c['steps']):lines.append('\t'.join([c['id'],str(i),s['op'],s['arg'],s['native'],s['web']]))
(A/'casos.tsv').write_text('\n'.join(lines)+'\n');(A/'casos.json').write_text(json.dumps(cases,ensure_ascii=False,indent=2)+'\n')
print(len(cases),'cases,',len(lines),'checkpoints')
