#!/usr/bin/env python3
"""Exact-bin r5 packaging with mandatory full-resolution visual evidence.
No uploading or deletion: separate remote verification is required first.
"""
from pathlib import Path
from PIL import Image
import base64,hashlib,html,io,json,re,sys,zipfile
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
bins={'linux':R/'target/release/autofact','wine':R/'target/x86_64-pc-windows-gnu/release/autofact.exe'};hashes={k:sha(p)for k,p in bins.items()};ref='2510821e32e4be69b19da049d9aa7dba5ad4623c8c9bf32e8b9a5e8a52fa64dc';assert sha(W/'autofact-r4')==ref
checks={}
for plat in bins:
 text=(W/f'tests-{plat}.log').read_text();assert 'test result: FAILED'not in text;checks['rust-'+plat]=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',text)));assert checks['rust-'+plat]>=(265 if plat=='linux'else 268)
 for group in ['pausa','estados','partida']:
  d=load(W/f'{group}-{plat}/resultados.json');assert d['passed']and d['binary_sha256']==hashes[plat];checks[group+'-'+plat]=len(d['checks'])
vis=load(W/'visuales-1080/resultados.json');assert vis['passed']and vis['binary_sha256']==hashes['linux']and len(vis['cases'])==14;checks['visuales-1080']=len(vis['checks'])
assert '60 real GL renders, 20 recorded frames'in(W/'portales-gl.log').read_text()
assert 'Finished'in(W/'check-wasm.log').read_text()and 'error:'not in(W/'check-wasm.log').read_text()
p0=load(W/'perfil-antes/resultados.json');p1=load(W/'perfil-final/resultados.json');bm=load(W/'benchmark-final/resultados.json');assert p0['binary_sha256']==ref and p1['binary_sha256']==hashes['linux'];assert all(r['binary_sha256']==(hashes['linux']if r['build']=='after'else ref)for r in bm['runs'])
a=bm['medians_observed_fps']['before'];b=bm['medians_observed_fps']['after'];delta=bm['relative_median_percent']
limits=['La caída histórica −6.54 % sigue abierta: esta medición usa r4 posterior, no la referencia pre-flujo4.','Benchmark orientativo sobre Mesa llvmpipe: seis ventanas alternadas de 30 s; no prueba significación estadística ni rendimiento Windows/GPU físico.','Perfil glFinish: pared CPU+GL serializada, no timestamps de GPU; cambia el solapamiento. El benchmark no mide coste de arranque/generación de mallas ni una fábrica de escala máxima.','Holgura geométrica certificada sólo en prismas de garganta de los cuerpos principales probados y sus rotaciones; no incluye crisol, ventilador, barrena, soldador, interior completo, todos los objetos ni todas las vistas.','Las sombras comparten la malla opaca recortada y aparecen en las capturas, pero no se hizo certificación automática píxel a píxel de todas las sombras.','Capturas/GIFs de detalle: Linux/OpenGL/Mesa, fixtures importadas con buffers iniciales válidos y potencia desactivada. No son progreso con costes; ese piloto se ejecuta por separado.','Cuatro orientaciones para extractor/horno/ensambladora Mk.1; Mk.2 y Mk.3 se graban al este. Todas las bocas/rotaciones de todos los tiers se cubren geométricamente, no con vídeo en todas las combinaciones.','Pausa/bloqueo/contienda y conservación se mantienen en pruebas r4; no se amplía el registro a brazos/splitters/subterráneas/depósitos/camiones.','Wasm compila y el layout de escena web se comprueba contra el nativo; no se valida el render WebGL en navegador físico.','No alpha14. Alpha13 y guardados del jugador intactos. No se certifica progresión completa ni diversión.']
state=dict(stage='flujo4-r5 experimental; NO alpha14',binary_sha256=hashes,reference_r4_sha256=ref,checks=checks,visual=vis,benchmark=bm,profiles={'before':p0,'after':p1},limits=limits,code_sha256={p.relative_to(R).as_posix():sha(p)for p in sorted((R/'crates').rglob('*'))if p.is_file()and p.suffix in['.rs','.glsl','.toml','.html']})
(O/'ESTADO_R5.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
css='body{margin:0;background:#11171b;color:#e7e9e5;font:17px system-ui;line-height:1.6}main{max-width:2000px;margin:auto;padding:24px}header,section,details.case{padding:24px;background:#192127;border:1px solid #46515a;margin:20px 0}h1,h2,h3,summary{color:#e6af65}summary{cursor:pointer;font-size:1.3em}small,figcaption{color:#b2c5cc}table{width:100%;border-collapse:collapse}td,th{text-align:left;padding:9px;border-bottom:1px solid #46515a}figure{margin:24px 0}figure img{display:block;width:100%;max-width:1920px;height:auto;margin:auto;cursor:zoom-in}figure.gif img{max-width:1280px}.warn{border-left:5px solid #e6af65;padding:12px}code{overflow-wrap:anywhere}button,a.download{display:inline-block;background:#293c48;color:#e7e9e5;border:1px solid #72909e;padding:10px 16px;margin:8px 8px 8px 0;cursor:pointer}dialog{background:#11171b;color:#fff;border:1px solid #72909e;width:95vw;max-width:95vw;height:94vh;max-height:94vh;padding:12px}.native-scroll{overflow:auto;height:calc(100% - 70px)}#native-image{max-width:none;width:auto;height:auto}dialog::backdrop{background:#000c}'
doc='<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Autofact r5 · conexiones físicas · capturas 1080p</title><style>'+css+'</style></head><body><main><header><small>AUTOFACT / REVISIÓN R5 / EXPERIMENTAL</small><h1>Canales abiertos, conexiones a la altura correcta</h1><p>Capturas nativas <strong>1920×1080</strong> y GIFs de grabación real <strong>1280×720</strong>, sin ampliar imágenes pequeñas ni interpolar frames. Pulsa una imagen para verla al 100 % y desplazarte; también puedes descargarla.</p><p class="warn">No alpha14. Alpha13 y guardados personales intactos. La caída histórica −6,54 % sigue abierta.</p></header>'
doc+='<section><h2>Qué se agregó</h2><ul><li>Gargantas físicas huecas en entradas y salidas del horno y ensambladora, y salida del extractor: suelo bajo la carga, jambas y dintel.</li><li>Ensambladoras Mk.2/Mk.3: bocas a separación real de una celda y altura fija de cinta, en lugar de escalar dos bocas falsas del modelo pequeño.</li><li>Se conserva la estructura industrial pesada superior. El recorte se calcula una vez al construir mallas; mundo y sombras usan la misma geometría opaca. No se agrega descarte de fragmentos por puerto.</li><li>No se cambian core, reglas, prioridades, recetas ni esquema de partidas. Sí cambia la cabecera interna de escena por dos mallas nuevas; el consumidor web fue actualizado junto con el nativo.</li></ul></section>'
visual_dir=W/'visuales-1080';image_count=gif_count=0

def figure(path,caption,gif=False):
 global image_count,gif_count
 im=Image.open(path)
 if gif:
  assert im.size==(1280,720)and im.n_frames>1
  # First <=4.5 seconds only, preserving each selected captured frame/duration.
  frames=[];durations=[];elapsed=0
  for i in range(im.n_frames):
   im.seek(i);duration=im.info.get('duration',100)
   if elapsed+duration>4500 and frames:break
   frames.append(im.convert('RGB'));durations.append(duration);elapsed+=duration
  palette=frames[0].quantize(colors=256);frames=[f.quantize(palette=palette,dither=Image.Dither.NONE)for f in frames]
  buf=io.BytesIO();frames[0].save(buf,format='GIF',save_all=True,append_images=frames[1:],duration=durations,loop=0,optimize=True,disposal=1);raw=buf.getvalue();mime='image/gif';gif_count+=1
 else:
  assert im.size==(1920,1080);buf=io.BytesIO();im.convert('RGB').save(buf,format='JPEG',quality=96,subsampling=0);raw=buf.getvalue();mime='image/jpeg';image_count+=1
 data='data:'+mime+';base64,'+base64.b64encode(raw).decode();safe=html.escape(caption,quote=True)
 return '<figure'+(' class="gif"'if gif else'')+'><img loading="lazy" onclick="showNative(this)" alt="'+safe+'" src="'+data+'"><figcaption>'+html.escape(caption)+('</figcaption><button onclick="showNative(this.parentNode.querySelector(\'img\'))">Ver a tamaño nativo</button><button onclick="downloadNative(this)">Descargar imagen</button></figure>')

doc+='<section><h2>Comprobación visual: día, noche y movimiento real</h2><p>Abre cada caso. Las capturas completas mantienen 1920×1080; los PNG originales sin pérdida están en la evidencia. Para que este HTML sea manejable se embeben a JPEG de alta calidad, sin reducir resolución. Los siete GIFs embebidos muestran las tres máquinas y los tres tamaños de ensambladora al este, más dos vistas traseras. Los clips completos de las otras orientaciones están en la evidencia. Los GIFs son recortes nativos 1280×720 de la ventana original, con intervalos basados en las capturas, cuantizados a 10 ms. Sólo se repiten al finalizar el clip; no son barridos de fixture por fases.</p><p>Estas son escenas controladas importadas, no partidas del jugador ni prueba de costes. En cada una se observó carga en movimiento, producto en silo, congelación al pausar y cambio de mundo al reanudar. Las vistas traseras extra muestran las entradas del horno y ensambladora.</p></section>'
labels={'miner':'Extractor','smelter':'Horno','assembler':'Ensambladora'}
for case in vis['cases']:
 name=case['case'];root=visual_dir/name;label=labels[case['kind']]+(' Mk.'+str(case['tier'])if case['kind']=='assembler'else'')+' · '+case['direction'];opened=' open'if case['direction']=='E'and case['tier']==1 else''
 doc+='<details class="case"'+opened+'><summary>'+label+'</summary><p>Registro real: '+str(case['frames'])+' capturas; '+f"{case['duration_ms']/1000:.2f}"+' s de reproducción. Revisión de la boca y paso de carga; las sombras visibles no equivalen a certificación de todas las vistas.</p>'
 if case['direction']=='E':doc+=figure(root/'flujo-real-1280.gif',label+' · fragmento de hasta 4.5 s de movimiento real, recorte nativo 1280×720, sin cambiar velocidad.',True)
 doc+=figure(root/'dia-1920.png',label+' · día, captura nativa 1920×1080.')
 if(root/'entrada-real-1280.gif').exists():
  if case['tier']==1:doc+=figure(root/'entrada-real-1280.gif',label+' · vista opuesta de la entrada, hasta 4.5 s de grabación real, recorte nativo 1280×720.',True)
  doc+=figure(root/'entrada-dia-1920.png',label+' · detalle de la entrada desde cámara opuesta, nativo 1920×1080.')
 doc+=figure(root/'noche-1920.png',label+' · noche y pausa, captura nativa 1920×1080. Puede usar la cámara opuesta en los casos con vista extra.')+'</details>'
assert image_count==32 and gif_count==7

doc+=f'<section><h2>Rendimiento en marcha</h2><table><tr><th>r4</th><th>r5</th><th>Diferencia de medianas</th></tr><tr><td>{a:.4f} FPS</td><td>{b:.4f} FPS</td><td>{delta:+.2f} %</td></tr></table><p>Referencia r4 recompilada antes de editar, SHA256 idéntico al ELF entregado. Seis ventanas alternadas de 30 s y 3 s de calentamiento, misma cámara/viewport/entidades. Sin compilar ni otros pilotos durante medición. Mesa por software, dato orientativo: no cierre histórico ni prueba de significación estadística.</p></section>'
doc+='<section><h2>Regresiones y evidencia</h2><table>'+''.join('<tr><th>'+html.escape(k)+'</th><td>'+str(v)+'</td></tr>'for k,v in checks.items())+'</table><p>Holgura estática: todas las bocas por celda, extractor/horno/tres tiers y cuatro rotaciones, en el prisma de garganta a altura de cinta. Se comprueba geometría finita y conservación de estructura superior/partición opaca. Nuevo test exige layout web/nativo idéntico. Wasm compila, sin afirmar render WebGL validado.</p><p>EGL: 60 renders heredados, igualdad de instancias de carga en marcha/pausa/reanudación, World intacto, GL error cero. Partida nueva con costes, estados y pausa nativa se repiten en Linux y Wine sobre binarios exactos. Los primeros intentos de implementación fallaron por sintaxis, cabecera de escena fija y marcos de bocas vecinas que invadían otra garganta; se corrigieron y se conservan los logs, no se cuentan como pases. La comprobación Wasm detectó un módulo de diagnóstico excluido por cfg; se hizo compartido. Linux conservó ELF idéntico; al cambiar hash del EXE se repitieron todos los pilotos Windows. Primer encuadre de captura se descartó por recorte del edificio; se añadió control de encuadre y arrastre lento.</p></section>'
doc+='<section><h2>Perfil de etapas</h2><p>Mediana / p95 en ms. glFinish serializa CPU+GL; no es tiempo puro de GPU. Submit puede incluir esperas de pases anteriores.</p><table><tr><th>Etapa</th><th>r4 serializado</th><th>r5 serializado</th><th>r5 submit</th></tr>'
for stage in p0['modes']['serialized_finish']['stages_ms']:
 doc+='<tr><td>'+html.escape(stage)+'</td>'
 for p,mode in[(p0,'serialized_finish'),(p1,'serialized_finish'),(p1,'cpu_submit')]:
  v=p['modes'][mode]['stages_ms'][stage];doc+=f"<td>{v['median']:.3f} / {v['p95']:.3f}</td>"
 doc+='</tr>'
doc+='</table></section><section><h2>Límites pendientes</h2><ul>'+''.join('<li>'+html.escape(v)+'</li>'for v in limits)+'</ul></section><section><h2>Instalación aislada</h2><p>Extraer en carpeta NUEVA y ejecutar <code>Iniciar-candidata.cmd</code>, no el EXE directamente. Usa <code>partidas-candidata</code> junto al ejecutable. No sobrescribir el único save personal.</p>'+''.join('<p>'+k+': <code>'+v+'</code></p>'for k,v in hashes.items())+'</section></main><dialog id="native"><button onclick="document.getElementById(\'native\').close()">Cerrar</button><span id="native-label"></span><div class="native-scroll"><img id="native-image" alt=""></div></dialog><script>function downloadNative(button){const im=button.parentNode.querySelector("img"),a=document.createElement("a");a.href=im.src;a.download=im.src.startsWith("data:image/gif")?"captura-r5.gif":"captura-r5-1920.jpg";a.click();}function showNative(im){const d=document.getElementById("native"),v=document.getElementById("native-image");v.src=im.src;v.alt=im.alt;document.getElementById("native-label").textContent=im.naturalWidth+" × "+im.naturalHeight+" px · 100 % · desplázate para inspeccionar";d.showModal();}</script></body></html>'
assert '<pre>'not in doc and '```'not in doc and len(doc.encode())<99_000_000
(O/'Reporte_Autofact_R5.html').write_text(doc)
summary=f'''# Autofact · flujo4-r5 · experimental, NO alpha14

Canales físicos huecos en entradas/salidas del horno y ensambladora y salida del extractor. Bocas de Mk.2/Mk.3 alineadas con celdas reales y altura fija de cinta. Estilo industrial superior preservado; mundo y sombras comparten la malla. Core/reglas/recetas/partidas sin cambios.

Reporte visual: 32 capturas nativas 1920x1080 y 7 GIFs de grabación real con recorte nativo 1280x720. Clic abre tamaño nativo con desplazamiento/descarga. Fixtures con potencia desactivada e inventario inicial válido, no progreso del jugador. Pruebas de partida con costes independientes.

Checks: {checks}. 14 casos nativos: tres máquinas x cuatro orientaciones y Mk.2/Mk.3 al este. Holgura geométrica de todas las bocas/tiers en cuatro rotaciones, no interior completo ni todas las sombras. EGL 60 renders; Wasm compila, WebGL no revalidado.

r4 {a:.6f} → r5 {b:.6f} FPS mediana, {delta:+.2f} %. Seis ventanas alternadas de 30 s, Mesa por software, no cierre de caída histórica −6.54 % ni prueba estadística.

Extraer en carpeta NUEVA y ejecutar Iniciar-candidata.cmd → partidas-candidata. No usar EXE directo ni sobrescribir saves personales. Alpha13 intacta. Ver límites completos en HTML/ESTADO_R5.json.
'''
(O/'LEEME_R5.md').write_text(summary)
launcher='@echo off\r\nsetlocal\r\ncd /d "%~dp0"\r\nset "AUTOFACT_DATA_DIR=%~dp0partidas-candidata"\r\n"%~dp0Autofact-experimental.exe" %*\r\n'
files={'Autofact-experimental.exe':bins['wine'].read_bytes(),'Iniciar-candidata.cmd':launcher.encode(),'LEEME_R5.md':summary.encode(),'Reporte_Autofact_R5.html':doc.encode(),'ESTADO_R5.json':(O/'ESTADO_R5.json').read_bytes()}
for p in R.rglob('*LICENSE*'):
 if p.is_file()and'target'not in p.parts:files['licencias/'+p.relative_to(R).as_posix()]=p.read_bytes()
records=[archive(O/'autofact-candidata-flujo4-r5-windows-x86_64.zip',files)]
records.append(archive(O/'autofact-flujo4-r5-fuentes.zip',{'autofact/'+p.relative_to(R).as_posix():p.read_bytes()for p in sorted(R.rglob('*'))if p.is_file()and not any(x in p.relative_to(R).parts for x in['target','.git','__pycache__'])}))
evidence={p.relative_to(W).as_posix():p.read_bytes()for p in sorted(W.rglob('*'))if p.is_file()};evidence['binarios/autofact-linux']=bins['linux'].read_bytes();evidence['binarios/autofact-windows.exe']=bins['wine'].read_bytes();ep=O/'autofact-flujo4-r5-evidencia.zip';ev=archive(ep,evidence)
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
records.extend(rec(O/n)for n in['Reporte_Autofact_R5.html','ESTADO_R5.json'])
(O/'PAQUETES_R5.json').write_text(json.dumps(dict(upload_files=records,whole_evidence_archive=ev),ensure_ascii=False,indent=2)+'\n');print(json.dumps(records,indent=2))
