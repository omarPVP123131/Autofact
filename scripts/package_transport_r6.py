#!/usr/bin/env python3
"""Package only after all independent r6 checks and the native matrix pass."""
from pathlib import Path
from PIL import Image
import sys,json,re,hashlib,zipfile,io,base64,html,shutil
R=Path(__file__).resolve().parents[1];W=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();O.mkdir(parents=True,exist_ok=True);assert not any(O.iterdir())
EXPECTED='7adb58eaea573f03abb394c7003a7680917203c193ad2786008d91702d21db87'
B=R/'target/release/autofact';assert hashlib.sha256(B.read_bytes()).hexdigest()==EXPECTED
vis=json.loads((W/'visuales-1080/resultados.json').read_text());assert vis['passed']and vis['binary_sha256']==EXPECTED and len(vis['cases'])==24 and len(vis['checks'])==72
suites={}
for key,n in [('linux',267),('wine',270)]:
 text=(W/f'tests-{key}.log').read_text();counts=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed;',text)
 assert sum(int(a)for a,b in counts)==n and all(b=='0'for a,b in counts)
 assert 'R6_COMPETITION scenes=40 ticks=9600' in text and 'R6_BLOCKED scenes=20' in text
 suites[key]=n
assert 'Finished' in (W/'check-wasm.log').read_text()
assert 'PORTAL_GL_SWEEP passed: 60 real GL renders' in (W/'egl.log').read_text()
root=W/'visuales-1080';media={};png_count=gif_count=0
for c in vis['cases']:
 p=root/c['case'];assert c['initial_counts']==c['final_counts']
 for name in ['dia','pausa','final','noche']:
  image=p/(name+'-1920.png');im=Image.open(image);assert im.size==(1920,1080);png_count+=1
 g=p/'transporte-real-1280.gif';im=Image.open(g);assert im.size==(1280,720)and im.n_frames>1;gif_count+=1
 assert c['gif_native_crop']==[320,0,1600,720]
 if c['mode']=='competition':assert len(c['entry_directions'])==2 and c['stored']==8 and all(v==0 for v in c['final_sources'].values())
 else:assert c['initial_sources']==c['final_sources']and c['stored']==0
assert (png_count,gif_count)==(96,24)
limits=vis['limits']+['No production/render change: existing r5 Linux binary is byte-identical; Windows candidate stays r5, no replacement EXE claimed','Historical -6.54% performance deficit still open; no new benchmark in r6','No universal interior/accessory/cargo/shadow clearance certificate; native review cannot establish it for every view','Fresh-game cost/progression and prior machine states retain r5 scope, not rerun or enlarged by these finite-stock fixtures','Night stills are paused after the final save: competition belts are empty; no new night-motion recording claim','One opt-in CPU microprofile is ignored by the standard suite on each platform; no r6 performance benchmark was run']
state=dict(revision='flujo4-r6-auditoria',experimental=True,production_code_changed=False,linux_sha256=EXPECTED,windows_candidate_sha256='6028cc37c8f694b272b084ad5d59b40ad41e78056226c3248c1d5dd85d74eb85',existing_windows_candidate_drive_id=None,suites=suites,conservation=dict(competition_scenes=40,competition_ticks=9600,blocked_scenes=20,blocked_ticks=800,recovery_ticks=3200,presentation_phases_per_tick=5),egl_renders=60,wasm='compile checked, runtime not certified',native=vis,original_png_count=png_count,original_gif_count=gif_count,limits=limits,drive_folder_id=None,execution_note='Steps executed independently with archived failed attempts; validate_transport_r6.sh is the consolidated reproduction script, not claimed as a single executed successful run')
css='''*{box-sizing:border-box}body{margin:0;background:#10171c;color:#e1e8ec;font:17px/1.6 system-ui,sans-serif}main{max-width:1540px;margin:auto;padding:32px 24px}header,section,details.case{background:#1b262e;border:1px solid #41515c;border-radius:12px;padding:24px;margin:20px 0}h1{font-size:clamp(30px,4vw,56px);line-height:1.15}h2,h3{color:#ffd078}a{color:#8ce0e5}code{overflow-wrap:anywhere;font-size:.88em}.badge{color:#ffd078;font-weight:750;letter-spacing:.06em}.facts{display:flex;flex-wrap:wrap;gap:16px}.fact{flex:1;min-width:190px;padding:16px;background:#101a20;border-left:4px solid #e6aa41}.fact strong{display:block;font-size:30px;color:#fff}summary{cursor:pointer;font-weight:750;font-size:23px}table{width:100%;border-collapse:collapse;margin:14px 0}th,td{text-align:left;border-bottom:1px solid #44525a;padding:10px;vertical-align:top}figure{margin:24px 0;border:1px solid #53636c;border-radius:8px;padding:12px;background:#10191f}figure img{display:block;width:100%;height:auto;border-radius:4px}figcaption{margin:10px 0;color:#c7d6df}.shots{display:grid;grid-template-columns:1fr;gap:12px}button{cursor:pointer;padding:10px 15px;background:#e6b454;color:#10171c;border:0;border-radius:5px;font:inherit;font-weight:650;margin:6px 10px 4px 0}.note{border-left:4px solid #dfa34d;padding:12px 20px;background:#292821}.muted{color:#afc1ca}dialog{background:#10171c;color:#fff;border:1px solid #84949e;width:97vw;max-width:none;height:96vh;padding:16px}dialog::backdrop{background:#000c}.native-scroll{overflow:auto;height:calc(100% - 72px);background:#05090b}.native-scroll img{max-width:none;width:auto;height:auto;display:block}.wrap{overflow:auto}.small{font-size:15px}'''
def esc(s):return html.escape(str(s),quote=True)
def figure(path,caption,quality):
 im=Image.open(path)
 if path.suffix=='.gif':raw=path.read_bytes();mime='image/gif'
 else:
  buf=io.BytesIO();im.convert('RGB').save(buf,format='JPEG',quality=quality,subsampling=0);raw=buf.getvalue();mime='image/jpeg'
 data='data:'+mime+';base64,'+base64.b64encode(raw).decode()
 return f'<figure><img loading="lazy" width="{im.width}" height="{im.height}" alt="{esc(caption)}" src="{data}"><figcaption>{esc(caption)}</figcaption><button type="button" onclick="showNative(this)">Abrir al 100 %</button><button type="button" onclick="downloadNative(this)">Descargar imagen</button></figure>'
labels={'miner':'Extractor','smelter':'Horno','assembler':'Ensambladora Mk.1'}
styles={'blocked':'Cinta bloqueada','competition':'Dos productores / una cinta'}
script='''function showNative(b){const im=b.parentNode.querySelector('img'),d=document.getElementById('native'),v=document.getElementById('native-image');v.src=im.src;v.alt=im.alt;document.getElementById('native-label').textContent=im.naturalWidth+' × '+im.naturalHeight+' píxeles · 100 % · desplázate';d.showModal()}function downloadNative(b){const im=b.parentNode.querySelector('img'),a=document.createElement('a');a.href=im.src;a.download=im.src.startsWith('data:image/gif')?'autofact-r6-grabacion-real.gif':'autofact-r6-captura-1920.jpg';a.click()}'''
def report(quality,include_pause):
 doc='<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Autofact r6 · Bloqueo y competencia</title><style>'+css+'</style></head><body><main>'
 doc+='<header><p class="badge">AUTOFACT · AUDITORÍA R6 · EXPERIMENTAL</p><h1>Una cinta. Dos productores.<br>Pruebas que se pueden revisar.</h1><p>Bloqueo, competencia y pausa/reanudación en las cuatro orientaciones, sobre el ejecutable r5 exacto. Sin nuevos edificios ni cambios de reglas. Alpha13 y partidas personales intactas.</p><div class="facts"><div class="fact"><strong>24 casos</strong>3 máquinas × 4 direcciones × 2 escenarios</div><div class="fact"><strong>96 PNG originales</strong>1920×1080 nativos, sin ampliar</div><div class="fact"><strong>24 GIFs reales</strong>Todos incluidos, recorte nativo 1280×720</div><div class="fact"><strong>267 / 270</strong>tests Linux / Windows bajo Wine</div></div><p><a href="#matriz">Ir a capturas y grabaciones</a> · <a href="#limites">Qué falta y qué no certifica</a> · <a href="#archivo-historico">Archivos y PNG originales en Drive</a></p></header>'
 doc+='<section><h2>Qué se comprueba, y con qué evidencia</h2><div class="wrap"><table><tr><th>Pregunta</th><th>Verificación</th><th>No confundir con…</th></tr><tr><td>¿Se pierde o duplica producto?</td><td>Existencias finitas conservadas en cada tick de tests; además, comparación entre fixture inicial y guardado F5 real al terminar cada caso nativo.</td><td>Una imagen bonita no prueba cantidades.</td></tr><tr><td>¿Ganan ambos productores?</td><td>Se observan dos direcciones de entrada en cada grabación de competencia; ambos agotan sus cuatro unidades y llegan ocho al silo.</td><td>No es una garantía de reparto equitativo: el primero puede agotar su salida antes de que gane el otro. Las prioridades existentes no cambian.</td></tr><tr><td>¿Se inventa movimiento con bloqueo?</td><td>Cinta llena y salida/reserva del productor permanecen fijas tras pausar y reanudar. Cinco unidades totales.</td><td>La recuperación al construir una salida está cubierta en test determinista, no grabada en estos vídeos.</td></tr><tr><td>¿Salta al pausar?</td><td>Firma de World, fase y carga iguales al último estado móvil publicado, congelación durante pausa y reanudación real en el GIF.</td><td>No se exige igualdad de todo framebuffer: HUD y estado de máquina pueden cambiar legítimamente.</td></tr></table></div><p class="note">Fixtures importadas con potencia desactivada y existencias iniciales limitadas. No son partidas personales ni prueba de progresión/costes. No se infiere ausencia universal de clipping a partir de una toma.</p></section>'
 doc+=f'<section><h2>Cómo ver el detalle</h2><p>Este HTML incluye {96 if include_pause else 72} capturas completas a 1920×1080, codificadas como JPEG calidad {quality} sin reducir píxeles. Los 96 PNG originales sin pérdida están en la evidencia. Abre cada imagen al 100 % y desplázate; no se han ampliado capturas pequeñas.</p><p>Los 24 GIFs son grabaciones reales continuas con tiempos originales de captura, cuantizados a 10 ms. El recorte incluye el HUD real de marcha/pausa y la cinta; puede cortar parte de la base del edificio. El edificio completo se revisa en los PNG. En bloqueo sólo debe cambiar el HUD al pausar/reanudar: la escena quieta no es una animación ausente o fabricada. No hay interpolación, barrido por fases ni pausas añadidas.</p><p class="muted small">Las ventanas de competencia se prolongan hasta entregar ocho unidades, con límite de 45 s de pared; no se supone que un número fijo de segundos equivalga a suficientes ticks bajo render por software. El JSON se toma antes del readback de pantalla; no se afirma sincronía exacta entre estado y píxel.</p></section>'
 doc+='<section><h2>Resultados de regresión</h2><ul><li>267 tests Linux y 270 Windows bajo Wine: aprobados; un microperfil CPU opt-in ignorado por plataforma, no una prueba funcional fallida.</li><li>40 escenarios finitos de competencia, 9 600 ticks; cinco fases de presentación por tick.</li><li>20 escenarios de bloqueo: 800 ticks bloqueados y 3 200 tras conectar salida. Cinco cuerpos principales × cuatro orientaciones.</li><li>Incluye ensambladoras Mk.1, Mk.2 y Mk.3 en tests deterministas; la nueva matriz nativa sólo usa Mk.1.</li><li>60 renders EGL: igualdad de instancias de carga marcha/pausa/reanudación, World intacto y error GL cero.</li><li>Wasm compila. No se afirma haber probado WebGL en navegador.</li><li>72 comprobaciones nativas adicionales en 24 casos: cantidades, condición de transporte y pausa/luz.</li></ul><p>El ejecutable Linux es idéntico a r5. Esta revisión añade pruebas y evidencia, no una optimización: <strong>no hay nueva medición de rendimiento ni cierre de la caída histórica del −6.54 %.</strong></p></section>'
 doc+='<section id="matriz"><h2>Matriz visual completa</h2><p>Cada sección contiene su GIF y capturas grandes. Orientación indica la salida del productor principal; el competidor está girado 90°. Los tiempos indicados son los realmente registrados.</p></section>'
 for c in vis['cases']:
  title=labels[c['kind']]+' · '+c['direction']+' · '+styles[c['mode']];p=root/c['case'];obs=json.loads((p/'observaciones.json').read_text());pause=obs['pause']
  doc+='<details class="case"'+(' open'if c['direction']=='E'and c['kind']=='miner'else'')+'><summary>'+esc(title)+'</summary>'
  doc+=f'<p>{c["frames"]} capturas observadas · {c["duration_ms"]/1000:.2f} s de GIF · pausa a {pause["at"]:.2f} s / reanudación a {pause["resume_at"]:.2f} s de grabación.</p>'
  doc+='<div class="wrap"><table><tr><th>Total inicial → final</th><th>Reservas/salidas iniciales → finales</th><th>Resultado observado</th></tr><tr><td>'+esc(c['initial_counts'])+' → '+esc(c['final_counts'])+'</td><td>'+esc(c['initial_sources'])+' → '+esc(c['final_sources'])+'</td><td>'+('Carga fija; productor conserva cuatro unidades.'if c['mode']=='blocked'else 'Entradas '+esc(' / '.join(c['entry_directions']))+'; ocho unidades en silo.')+'</td></tr></table></div>'
  doc+=figure(p/'transporte-real-1280.gif',title+' · grabación real completa; HUD de marcha/pausa y conexión, recorte nativo 1280×720.',quality)
  for name,caption in [('dia','Día, marcha'),('pausa','Pausa nativa'),('final','Estado final, cantidades guardadas con F5'),('noche','Noche, mundo pausado sin alterar cantidades')]:
   if name=='pausa'and not include_pause:continue
   doc+=figure(p/(name+'-1920.png'),title+' · '+caption+' · captura completa nativa 1920×1080.',quality)
  doc+='</details>'
 doc+='<section><h2>Qué falló en la preparación</h2><p>Se conservan los intentos: primer test no compiló por reutilizar un valor no Copy (se corrigió usando referencias); faltaban herramientas Windows en el entorno temporal (restauradas y suite repetida); primer fixture de horno permitía entrega directa al silo, detectada al faltar una dirección de entrada (se corrigió la topología); primer recorte no mostraba el indicador de pausa (se repitió incluyendo HUD); una ventana fija de 11 s no bastó para vaciar reservas bajo carga de compilación/render por software (ahora espera la entrega verificable, con límite de 45 s). Ninguno de esos intentos cuenta como matriz final aprobada.</p></section>'
 doc+='<section id="limites"><h2>Lo que sigue pendiente</h2><ul><li>Windows/GPU/DPI físico y ejecución WebGL real.</li><li>Vídeos de Mk.2/Mk.3 en cuatro orientaciones, revisión de crisol, ventilador, barrena, soldador e interior completo.</li><li>Garantía universal de holgura de todas las cargas/vistas y todas las sombras: no se concede.</li><li>Recuperación visual al desbloquear: esta vez se comprueba en test determinista, no en vídeo de construcción.</li><li>Las tomas nocturnas se hacen tras el guardado final y en pausa; las cintas de competencia ya están vacías. No son grabaciones nuevas de tránsito nocturno.</li><li>Optimización y comparación contra la referencia histórica anterior a la caída del −6.54 %.</li><li>La revisión no amplía cobertura a brazos, splitters, subterráneas, depósitos o camiones.</li></ul></section>'
 doc+='<section><h2>Candidata y archivos</h2><p>Se mantiene la candidata Windows r5, no se sustituye por otro EXE con sólo una etiqueta nueva. <a href="#archivo-historico">Descargar candidata experimental Windows</a>. Extraer en carpeta NUEVA y ejecutar <code>Iniciar-candidata.cmd</code> para usar <code>partidas-candidata</code>.</p><p>Linux comprobado: <code>'+EXPECTED+'</code></p><p>EXE Windows r5 conservado: <code>'+state['windows_candidate_sha256']+'</code></p><p>Fuente, evidencia, estado y recibos: <a href="#archivo-historico">carpeta r6 en Drive</a>. La evidencia se divide en partes si supera 80 MB; concatenarlas en orden antes de abrir el ZIP. Las fuentes y el reporte sí son archivos independientes.</p><p class="small muted">Esta revisión no repite ni amplía las pruebas de partida nueva con costes de r5. El alcance previo sigue documentado por separado. La secuencia de validación r6 se ejecutó por pasos con intentos conservados; el script consolidado se entrega como reproducción, no se atribuye una ejecución única que no ocurrió.</p></section>'
 doc+='</main><dialog id="native"><button type="button" onclick="document.getElementById(\'native\').close()">Cerrar</button><span id="native-label"></span><div class="native-scroll"><img id="native-image" alt=""></div></dialog><script>'+script+'</script></body></html>'
 assert '<pre>'not in doc and '```'not in doc
 return doc
for quality,include_pause in [(92,True),(90,True),(90,False)]:
 doc=report(quality,include_pause)
 if len(doc.encode())<98_000_000:break
else:raise RuntimeError('Report too big; split into distinct self-contained reports, never shrink native pixel dimensions')
state.update(embedded_gifs=24,embedded_stills=96 if include_pause else 72,embedded_jpeg_quality=quality)
(O/'ESTADO_R6.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
(O/'Reporte_Autofact_R6.html').write_text(doc)
(O/'LEEME_R6.md').write_text('''# Autofact r6 — auditoría de la candidata r5, experimental

No cambia el ejecutable de producción ni las reglas. Nuevas pruebas de conservación finita, bloqueo/recuperación y competencia en cuatro orientaciones y todos los tiers. 267 tests Linux / 270 Wine; EGL60; Wasm compila, sin certificar runtime.

24 casos nativos Linux/Mesa, 96 PNG1920x1080 y 24 GIFs reales1280x720. HTML autocontenido con todos los GIFs; PNG sin pérdida y estados completos en evidencia. Fixtures aisladas, potencia desactivada, sin reclamar costes/progresión. No se certifica universalmente todo clipping, accesorio, interior o sombra. Hardware Windows/GPU pendiente. Rendimiento histórico -6.54% pendiente; no nuevo benchmark r6.

La candidata Windows sigue siendo la r5 entregada. Extraer en carpeta nueva y ejecutar Iniciar-candidata.cmd, no el EXE directo. Alpha13 y partidas personales intactas.

Evidencia ZIP: concatenar part01+part02+... en orden antes de abrir. Ver SHA256 de reconstrucción en PAQUETES_R6.json. Fuentes y reporte son independientes. Recibos de verificación se publican aparte para evitar autorreferencia.
''')
def digest(path):
 b=path.read_bytes();return dict(name=path.name,bytes=len(b),md5=hashlib.md5(b).hexdigest(),sha256=hashlib.sha256(b).hexdigest())
def archive(path,pairs):
 with zipfile.ZipFile(path,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=7)as z:
  for name,p in pairs:z.write(p,name)
 return digest(path)
records=[]
records.append(archive(O/'autofact-flujo4-r6-fuentes.zip', [('autofact/'+p.relative_to(R).as_posix(),p)for p in sorted(R.rglob('*'))if p.is_file()and not any(v in p.relative_to(R).parts for v in ['target','.git','__pycache__'])]))
evidence=O/'autofact-flujo4-r6-evidencia.zip';whole=archive(evidence,[(p.relative_to(W).as_posix(),p)for p in sorted(W.rglob('*'))if p.is_file()]+[('binario-linux-r5-exacto/autofact',B)])
if evidence.stat().st_size>80_000_000:
 with evidence.open('rb')as f:
  i=1
  while chunk:=f.read(80_000_000):
   part=O/(evidence.name+f'.part{i:02}');part.write_bytes(chunk);records.append(digest(part));i+=1
else:records.append(whole)
records.extend(digest(O/n)for n in ['Reporte_Autofact_R6.html','ESTADO_R6.json','LEEME_R6.md'])
manifest=dict(upload_files=records,evidence_reconstructed=whole,report_media=dict(original_png=96,original_gif=24,embedded_gif=24,embedded_still=state['embedded_stills'],jpeg_quality=quality),verification='Pending Drive upload and independent metadata comparison')
(O/'PAQUETES_R6.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(manifest,ensure_ascii=False,indent=2))
