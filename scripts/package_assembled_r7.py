#!/usr/bin/env python3
"""Package exact r7 binaries only after gate, 27 native cases and isolated benchmark.
No network or cleanup here. Remote upload/independent verification are separate.
"""
from pathlib import Path
from PIL import Image
import sys,json,re,hashlib,zipfile,io,base64,html,ast,os
R=Path(__file__).resolve().parents[1];W=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();O.mkdir(parents=True,exist_ok=True);assert not any(O.iterdir())
FOLDER=os.environ.get('AUTOFACT_RELEASE_FOLDER_ID','')
def load(p):return json.loads(p.read_text())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def digest(p):return dict(name=p.name,bytes=p.stat().st_size,md5=hashlib.md5(p.read_bytes()).hexdigest(),sha256=sha(p))
def esc(x):return html.escape(str(x),quote=True)
bins={'linux':R/'target/release/autofact','wine':R/'target/x86_64-pc-windows-gnu/release/autofact.exe'};hashes={k:sha(p)for k,p in bins.items()};baseline=sha(W/'autofact-r6-exacto');assert baseline=='7adb58eaea573f03abb394c7003a7680917203c193ad2786008d91702d21db87'
assert hashes['linux']!=baseline
checks={}
for platform,n in [('linux',268),('wine',271)]:
 text=(W/f'tests-{platform}.log').read_text();assert 'test result: FAILED'not in text
 count=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',text)));assert count==n;checks['rust-'+platform]=count
 assert 'r7_actual_assembled_parts_clear_sampled_port_throats ... ok'in text
 for group in ['pausa','estados','partida']:
  v=load(W/f'{group}-{platform}/resultados.json');assert v['passed']and v['binary_sha256']==hashes[platform];checks[group+'-'+platform]=len(v['checks'])
assert '60 real GL renders'in(W/'egl.log').read_text();assert 'Finished'in(W/'check-wasm.log').read_text()and 'error:'not in(W/'check-wasm.log').read_text()
audit0=load(W/'ensamblado-antes.json');audit=load(W/'ensamblado-final.json');assert audit0['overlap_candidates']==2788 and audit['overlap_candidates']==0 and audit['poses']==320
vis=load(W/'matriz/resultados.json');assert vis['passed']and vis['binary_sha256']==hashes['linux']and len(vis['cases'])==27
bm=load(W/'benchmark-marcha/resultados.json');assert len(bm['runs'])==6 and all(v['running']and v['elapsed_seconds']>=30 and v['binary_sha256']==(hashes['linux']if v['build']=='after'else baseline)for v in bm['runs'])
media=[]
for c in vis['cases']:
 assert c['binary_sha256']==hashes['linux']
 for s in c['stages']:
  root=W/'matriz'/c['case'];p=root/(s['label']+'-real-1280.gif');im=Image.open(p);assert im.size==(1280,720)and im.n_frames>1
  trace=load(root/(s['label']+'-trace.json'));assert len(trace['states'])==s['frames']
  if c['mode']=='flow':assert s['stored_final']>s['stored_initial']and s['moving_cargo_samples']>2
  else:assert s['pause_checked']
  media.append(dict(path=p.relative_to(W).as_posix(),bytes=p.stat().st_size,sha256=sha(p),frames=im.n_frames))
  for state in ['marcha','pausa']:
   png=root/(s['label']+'-'+state+'-1920.png');assert Image.open(png).size==(1920,1080)
assert len(media)==48 and len(vis['checks'])==70;png_count=96
limits=['Fixtures importadas y aisladas, con potencia desactivada; no son progreso del jugador. La primera cadena con costes tiene su piloto separado.','Cuatro orientaciones de Mk.2/Mk.3: tránsito de día/noche/vista nocturna opuesta; bloqueo y competencia sólo de día. Extractor/horno/Mk.1 nuevos clips al este; otras orientaciones conservan alcance r5/r6.','Vídeos nativos Linux/Mesa; no validación física Windows/GPU/DPI ni ejecución WebGL.','PNG1920×1080 y GIF1280×720 de píxeles originales. Intervalos reales cuantizados a 10 ms y último fotograma de 200 ms; sin interpolación.','Pausa comprobada semánticamente; el estado QA precede la captura de pantalla, sin sincronía exacta garantizada.','Prismas de garganta y 16 fases por orientación, no certificación continua de todo interior/carga/sombra. Los candidatos previos son AABB conservadoras, no penetraciones exactas.','Medición r6→r7 en marcha sobre Mesa llvmpipe: no recupera la referencia anterior a la caída histórica −6.54 %, que sigue abierta.','Un microperfil CPU opt-in ignorado por plataforma en la suite estándar. No tiempos de GPU ni hardware físico.','Candidata experimental: no Alpha14 ni sustitución de Alpha13. Lanzador aislado obligatorio para proteger guardados personales.']
state=dict(revision='flujo4-r7',experimental=True,production_geometry_changed=True,simulation_changed=False,binary_sha256=hashes,baseline_r6_sha256=baseline,checks=checks,assembly_before=audit0,assembly_after=audit,egl_renders=60,native=vis,benchmark=bm,original_png=png_count,original_gif=len(media),limits=limits,drive_folder=FOLDER,execution_note='Consolidated final gate plus native matrix and benchmark executed separately; archived failed/intermediate attempts excluded from final passes. Matrix groups resumed and consolidated; Mk.3 reverse-night stages retaken from fresh fixtures with corrected framing.')
# Read only harmless literal presentation constants from r6, never execute its packager.
constants={}
for node in ast.parse((R/'scripts/package_transport_r6.py').read_text()).body:
 if isinstance(node,ast.Assign)and len(node.targets)==1 and isinstance(node.targets[0],ast.Name)and node.targets[0].id in ['css','script']:constants[node.targets[0].id]=ast.literal_eval(node.value)
css=constants['css'];script=constants['script'].replace('autofact-r6','autofact-r7')
css+=' figure.gif img{max-width:1280px;margin:auto} nav{display:flex;gap:12px;flex-wrap:wrap} .ok{color:#8fe0b5} .pending{color:#ffd078}'
labels={'miner':'Extractor','smelter':'Horno','assembler':'Ensambladora'};modes={'flow':'tránsito','blocked':'bloqueo','competition':'competencia'}
figure_cache={}
def figure(p,caption):
 key=str(p)
 if key not in figure_cache:
  im=Image.open(p)
  if p.suffix=='.gif':raw=p.read_bytes();mime='image/gif'
  else:
   buf=io.BytesIO();im.convert('RGB').save(buf,format='JPEG',quality=92,subsampling=0);raw=buf.getvalue();mime='image/jpeg'
  figure_cache[key]=(im.size,'data:'+mime+';base64,'+base64.b64encode(raw).decode())
 (width,height),data=figure_cache[key]
 return f'<figure class="{"gif"if p.suffix==".gif"else"still"}"><img loading="lazy" width="{width}" height="{height}" alt="{esc(caption)}" src="{data}"><figcaption>{esc(caption)}</figcaption><button type="button" onclick="showNative(this)">Ver al 100 %</button><button type="button" onclick="downloadNative(this)">Descargar imagen</button></figure>'
def head(title):return '<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Autofact r7 · '+esc(title)+'</title><style>'+css+'</style></head><body><main>'
def foot():return '</main><dialog id="native"><button type="button" onclick="document.getElementById(\'native\').close()">Cerrar</button><span id="native-label"></span><div class="native-scroll"><img id="native-image" alt=""></div></dialog><script>'+script+'</script></body></html>'
def case(c,selected=None,opened=False):
 label=labels[c['kind']]+(' Mk.'+str(c['tier'])if c['kind']=='assembler'else'')+' · '+({'W':'O'}.get(c['direction'],c['direction']))+' · '+modes[c['mode']]
 doc='<details class="case"'+(' open'if opened else'')+'><summary>'+esc(label)+'</summary>'
 if c['mode']!='flow':doc+='<p>Existencias finitas conservadas. '+('Cinta ocupada y cuatro unidades de salida sin consumirse.'if c['mode']=='blocked'else'Ambas entradas observadas; dos productores agotados, ocho unidades en silo. No implica reparto equitativo.')+'</p>'
 for s in c['stages']:
  if selected and s['label']not in selected:continue
  root=W/'matriz'/c['case'];label2=label+' · '+s['label']
  doc+=f'<h3>{esc(s["label"])}</h3><p>{s["frames"]} muestras reales · {s["duration_ms"]/1000:.2f} s de reproducción · silo {s["stored_initial"]}→{s["stored_final"]} · {s["moving_cargo_samples"]} observaciones de carga en marcha.</p>'
  doc+=figure(root/(s['label']+'-real-1280.gif'),label2+' · grabación real completa, recorte nativo 1280×720; sin interpolación.')
  doc+=figure(root/(s['label']+'-marcha-1920.png'),label2+' · framebuffer nativo 1920×1080 en marcha, sin ampliar.')
  doc+=figure(root/(s['label']+'-pausa-1920.png'),label2+' · framebuffer nativo 1920×1080 al pausar al final del clip. No sustituye al vídeo nocturno en marcha.')
 return doc+'</details>'
media_counts={}
def save_report(name,doc):
 assert '<pre'not in doc and '```'not in doc
 b=doc.encode();assert len(b)<99_000_000,(name,len(b));(O/name).write_bytes(b)
 media_counts[name]=dict(bytes=len(b),gifs=doc.count('src="data:image/gif'),stills=doc.count('src="data:image/jpeg'))
common='<p class="note">PNG originales 1920×1080 en evidencia. En HTML: mismos píxeles, JPEG calidad 92; GIFs completos byte a byte. Las vistas opuestas de Mk.3 proceden de retomas independientes desde fixture nueva, no de continuidad con el clip anterior. El recorte del GIF puede cortar partes del edificio o HUD: revisar PNG para estructura completa. Las mediciones semánticas no certifican ausencia universal de clipping. Navegador: abrir imagen al 100 % y desplazarse.</p>'
for title,name,predicate in [('Extractor, horno y Mk.1','Reporte_R7_Base.html',lambda c:c['tier']==1),('Ensambladora Mk.2 · cuatro orientaciones','Reporte_R7_Mk2.html',lambda c:c['tier']==2),('Ensambladora Mk.3 · cuatro orientaciones','Reporte_R7_Mk3.html',lambda c:c['tier']==3)]:
 doc=head(title)+'<header><p class="badge">AUTOFACT R7 · ANEXO VISUAL COMPLETO · EXPERIMENTAL</p><h1>'+title+'</h1><p>Tránsito de día, noche en marcha y vista nocturna opuesta; bloqueo y competencia de día en los tiers grandes. Pruebas aisladas Linux/Mesa, no hardware Windows.</p></header>'+common
 for c in vis['cases']:
  if predicate(c):doc+=case(c,opened=False)
 save_report(name,doc+foot())
a=bm['medians_observed_fps']['before'];b=bm['medians_observed_fps']['after'];delta=bm['relative_median_percent']
doc=head('Accesorios y noche')+'<header><p class="badge">AUTOFACT · CANDIDATA R7 · EXPERIMENTAL</p><h1>Maquinaria ensamblada.<br>Carga en marcha, también de noche.</h1><p>Barrena, crisol y ventilador corregidos; vídeos nuevos de Mk.2/Mk.3 en cuatro orientaciones. Estilo industrial pesado, sin edificios nuevos ni cambios de simulación. Alpha13 y partidas personales intactas.</p><div class="facts"><div class="fact"><strong>320 poses</strong>0 candidatos de solapamiento en gargantas</div><div class="fact"><strong>27 casos nativos</strong>48 GIFs + 96 PNG en anexos completos</div><div class="fact"><strong>268 / 271</strong>tests Linux / Windows bajo Wine</div></div><p><a href="#visuales">Ver capturas y GIFs</a> · <a href="#limites">Límites y pendiente</a> · <a href="#archivo-historico'+FOLDER+'">Anexos, candidata y evidencia en Drive</a></p></header>'
doc+='<section><h2>Qué cambió</h2><table><tr><th>Accesorio</th><th>Corrección</th><th>Motivo</th></tr><tr><td>Barrena</td><td>Hélice más estrecha; se mantiene giro y pieza completa.</td><td>Separar su envolvente de la garganta de carga.</td></tr><tr><td>Crisol</td><td>Bandas luminosas inferiores elevadas.</td><td>Evitar bandas sólidas atravesando el paso a altura de cinta.</td></tr><tr><td>Ventilador</td><td>Rotor completo elevado y apartado, con soporte de latón dentro de la huella.</td><td>Retirar las aspas del paso sin esconder ni reducir el ventilador.</td></tr><tr><td>Soldador y otras piezas</td><td>Incluidos en el test ensamblado; sin cambios al no detectarse candidatos.</td><td>No modificar lo que no demuestra una interferencia.</td></tr></table><p>Auditoría antes: 2788 candidatos conservadores de AABB (barrena 360, crisol 1280, ventilador 1148). Después: cero en las 320 poses muestreadas. Se aplican las transformaciones reales de cada instancia, no sólo la malla del cuerpo principal. Las AABB previas no son 2788 penetraciones exactas.</p><p class="note">La comprobación es de prismas de garganta, no de todo el volumen interior ni de todas las fases continuas. Se conserva esa limitación: no se vende como certificación universal de accesorios, cargas o sombras.</p></section>'
doc+='<section><h2>Matriz y grabaciones completas</h2><p>Este reporte principal selecciona evidencia grande de las correcciones y tránsito nocturno en las ocho combinaciones de tier grande/orientación. Los anexos autocontenidos contienen los 27 casos, 48 GIFs completos y 96 capturas, sin reducir resolución:</p><ul><li><code>Reporte_R7_Base.html</code> — extractor, horno y Mk.1: 8 GIFs / 16 capturas.</li><li><code>Reporte_R7_Mk2.html</code> — E/S/O/N, tránsito/bloqueo/competencia: 20 GIFs / 40 capturas.</li><li><code>Reporte_R7_Mk3.html</code> — E/S/O/N, tránsito/bloqueo/competencia: 20 GIFs / 40 capturas.</li></ul><p>Descargar esos HTML desde <a href="#archivo-historico'+FOLDER+'">la carpeta r7</a> y abrirlos en navegador; las imágenes y GIFs van embebidos, no necesitan red.</p>'+common+'</section><section id="visuales"><h2>Capturas y GIFs de lo agregado</h2><p>Los clips nocturnos muestran entregas y carga realmente en marcha. Pausar y reanudar se comprueba en los clips principales; las vistas opuestas nocturnas son movimiento continuo sin pausa intermedia. Las cuatro vistas opuestas de Mk.3 se retomaron desde fixture nueva con mejor encuadre: no son continuación del mismo tramo anterior.</p></section>'
for c in vis['cases']:
 if c['tier']==1:doc+=case(c,selected=['dia','noche','noche-entrada'],opened=c['kind']=='smelter')
 elif c['mode']=='flow':doc+=case(c,selected=['noche'],opened=False)
 elif c['direction']=='E':doc+=case(c,selected=['dia'],opened=False)
doc+='<section><h2>Regresiones sobre binarios finales</h2><table>'+''.join('<tr><th>'+esc(k)+'</th><td>'+str(v)+'</td></tr>'for k,v in checks.items())+'</table><p>EGL: 60 renders GL reales; instancias de carga equivalentes entre marcha/pausa/reanudación, World intacto y error GL cero. Wasm: compila, no equivale a WebGL probado en navegador.</p><p>Las pruebas de primera cadena con costes se repiten por separado de las fixtures visuales. Linux y Windows bajo Wine usan sus binarios exactos; Wine no sustituye una GPU/Windows físicos.</p><p>Se conservan intentos fallidos: importación inicial del test sin constante matemática, y soporte de ventilador demasiado externo detectado por test de huella. También un piloto con competencia mal encuadrada; no cuenta como evidencia final.</p></section>'
doc+=f'<section><h2>Comparación orientativa en marcha</h2><table><tr><th>r6 exacta</th><th>r7</th><th>Medianas</th></tr><tr><td>{a:.4f} FPS</td><td>{b:.4f} FPS</td><td>{delta:+.2f} %</td></tr></table><p>Seis ejecuciones alternadas, 3 s de calentamiento y 30 s medidos, misma cámara/viewport/entidades. Mesa llvmpipe por software; sin compiladores ni pilotos simultáneos. No hay prueba de significación estadística ni tiempos de GPU.</p><p class="note">Esto compara r6→r7, no la referencia anterior a la caída histórica −6.54 %. Esa deuda sigue abierta; no se afirma recuperación ni se promueve a estable por este número.</p></section>'
doc+='<section id="limites"><h2>Qué sigue pendiente</h2><ul>'+''.join('<li>'+esc(v)+'</li>'for v in limits)+'</ul></section><section><h2>Candidata aislada y fuentes</h2><p>Paquete Windows r7 nuevo en <a href="#archivo-historico'+FOLDER+'">Drive</a>. Extraer en carpeta NUEVA y ejecutar <code>Iniciar-candidata.cmd</code>; guarda en <code>partidas-candidata</code>. No abrir el EXE directo sobre tu única partida ni sustituir Alpha13.</p>'+''.join('<p>'+esc(k)+': <code>'+v+'</code></p>'for k,v in hashes.items())+'<p>Fuentes, originales, logs, fixtures, trazas, balance final y benchmark archivados. Las partes de evidencia se concatenan en orden antes de abrir el ZIP; no son ZIPs independientes. Ver PAQUETES_R7.json para SHA256.</p></section>'
save_report('Reporte_Autofact_R7.html',doc+foot());state['report_media']=media_counts
(O/'ESTADO_R7.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
summary='''# Autofact r7 — experimental, no Alpha14

Barrena más estrecha, bandas del crisol elevadas y ventilador completo elevado/apartado con soporte dentro de la huella. Sin cambios de simulación, recetas, prioridades o guardado. 320 poses muestreadas de piezas ensambladas: cero candidatos conservadores en prismas de garganta, no certificación universal de interiores o sombras.

27 casos Linux/Mesa; 48 GIFs originales 1280×720 y 96 PNG1920×1080. Tres anexos HTML autocontenidos completos, más reporte principal con selección grande. Nocturnos con transporte real y entregas, no sólo cintas vacías en pausa. Mk.2/Mk.3 E/S/O/N: tránsito día/noche/vista opuesta, bloqueo y competencia de día. Fixtures aisladas sin potencia; costes/progresión se comprueban por separado.

268 tests Linux / 271 Windows bajo Wine, Wasm compila y EGL60. No certifica GPU/Windows/DPI físico ni WebGL real. Comparación r6→r7 en marcha orientativa: no cierra caída histórica −6.54 %. Consultar ESTADO_R7.json y HTML para resultados/alcance.

Extraer candidata en carpeta NUEVA y ejecutar Iniciar-candidata.cmd para usar partidas-candidata. Alpha13 y partidas personales intactas. EXE directo no garantiza aislamiento. Los reportes se descargan por separado desde la misma carpeta Drive.

Evidencia: concatenar .part01+.part02+... en orden, verificar SHA256 en PAQUETES_R7.json, abrir ZIP resultante. Fuentes/Windows/reportes son archivos independientes. Recibos se publican por separado tras comparar con get_file para evitar autorreferencia.
'''
(O/'LEEME_R7.md').write_text(summary)
def archive(p,pairs):
 with zipfile.ZipFile(p,'w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
  for name,value in pairs:
   if isinstance(value,Path):z.write(value,name)
   else:z.writestr(name,value)
 with zipfile.ZipFile(p)as z:assert z.testzip()is None
 return digest(p)
launcher='@echo off\r\nsetlocal\r\ncd /d "%~dp0"\r\nset "AUTOFACT_DATA_DIR=%~dp0partidas-candidata"\r\n"%~dp0Autofact-experimental.exe" %*\r\n'
records=[]
records.append(archive(O/'autofact-candidata-flujo4-r7-windows-x86_64.zip',[('Autofact-experimental.exe',bins['wine']),('Iniciar-candidata.cmd',launcher.encode()),('LEEME_R7.md',summary.encode()),('ESTADO_R7.json',O/'ESTADO_R7.json')]+[('licencias/'+p.relative_to(R).as_posix(),p)for p in R.rglob('*LICENSE*')if p.is_file()and 'target'not in p.parts]))
records.append(archive(O/'autofact-flujo4-r7-fuentes.zip',[('autofact/'+p.relative_to(R).as_posix(),p)for p in sorted(R.rglob('*'))if p.is_file()and not any(v in p.relative_to(R).parts for v in ['target','.git','__pycache__'])]))
evidence=O/'autofact-flujo4-r7-evidencia.zip';whole=archive(evidence,[(p.relative_to(W).as_posix(),p)for p in sorted(W.rglob('*'))if p.is_file()]+[('binarios/autofact-linux-r7',bins['linux']),('binarios/autofact-windows-r7.exe',bins['wine'])])
if evidence.stat().st_size>80_000_000:
 with evidence.open('rb')as f:
  i=1
  while chunk:=f.read(80_000_000):
   p=O/(evidence.name+f'.part{i:02}');p.write_bytes(chunk);records.append(digest(p));i+=1
 h=hashlib.sha256()
 for v in records:
  if '.part'in v['name']:h.update((O/v['name']).read_bytes())
 assert h.hexdigest()==whole['sha256']
else:records.append(whole)
records.extend(digest(O/n)for n in [*media_counts,'ESTADO_R7.json','LEEME_R7.md'])
assert all(v['bytes']<100_000_000 for v in records)
manifest=dict(upload_files=records,evidence_reconstructed=whole,report_media=media_counts,original_media=media,verification='Pending remote upload and independent metadata comparison')
(O/'PAQUETES_R7.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n');print(json.dumps({k:v for k,v in manifest.items()if k!='original_media'},ensure_ascii=False,indent=2))
