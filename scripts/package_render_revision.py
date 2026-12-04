#!/usr/bin/env python3
"""Package r2 only after exact-bin native evidence exists. No upload/deletion here."""
from pathlib import Path
import base64,hashlib,html,io,json,re,sys,zipfile
from PIL import Image
R=Path(__file__).resolve().parents[1];assert not(R/'crates/autofact-render/verification').exists(),'Move generated EGL captures into evidence first';W=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();O.mkdir(parents=True,exist_ok=True);assert not any(O.iterdir())
def load(p):return json.loads(p.read_text())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def rec(p):return dict(name=p.name,bytes=p.stat().st_size,sha256=sha(p),md5=hashlib.md5(p.read_bytes()).hexdigest())
def zipout(p,members):
 members['SHA256SUMS.txt']=''.join(hashlib.sha256(v).hexdigest()+'  '+k+'\n'for k,v in sorted(members.items())).encode()
 with zipfile.ZipFile(p,'w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
  for k,v in sorted(members.items()):z.writestr(k,v)
 with zipfile.ZipFile(p)as z:assert z.testzip()is None
 return rec(p)
bins={'linux':R/'target/release/autofact','wine':R/'target/x86_64-pc-windows-gnu/release/autofact.exe'};hashes={k:sha(v)for k,v in bins.items()};checks={}
for plat in bins:
 text=(W/f'tests-{plat}.log').read_text();assert 'test result: FAILED'not in text;checks['rust-'+plat]=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',text)))
 for group in ['estados','partida']:
  d=load(W/f'{group}-{plat}'/'resultados.json');assert d['passed']and d['binary_sha256']==hashes[plat];checks[f'{group}-{plat}']=len(d['checks'])
p0=load(W/'perfil-antes/resultados.json');p1=load(W/'perfil-final/resultados.json');bm=load(W/'benchmark-final/resultados.json');assert p1['binary_sha256']==hashes['linux'];assert p0['binary_sha256']==sha(W/'autofact-antes')
assert all(v['binary_sha256']==hashes['linux' ]if v['build']=='after'else v['binary_sha256']==sha(W/'autofact-antes')for v in bm['runs'])
assert 'PORTAL_GL_SWEEP passed'in(W/'portales-gl.log').read_text()
state=dict(stage='flujo4-r2 experimental; NO alpha14',binary_sha256=hashes,checks=checks,benchmark=bm,profiles={'before':p0,'after':p1},core_changed=False,limits=['Historical -6.54% is OPEN; comparison reference is r1, not pre-flujo4.','Mesa software / Wine; not physical Windows or GPU certification.','glFinish attribution is serialized CPU+GL wall-time, NOT GPU timer queries.','Observed unambiguous miner/smelter/assembler outputs only. Mixed/ambiguous feeders, inserters, splitters, underground belts, trucks and unsupported outputs use fallback; not every logistics handoff is continuous.','Pause snaps presentation to authoritative tick; phase-preserving pause transitions remain open.','Geometric portal clips hide cargo inside a machine but do not add modelled hollow sockets; intersection-free carcass certification remains open.','Portal GL sweep is a deterministic sub-tick fixture, not native gameplay recording.','Measured FPS improvement is not statistically established: six windows and drift; serialized shadow/world costs do not demonstrate a reduction versus baseline.','Fresh progression covers first chain/expansion, not complete research or fun certification.'],code_sha256={p.relative_to(R).as_posix():sha(p)for p in sorted((R/'crates').rglob('*'))if p.is_file()and p.suffix in['.rs','.glsl','.toml']})
(O/'ESTADO_R2.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
summary=f'''# Autofact · flujo4-r2 · EXPERIMENTAL

Perfil en marcha: 11 etapas, CPU submit y atribución serializada glFinish; el segundo no son timestamps de GPU. Mundo y sombras dominan en Mesa. Se reemplazan diferencias finitas de ruido por gradientes analíticos; PCF se omite sin iluminación solar directa y se descartan luces fuera de radio antes de sqrt. Recorte geométrico nativo gl_ClipDistance antes de rasterizar; WebGL2 mantiene fallback fragmentario no certificado. No se reduce resolución, geometría ni cantidad de luces.

Medianas FPS en seis ventanas alternadas de 30 s: {bm['medians_observed_fps']['before']:.4f} → {bm['medians_observed_fps']['after']:.4f} ({bm['relative_median_percent']:+.2f}%). Comparación contra r1; NO cierra la regresión histórica −6.54%. Sin prueba de significación estadística.

Transferencias observadas de extractor/horno/ensambladora hacia cinta: aparición progresiva por plano de salida. Cinta a receptor: la cola entra y se recorta en ambos pases, mundo y sombras. Pruebas en cuatro orientaciones y bloqueo. No cambia simulación, recetas, economía o guardado. No es solución universal: mezclas ambiguas, pausa y otros transportes tienen límites, documentados en ESTADO_R2.json.

HUD: estado del inspector con mismos colores de las balizas; pausa global explícita, separada de apagado manual. Continúan materiales gastados, metal pesado, juntas y luz nocturna industrial. No es un rediseño completo.

Pruebas: {checks}. Linux y Windows/Wine sobre hashes exactos; partida desde cero hasta primera cadena y ampliación, sin regalos ni sandbox. Portal GL: diez rasterizaciones reales de fixture con cinco fases por sentido. Evidencia separada.

Extraer en carpeta NUEVA y usar Iniciar-candidata.cmd, que fija partidas-candidata local. No ejecutar directamente el EXE ni reutilizar el único guardado del jugador. Alpha13 intacta; candidata no promovida.
'''
(O/'LEEME_R2.md').write_text(summary)
css='body{margin:0;background:#11171b;color:#e4e7e5;font:16px system-ui;line-height:1.6}main{max-width:1120px;margin:auto;padding:36px}h1,h2{color:#e6af65}header,section{border:1px solid #48545a;background:#192127;padding:24px;margin:20px 0}table{width:100%;border-collapse:collapse}td,th{text-align:left;padding:9px;border-bottom:1px solid #465159}img{max-width:100%;height:auto}figcaption,small{color:#b8c8cf}.warn{border-left:5px solid #d48742;padding:12px}code{overflow-wrap:anywhere}a{color:#83c9e8}'
b='<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Autofact · revisión render r2</title><style>'+css+'</style></head><body><main><header><small>AUTOFACT / DOSSIER TÉCNICO / CANDIDATA AISLADA</small><h1>Render en marcha y transferencias · r2</h1><p class="warn">Experimental. No sustituye alpha13. La regresión histórica −6,54 % sigue abierta.</p></header>'
b+='<section><h2>Comparación controlada</h2><p>Seis ventanas alternadas de 30 s, demo en marcha, misma cámara, viewport y número de entidades; calentamiento de 3 s. Mesa llvmpipe, no GPU física. Sin compilación ni pilotos concurrentes.</p><table><tr><th>Referencia r1</th><th>r2 final</th><th>Diferencia de medianas</th></tr><tr>'+''.join('<td>'+v+'</td>'for v in[f"{bm['medians_observed_fps']['before']:.4f} FPS",f"{bm['medians_observed_fps']['after']:.4f} FPS",f"{bm['relative_median_percent']:+.2f} %"])+'</tr></table><p>Se conservan muestras crudas. No demuestra significación estadística ni recuperación contra la referencia pre-flujo4.</p></section>'
b+='<section><h2>Iteraciones conservadas, no sólo el mejor resultado</h2><p>Primer ajuste: −0,23 % frente a r1. Segundo ajuste con recorte fragmentario: −5,15 %, rechazado para promoción. Ajuste final: recorte geométrico nativo antes de rasterizar. Las tres series y los perfiles crudos se incluyen en evidencia; no se ocultan intentos fallidos ni se presentan como replicaciones equivalentes.</p><p>En diez imágenes de fixture, nueve coinciden píxel a píxel con el recorte fragmentario y una difiere en un solo píxel de borde. Eso comprueba equivalencia en ese fixture, no todos los casos.</p></section>'
b+='<section><h2>Dónde se consume el frame</h2><p>Mediana / p95 en ms. glFinish fuerza completar GL en cada frontera: cambia solapamiento y mide pared CPU + finalización GL, no tiempo puro de GPU. En submit, una espera puede atribuir trabajo de pases anteriores a la llamada que bloquea.</p><table><tr><th>Etapa</th><th>Antes serializado</th><th>Después serializado</th><th>Después submit</th></tr>'
for stage in p0['modes']['serialized_finish']['stages_ms']:
 b+='<tr><td>'+html.escape(stage)+'</td>'
 for p,mode in[(p0,'serialized_finish'),(p1,'serialized_finish'),(p1,'cpu_submit')]:
  s=p['modes'][mode]['stages_ms'][stage];b+=f"<td>{s['median']:.3f} / {s['p95']:.3f}</td>"
 b+='</tr>'
b+='</table><p>Mundo y sombras dominan. Cambios dirigidos: gradientes analíticos de materiales, PCF sólo donde ilumina el sol y prueba de radio cuadrático para luces. Se emplea gl_ClipDistance nativo para el portal antes de rasterizar, no descarte fragmentario en el depth pass. No se recorta resolución ni se sustituye el estilo industrial.</p></section>'
b+='<section><h2>Transferencias y HUD</h2><ul><li>Llegadas reales y no ambiguas de extractor, horno y ensambladora: salida progresiva.</li><li>La carga entrante termina de cruzar el plano receptor; recorte coherente de mundo y sombra.</li><li>El inspector comparte colores de estado con las balizas y aclara la pausa global.</li><li>Geometría pesada, materiales desgastados e iluminación nocturna conservados.</li></ul><h3>No cerrado</h3><ul>'+''.join('<li>'+html.escape(v)+'</li>'for v in state['limits'])+'</ul></section>'
def figure(p,caption):
 if not p.exists():return ''
 im=Image.open(p).convert('RGB');im.thumbnail((1120,840));f=io.BytesIO();im.save(f,'JPEG',quality=84)
 return '<figure><img alt="'+html.escape(caption,quote=True)+'" src="data:image/jpeg;base64,'+base64.b64encode(f.getvalue()).decode()+'"><figcaption>'+html.escape(caption)+'</figcaption></figure>'
b+='<section><h2>Evidencia visible</h2>'
for path,cap in[('hud-pausa/inspector-pausa-global.png','Inspector nativo: pausa global explícita, separada del diagnóstico de requisitos.'),('estados-linux/02-requisitos-noche.png','Estados de requisitos por la noche; fixture pausado, no prueba de caudal.'),('partida-wine/04-ampliacion.png','Windows bajo Wine: ampliación construida desde partida nueva y costes reales.'),('portales-gl/salida-4.png','Fixture GL real, salida al final de la fase; no grabación del jugador.'),('portales-gl/entrada-1.png','Fixture GL real, entrada al 25 % de fase; recorte también aplicado al shadow pass.')]:b+=figure(W/path,cap)
b+='</section><section><h2>Validación e instalación aislada</h2><table>'+''.join('<tr><th>'+html.escape(k)+'</th><td>'+str(v)+'</td></tr>'for k,v in checks.items())+'</table><p>Extraer en carpeta nueva y ejecutar <code>Iniciar-candidata.cmd</code>. Usa <code>partidas-candidata</code> junto al ejecutable; no abrir el EXE directamente para esta prueba.</p><p>Alpha13 y guardados del jugador no se modificaron. No promovida a estable.</p><h3>Binarios exactos</h3>'+''.join('<p>'+k+': <code>'+v+'</code></p>'for k,v in hashes.items())+'</section></main></body></html>'
(O/'Reporte_Autofact_R2.html').write_text(b)
launcher='@echo off\r\nsetlocal\r\ncd /d "%~dp0"\r\nset "AUTOFACT_DATA_DIR=%~dp0partidas-candidata"\r\n"%~dp0Autofact-experimental.exe" %*\r\n'
candidate={'Autofact-experimental.exe':bins['wine'].read_bytes(),'Iniciar-candidata.cmd':launcher.encode(),'LEEME_R2.md':summary.encode(),'Reporte_Autofact_R2.html':b.encode(),'ESTADO_R2.json':(O/'ESTADO_R2.json').read_bytes()}
for p in R.rglob('*LICENSE*'):
 if p.is_file()and'target'not in p.parts:candidate['licencias/'+p.relative_to(R).as_posix()]=p.read_bytes()
records=[zipout(O/'autofact-candidata-flujo4-r2-windows-x86_64.zip',candidate)]
records.append(zipout(O/'autofact-flujo4-r2-fuentes.zip',{'autofact/'+p.relative_to(R).as_posix():p.read_bytes()for p in sorted(R.rglob('*'))if p.is_file()and not any(v in p.relative_to(R).parts for v in['target','.git','__pycache__'])}))
evidence={p.relative_to(W).as_posix():p.read_bytes()for p in sorted(W.rglob('*'))if p.is_file()};evidence['binarios/autofact-linux']=bins['linux'].read_bytes();evidence['binarios/autofact-windows.exe']=bins['wine'].read_bytes()
e=O/'autofact-flujo4-r2-evidencia.zip';ev=zipout(e,evidence)
if ev['bytes']>90_000_000:
 with e.open('rb')as f:
  i=1
  while chunk:=f.read(80_000_000):
   p=O/(e.name+f'.part{i:02d}');p.write_bytes(chunk);records.append(rec(p));i+=1
else:records.append(ev)
records +=[rec(O/'Reporte_Autofact_R2.html'),rec(O/'ESTADO_R2.json')]
(O/'PAQUETES_R2.json').write_text(json.dumps(dict(upload_files=records,whole_evidence_archive=ev),ensure_ascii=False,indent=2)+'\n');print(json.dumps(records,indent=2))
