#!/usr/bin/env python3
"""Generate exact-bin r4 packages. Upload/independent receipts required before cleanup."""
from pathlib import Path
import base64,hashlib,html,io,json,re,sys,zipfile
from PIL import Image
R=Path(__file__).resolve().parents[1];W=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();O.mkdir(parents=True,exist_ok=True);assert not any(O.iterdir())
assert not(R/'crates/autofact-render/verification').exists()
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
ref='bf962de88b15ff06d6b43860bba5fa76413dce58031107cc6044468d63f5f6b3';assert sha(W/'autofact-r3')==ref
assert sha(R/'crates/autofact-core/tests/support/systems_r3.rs')=='e9cf3a77e49dd5ce1065fa909b8553de74fe52ab306d6499052d2a6cea30c59b'
for plat in bins:
 text=(W/f'tests-{plat}.log').read_text();assert 'test result: FAILED'not in text
 checks['rust-'+plat]=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',text)))
 assert checks['rust-'+plat]==(262 if plat=='linux'else 265)
 for group in ['pausa','estados','partida']:
  d=load(W/f'{group}-{plat}'/'resultados.json');assert d['passed']and d['binary_sha256']==hashes[plat];checks[f'{group}-{plat}']=len(d['checks'])
p0=load(W/'perfil-antes/resultados.json');p1=load(W/'perfil-final/resultados.json');bm=load(W/'benchmark-final/resultados.json');assert p0['binary_sha256']==ref;assert p1['binary_sha256']==hashes['linux'];assert all(r['binary_sha256']==(hashes['linux']if r['build']=='after'else ref)for r in bm['runs'])
assert '60 real GL renders, 20 recorded frames'in(W/'portales-gl.log').read_text()
a=bm['medians_observed_fps']['before'];b=bm['medians_observed_fps']['after'];delta=bm['relative_median_percent']
limits=['La caída histórica −6.54 % sigue abierta: se compara con r3, no con la referencia anterior a flujo4.','Seis ventanas de 30 s sobre Mesa llvmpipe no prueban significación estadística ni rendimiento sobre GPU física.','glFinish mide pared CPU+GL serializada, altera el solapamiento y no usa timestamps GPU.','El registro sólo cubre entregas directas de extractor, horno y ensambladoras a cintas. Brazos, splitters, subterráneas, camiones y depósitos no quedan certificados por él.','Se identifica el ganador de la contienda; NO se cambia ni garantiza equidad de la prioridad actual.','Las cuatro orientaciones y tres tamaños de ensambladora se cubren en pruebas de transferencia, no como certificación de holgura de todas las carcasas. Las entradas del horno y conexiones físicas de otras máquinas siguen pendientes.','La comparación tick a tick verifica estado serializado contra los sistemas originales de r3 en tres escenarios de 400 ticks; no es una demostración formal de toda simulación posible.','No hay identidad por objeto. Retirar y reponer el mismo tipo/progreso entre frames puede ser indistinguible.','EGL y pausa usan fixtures; la partida nueva se juega con costes hasta primera cadena y expansión, no hasta toda la progresión.','Wine/Mesa no sustituye Windows/GPU/DPI físico; WebGL no fue revalidado. Candidata experimental, no alpha14; alpha13 y saves del jugador no se modifican.']
state=dict(stage='flujo4-r4 experimental; NO alpha14',binary_sha256=hashes,reference_r3_sha256=ref,checks=checks,benchmark=bm,profiles={'before':p0,'after':p1},limits=limits,code_sha256={p.relative_to(R).as_posix():sha(p)for p in sorted((R/'crates').rglob('*'))if p.is_file()and p.suffix in['.rs','.glsl','.toml']})
(O/'ESTADO_R4.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
summary=f'''# Autofact · flujo4-r4 · experimental

Registro efímero de entregas exitosas de extractor/horno/ensambladora a cinta. La animación elige la boca que realmente entregó, aunque dos productores compartan destino. No se infiere el ganador por disponibilidad ni topología. El registro pertenece a Session, se limpia por tick y no se guarda en World/save. Core sí recibe instrumentación; orden, recetas y reglas preservados y contrastados con fuente original r3.

Rust Linux/Wine: {checks}. Referencia congelada de sistemas r3; 3 escenarios × 400 ticks comparados en cada plataforma: estado serializado original vs paso normal vs paso observado. Contiendas, bloqueo, deshabilitación y conservación. Cuatro direcciones, extractor/horno/ensambladoras de 3 tiers en pruebas de animación. EGL: 60 renders, 20 capturas, 5 fases × 4 escenarios, incluidas dos máquinas competidoras y ambos ganadores, igualdad de buffers al pausar/reanudar. Piloto nativo con segundo productor compartiendo cinta, 5 ciclos de pausa por plataforma.

FPS mediana r3 {a:.4f} → r4 {b:.4f}, {delta:+.2f} %. Seis ventanas alternadas de 30 s, software Mesa. No cierra la caída histórica −6.54 %, no prueba significación estadística.

Extraer ZIP en carpeta NUEVA y ejecutar Iniciar-candidata.cmd → partidas-candidata junto al EXE. No usar EXE directamente ni sobrescribir saves personales. Alpha13 intacta, NO estable.

Pendiente: entradas físicas del horno/conexiones de otras máquinas, validación física Windows/GPU, referencia histórica. Ver HTML y ESTADO_R4.json para límites completos.
'''
(O/'LEEME_R4.md').write_text(summary)
css='body{margin:0;background:#11171b;color:#e7e9e5;font:16px system-ui;line-height:1.6}main{max-width:1120px;margin:auto;padding:32px}header,section{padding:24px;background:#192127;border:1px solid #46515a;margin:20px 0}h1,h2{color:#e6af65}small,figcaption{color:#b2c5cc}table{width:100%;border-collapse:collapse}td,th{text-align:left;padding:9px;border-bottom:1px solid #46515a}img{max-width:100%;height:auto}.warn{border-left:5px solid #e6af65;padding:12px}code{overflow-wrap:anywhere}'
doc='<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Autofact r4 · origen real de cada entrega</title><style>'+css+'</style></head><body><main><header><small>AUTOFACT / REVISIÓN R4 / CANDIDATA AISLADA</small><h1>Una cinta compartida, una entrega real</h1><p class="warn">Experimental, no alpha14. Alpha13 y guardados del jugador intactos. La caída histórica −6,54 % sigue abierta.</p></header>'
doc+='<section><h2>Qué cambia</h2><p>Cuando dos productores compiten por una cinta, se anima la carga desde la boca de quien realmente consiguió entregarla. El núcleo emite un hecho efímero después de aceptar el objeto, con entidad origen/destino, celda, dirección y tipo. Session reutiliza el vector por tick. No se guarda ni se usa para decidir producción.</p><p>Se valida identidad generacional y puerto real. Un intento bloqueado no produce evento; en el camino observado, ausencia de evento nunca se convierte en salida de máquina por conjetura. La pausa conserva la fase de r3. El modo antiguo conservador queda disponible para llamadas sin registro.</p><p><strong>Sí se instrumenta core.</strong> No se cambian orden de sistemas, recetas, economía, prioridades, esquema de guardado ni edificios. No se remodelan otras carcasas ni HUD en esta revisión.</p></section>'
doc+='<section><h2>Comprobación de neutralidad y contiendas</h2><p>Se conserva como fuente de pruebas el archivo original de sistemas r3, anterior a la edición. En cada plataforma se contrastan tres mundos durante 400 ticks: demo, starter y una fábrica con contiendas, hornos, ensambladoras de tres tamaños, brazo, inventarios, giro y apagado/encendido. En cada tick se exige igualdad del estado serializado entre original r3, paso normal y paso observado.</p><p>Se prueba el ganador real con orden de creación invertido, primer productor deshabilitado, cinta llena sin evento, conservación de mineral y salidas múltiples sin doble aceptación. La animación se comprueba en cuatro orientaciones para extractor, horno y tres tiers de ensambladora.</p><table>'+''.join('<tr><th>'+html.escape(k)+'</th><td>'+str(v)+'</td></tr>'for k,v in checks.items())+'</table><p>EGL: 60 renders, 20 capturas, cinco fases en cuatro escenarios: entrada, salida y dos hornos competidores con ganador este/sur. Buffers de carga idénticos en marcha/pausa/reanudación, World intacto y error GL cero. No certifica todas las sombras ni carcasas.</p></section>'
doc+=f'<section><h2>Rendimiento en movimiento</h2><p>Referencia r3 recompilada antes de editar; SHA exacto coincide con el binario r3 entregado. Seis ventanas alternadas de 30 s, 3 s de calentamiento, misma cámara, viewport y entidades, sin compilar ni otros pilotos en paralelo.</p><table><tr><th>r3</th><th>r4</th><th>Diferencia de medianas</th></tr><tr><td>{a:.4f} FPS</td><td>{b:.4f} FPS</td><td>{delta:+.2f} %</td></tr></table><p>Medida orientativa sobre render por software. No constituye prueba de significación estadística, ausencia de regresión universal ni cierre de la caída histórica.</p></section>'
doc+='<section><h2>Perfil de etapas</h2><p>Mediana / p95 en ms. glFinish en cada frontera mide pared CPU+finalización GL, cambia solapamiento, no es tiempo puro de GPU. Submit puede incluir esperas de pases anteriores.</p><table><tr><th>Etapa</th><th>r3 serializado</th><th>r4 serializado</th><th>r4 submit</th></tr>'
for stage in p0['modes']['serialized_finish']['stages_ms']:
 doc+='<tr><td>'+html.escape(stage)+'</td>'
 for p,mode in[(p0,'serialized_finish'),(p1,'serialized_finish'),(p1,'cpu_submit')]:
  v=p['modes'][mode]['stages_ms'][stage];doc+=f"<td>{v['median']:.3f} / {v['p95']:.3f}</td>"
 doc+='</tr>'
doc+='</table></section><section><h2>Capturas auténticas</h2>'
def figure(p,caption):
 assert p.exists(),p
 im=Image.open(p).convert('RGB');im.thumbnail((1120,840));f=io.BytesIO();im.save(f,'JPEG',quality=85)
 return '<figure><img alt="'+html.escape(caption,quote=True)+'" src="data:image/jpeg;base64,'+base64.b64encode(f.getvalue()).decode()+'"><figcaption>'+html.escape(caption)+'</figcaption></figure>'
for name,caption in [('portales-gl/competencia-este-4.ppm','Fixture EGL real: dos hornos compiten por una cinta; entrega desde este, fase 1.0.'),('portales-gl/competencia-sur-4.ppm','Mismo destino; primer horno deshabilitado, entrega desde sur, fase 1.0. Identificación correcta no certifica holgura de todas las carcasas.'),('pausa-linux/pausa-nativa.png','Piloto nativo con segundo productor compartiendo cinta: pausa con teclado.'),('partida-wine/04-ampliacion.png','Partida nueva con costes y expansión bajo Wine; no es Windows/GPU físico.')]:doc+=figure(W/name,caption)
doc+='</section><section><h2>Límites y siguiente trabajo</h2><ul>'+''.join('<li>'+html.escape(v)+'</li>'for v in limits)+'</ul></section><section><h2>Instalación aislada</h2><p>Extraer en carpeta NUEVA. Ejecutar <code>Iniciar-candidata.cmd</code>, no directamente el EXE. Usa <code>partidas-candidata</code> junto al ejecutable. No copiar ni sobrescribir el único save personal.</p><h3>Binarios exactos</h3>'+''.join('<p>'+k+': <code>'+v+'</code></p>'for k,v in hashes.items())+'</section></main></body></html>'
from report_visuals_r4 import gallery
doc=doc.replace('</header>','</header>'+gallery(W),1)
assert doc.count('data:image/gif;')==3
assert '<pre>'not in doc and '```'not in doc
(O/'Reporte_Autofact_R4.html').write_text(doc)
launcher='@echo off\r\nsetlocal\r\ncd /d "%~dp0"\r\nset "AUTOFACT_DATA_DIR=%~dp0partidas-candidata"\r\n"%~dp0Autofact-experimental.exe" %*\r\n'
files={'Autofact-experimental.exe':bins['wine'].read_bytes(),'Iniciar-candidata.cmd':launcher.encode(),'LEEME_R4.md':summary.encode(),'Reporte_Autofact_R4.html':doc.encode(),'ESTADO_R4.json':(O/'ESTADO_R4.json').read_bytes()}
for p in R.rglob('*LICENSE*'):
 if p.is_file()and'target'not in p.parts:files['licencias/'+p.relative_to(R).as_posix()]=p.read_bytes()
records=[archive(O/'autofact-candidata-flujo4-r4-windows-x86_64.zip',files)]
records.append(archive(O/'autofact-flujo4-r4-fuentes.zip',{'autofact/'+p.relative_to(R).as_posix():p.read_bytes()for p in sorted(R.rglob('*'))if p.is_file()and not any(x in p.relative_to(R).parts for x in['target','.git','__pycache__'])}))
evidence={p.relative_to(W).as_posix():p.read_bytes()for p in sorted(W.rglob('*'))if p.is_file()};evidence['binarios/autofact-linux']=bins['linux'].read_bytes();evidence['binarios/autofact-windows.exe']=bins['wine'].read_bytes();ep=O/'autofact-flujo4-r4-evidencia.zip';ev=archive(ep,evidence)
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
records.extend(rec(O/n)for n in['Reporte_Autofact_R4.html','ESTADO_R4.json'])
(O/'PAQUETES_R4.json').write_text(json.dumps(dict(upload_files=records,whole_evidence_archive=ev),ensure_ascii=False,indent=2)+'\n');print(json.dumps(records,indent=2))
