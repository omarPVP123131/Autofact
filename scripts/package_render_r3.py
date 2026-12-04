#!/usr/bin/env python3
"""Require exact-bin r3 evidence, then generate semantic HTML and upload staging.
No upload or cleanup. Independent remote receipts are required before deletion.
"""
from pathlib import Path
import base64,hashlib,html,io,json,re,sys,zipfile
from PIL import Image
R=Path(__file__).resolve().parents[1];W=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();O.mkdir(parents=True,exist_ok=True);assert not any(O.iterdir());assert not(R/'crates/autofact-render/verification').exists()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def load(p):return json.loads(p.read_text())
def rec(p):return dict(name=p.name,bytes=p.stat().st_size,md5=hashlib.md5(p.read_bytes()).hexdigest(),sha256=sha(p))
def archive(p,files):
 files['SHA256SUMS.txt']=''.join(hashlib.sha256(v).hexdigest()+'  '+n+'\n'for n,v in sorted(files.items())).encode()
 with zipfile.ZipFile(p,'w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
  for n,v in sorted(files.items()):z.writestr(n,v)
 with zipfile.ZipFile(p)as z:
  assert z.testzip()is None
  for line in z.read('SHA256SUMS.txt').decode().splitlines():
   h,n=line.split('  ',1);assert hashlib.sha256(z.read(n)).hexdigest()==h
 return rec(p)
bins={'linux':R/'target/release/autofact','wine':R/'target/x86_64-pc-windows-gnu/release/autofact.exe'};hashes={k:sha(p)for k,p in bins.items()};checks={}
for plat in bins:
 text=(W/f'tests-{plat}.log').read_text();assert 'test result: FAILED'not in text
 checks['rust-'+plat]=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',text)))
 for group in ['pausa','estados','partida']:
  d=load(W/f'{group}-{plat}'/'resultados.json');assert d['passed']and d['binary_sha256']==hashes[plat];checks[f'{group}-{plat}']=len(d['checks'])
p0=load(W/'perfil-antes/resultados.json');p1=load(W/'perfil-final/resultados.json');bm=load(W/'benchmark-final/resultados.json');assert p0['binary_sha256']==sha(W/'autofact-r2');assert p1['binary_sha256']==hashes['linux'];assert all(r['binary_sha256']==(hashes['linux']if r['build']=='after'else sha(W/'autofact-r2'))for r in bm['runs']);assert 'moving/paused/resumed cargo instance buffers identical'in(W/'portales-gl.log').read_text()
limits=['La regresión histórica −6.54 % sigue abierta: esta comparación usa r2, no la referencia pre-flujo4.','Seis ventanas de 30 s y Mesa llvmpipe no prueban significación estadística ni rendimiento en GPU física.','glFinish mide pared serializada CPU+GL y cambia el solapamiento; no son timestamps de GPU.','Continuidad de pausa demostrada para la carga de cintas/portales cubiertos; no todos los VFX, brazos, camiones o transportes.','Dos productores reales hacia una cinta siguen siendo ambiguos. Brazos, splitters y subterráneas conservan fallback; no se certifica toda la logística.','La holgura geométrica cubre sólo las dos bocas frontales del horno en el prisma probado, no el interior, otras caras o máquinas ni toda trayectoria curva.','Editar inventario invalida historia al cambiar tipo/progreso/rotación; retirar y reponer exactamente el mismo estado entre frames no es distinguible sin ID por ítem.','Fixtures EGL/pausa no son progreso del jugador. La partida nueva sí se construye con costes, sin regalos, hasta primera cadena y ampliación; no certifica toda la progresión ni diversión.','Wine/Mesa no equivale a Windows/GPU/DPI físico. No promovida a estable; alpha13 y saves personales intactos.']
state=dict(stage='flujo4-r3 experimental; NO alpha14',binary_sha256=hashes,reference_r2_sha256=sha(W/'autofact-r2'),checks=checks,benchmark=bm,profiles={'before':p0,'after':p1},limits=limits,code_sha256={p.relative_to(R).as_posix():sha(p)for p in sorted((R/'crates').rglob('*'))if p.is_file()and p.suffix in['.rs','.glsl','.toml']})
(O/'ESTADO_R3.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
a=bm['medians_observed_fps']['before'];b=bm['medians_observed_fps']['after'];delta=bm['relative_median_percent']
summary=f'''# Autofact · flujo4-r3 · experimental

Pausa/reanudación: la carga conserva la misma fase visual. El acumulador se congela, no se sustituye por el tick autoritativo ni se oculta la emisión de máquina. La historia se invalida si cambia inventario/progreso/rotación, evitando carga fantasma.

Alimentadores: cinta vacía/no lista deja de falsear ambigüedad; se distingue una liberación real de cinta de una salida potencial del extractor. Dos máquinas siguen siendo ambiguas. Un brazo vecino hacia el destino impide atribuirle falsamente su carga al extractor.

Horno: sólo las dos salidas frontales del edificio existente reciben marco hueco y canal rebajado. Prueba de prisma de holgura; huella 2x2 conservada. No certifica todas las carcasas ni entradas.

Validación exact-bin: {checks}. Barrido EGL: 30 renders reales, buffers de instancias de carga idénticos al pausar/reanudar en cinco fases y dos sentidos, World intacto y GL error 0. Pausa nativa: cinco ciclos con teclado en cada plataforma, más congelación y producción después. Progreso nuevo hasta primera cadena/ampliación con costes reales.

Comparación en marcha: r2 {a:.4f} FPS → r3 {b:.4f} FPS de mediana ({delta:+.2f}%), seis ventanas alternadas de 30 s. No prueba significación estadística y NO cierra −6.54% histórica. Perfiles crudos incluidos.

Extraer ZIP en carpeta NUEVA y ejecutar Iniciar-candidata.cmd → partidas-candidata junto al EXE. No usar directamente el EXE ni el único save personal. Alpha13 sin cambios. Candidata NO estable.

Límites: ver ESTADO_R3.json y Reporte_Autofact_R3.html. Código y documentación de desarrollo locales; generados en Drive tras verificación independiente y limpieza.
'''
(O/'LEEME_R3.md').write_text(summary)
css='body{margin:0;background:#11171b;color:#e7e9e5;font:16px system-ui;line-height:1.6}main{max-width:1120px;margin:auto;padding:32px}header,section{padding:24px;background:#192127;border:1px solid #46515a;margin:20px 0}h1,h2{color:#e6af65}small,figcaption{color:#b2c5cc}table{width:100%;border-collapse:collapse}td,th{text-align:left;padding:9px;border-bottom:1px solid #46515a}img{max-width:100%;height:auto}.warn{border-left:5px solid #e6af65;padding:12px}code{overflow-wrap:anywhere}'
doc='<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Autofact · r3 pausa y transferencias</title><style>'+css+'</style></head><body><main><header><small>AUTOFACT / REVISIÓN R3 / CANDIDATA AISLADA</small><h1>Pausa continua y salida frontal del horno</h1><p class="warn">Experimental, no alpha14. Alpha13 y guardados del jugador intactos. La regresión histórica −6,54 % sigue abierta.</p></header>'
doc+='<section><h2>Qué cambia</h2><ul><li>La pausa conserva la fase de la carga, incluso durante entrada/salida de máquina; reanudar a tiempo cero no cambia la geometría.</li><li>Editar inventario o rotar invalida la historia obsoleta.</li><li>Se distingue cinta vecina no emisora de una liberación real; dos productores aún ambiguos usan fallback. Un brazo hacia el destino cuenta como origen desconocido.</li><li>Las dos bocas frontales del horno tienen marco hueco y canal bajo la carga; misma huella y estilo industrial pesado.</li></ul><p>No se cambia core, recetas, economía, guardados ni edificios disponibles. No es un rediseño general del HUD.</p></section>'
doc+=f'<section><h2>Comparación en movimiento</h2><p>Referencia r2 recompilada antes de editar. Mismo demo, cámara, viewport y entidades; 3 s de calentamiento y seis ventanas alternadas de 30 s, sin compilar ni ejecutar otros pilotos a la vez.</p><table><tr><th>r2</th><th>r3</th><th>Diferencia de medianas</th></tr><tr><td>{a:.4f} FPS</td><td>{b:.4f} FPS</td><td>{delta:+.2f} %</td></tr></table><p>Dato orientativo, no prueba estadística ni garantía de ausencia de regresiones. No se compara con la referencia anterior a la caída histórica.</p></section>'
doc+='<section><h2>Etapas del render</h2><p>Mediana / p95 en ms. Modo serializado: CPU + finalización GL con glFinish en cada frontera; modifica el solapamiento, no es tiempo puro de GPU. Submit puede atribuir esperas de pases anteriores a la llamada que bloquea.</p><table><tr><th>Etapa</th><th>r2 serializado</th><th>r3 serializado</th><th>r3 submit</th></tr>'
for stage in p0['modes']['serialized_finish']['stages_ms']:
 doc+='<tr><td>'+html.escape(stage)+'</td>'
 for p,mode in[(p0,'serialized_finish'),(p1,'serialized_finish'),(p1,'cpu_submit')]:
  v=p['modes'][mode]['stages_ms'][stage];doc+=f"<td>{v['median']:.3f} / {v['p95']:.3f}</td>"
 doc+='</tr>'
doc+='</table></section><section><h2>Pruebas y evidencia</h2><table>'+''.join('<tr><th>'+html.escape(k)+'</th><td>'+str(v)+'</td></tr>'for k,v in checks.items())+'</table><p>Los pilotos usan los hashes exactos de los binarios empaquetados. Partida nueva: construcción desde cero con costes, primera producción, ampliación, parada manual, reapertura y noche al 100/150 %. La matriz de estados y el test de pausa usan fixtures aislados y no se presentan como progreso.</p><p>EGL: cinco fases por sentido, 30 renders; las instancias de carga coinciden exactamente antes/durante/después de pausar. Las diez imágenes son rasterizaciones de fixture, no vídeo del jugador.</p>'
def figure(p,caption):
 assert p.exists(),p
 im=Image.open(p).convert('RGB');im.thumbnail((1120,840));f=io.BytesIO();im.save(f,'JPEG',quality=85)
 return '<figure><img alt="'+html.escape(caption,quote=True)+'" src="data:image/jpeg;base64,'+base64.b64encode(f.getvalue()).decode()+'"><figcaption>'+html.escape(caption)+'</figcaption></figure>'
for path,caption in[('portales-gl/salida-4.png','Boca frontal del horno, marco hueco y canal rebajado; fixture GL real.'),('pausa-linux/pausa-nativa.png','Pausa con teclado nativo; la fase y carga coinciden con el último frame en marcha publicado.'),('partida-wine/04-ampliacion.png','Windows bajo Wine: fábrica ampliada desde partida nueva con costes reales.'),('estados-linux/02-requisitos-noche.png','Estados visibles de noche. Fixture pausado, no prueba de caudal.')]:doc+=figure(W/path,caption)
doc+='</section><section><h2>Límites pendientes</h2><ul>'+''.join('<li>'+html.escape(v)+'</li>'for v in limits)+'</ul><p>Un primer intento del piloto de pausa observaba sólo uno de cada dos frames y no podía comparar transiciones estrictas. Se añadió QA_EVERY_FRAME sólo para este test; la cadencia normal no cambia. Se conservan intentos y logs, sin contarlos como aprobados.</p></section><section><h2>Instalación aislada</h2><p>Extraer en carpeta NUEVA. Ejecutar <code>Iniciar-candidata.cmd</code>, no directamente el EXE. Usa <code>partidas-candidata</code> junto al ejecutable. No copiar ni sobrescribir el único save personal.</p><h3>Binarios exactos</h3>'+''.join('<p>'+k+': <code>'+v+'</code></p>'for k,v in hashes.items())+'</section></main></body></html>'
(O/'Reporte_Autofact_R3.html').write_text(doc)
launcher='@echo off\r\nsetlocal\r\ncd /d "%~dp0"\r\nset "AUTOFACT_DATA_DIR=%~dp0partidas-candidata"\r\n"%~dp0Autofact-experimental.exe" %*\r\n'
files={'Autofact-experimental.exe':bins['wine'].read_bytes(),'Iniciar-candidata.cmd':launcher.encode(),'LEEME_R3.md':summary.encode(),'Reporte_Autofact_R3.html':doc.encode(),'ESTADO_R3.json':(O/'ESTADO_R3.json').read_bytes()}
for p in R.rglob('*LICENSE*'):
 if p.is_file()and'target'not in p.parts:files['licencias/'+p.relative_to(R).as_posix()]=p.read_bytes()
records=[archive(O/'autofact-candidata-flujo4-r3-windows-x86_64.zip',files)]
records.append(archive(O/'autofact-flujo4-r3-fuentes.zip',{'autofact/'+p.relative_to(R).as_posix():p.read_bytes()for p in sorted(R.rglob('*'))if p.is_file()and not any(x in p.relative_to(R).parts for x in['target','.git','__pycache__'])}))
evidence={p.relative_to(W).as_posix():p.read_bytes()for p in sorted(W.rglob('*'))if p.is_file()};evidence['binarios/autofact-linux']=bins['linux'].read_bytes();evidence['binarios/autofact-windows.exe']=bins['wine'].read_bytes();ep=O/'autofact-flujo4-r3-evidencia.zip';ev=archive(ep,evidence)
if ev['bytes']>90_000_000:
 with ep.open('rb')as f:
  i=1
  while chunk:=f.read(80_000_000):
   p=O/(ep.name+f'.part{i:02d}');p.write_bytes(chunk);records.append(rec(p));i+=1
 h=hashlib.sha256()
 for r in records:
  if '.part'in r['name']:h.update((O/r['name']).read_bytes())
 assert h.hexdigest()==ev['sha256']
else:records.append(ev)
records.extend(rec(O/n)for n in['Reporte_Autofact_R3.html','ESTADO_R3.json'])
(O/'PAQUETES_R3.json').write_text(json.dumps(dict(upload_files=records,whole_evidence_archive=ev),ensure_ascii=False,indent=2)+'\n');print(json.dumps(records,indent=2))
