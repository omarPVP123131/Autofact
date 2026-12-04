#!/usr/bin/env python3
"""Research-only r8 delivery. No new candidate EXE and no claimed robust speedup.
Evidence content-addressed/deduplicated without changing a single captured byte.
"""
from pathlib import Path
from PIL import Image
import sys,json,csv,re,io,hashlib,zipfile,base64,html,ast,stat
R=Path(__file__).resolve().parents[1];W=Path(sys.argv[1]).resolve();O=Path(sys.argv[2]).resolve();F=sys.argv[3];O.mkdir(parents=True,exist_ok=True);assert not any(O.iterdir())
def load(p):return json.loads(p.read_text())
def sha(p):
 h=hashlib.sha256()
 with p.open('rb')as f:
  while b:=f.read(1024*1024):h.update(b)
 return h.hexdigest()
def digest(p):return dict(name=p.name,bytes=p.stat().st_size,md5=hashlib.md5(p.read_bytes()).hexdigest(),sha256=sha(p))
def esc(s):return html.escape(str(s),quote=True)
bm={n:load(W/n/'resultados.json')for n in ['historico-vs-r7','r7-vs-prepass','r7-vs-selectivo']};profiles={n:load(W/n/'resultados.json')for n in ['perfil-r7','perfil-prepass','perfil-selectivo']}
assert all(len(v['runs'])==6 and all(r['running']and r['elapsed_seconds']>=30 for r in v['runs'])for v in bm.values())
checks={}
for platform,n in [('linux',269),('wine',272)]:
 text=(W/f'tests-{platform}.log').read_text();assert 'test result: FAILED'not in text;count=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',text)));assert count==n;checks[platform]=count
assert 'Finished'in(W/'check-wasm.log').read_text();assert '60 real GL renders'in(W/'egl-portales.log').read_text()
eq=list(csv.DictReader((W/'equivalencia-final/comparison.csv').open()));assert len(eq)==48 and all(r['changed_pixels']=='0'and r['legacy_repeat_changed']=='0'for r in eq)
B=R/'target/release/autofact';binary=sha(B)
for group in ['pausa','estados']:
 d=load(W/f'{group}-linux/resultados.json');assert d['passed']and d['binary_sha256']==binary;checks[group+'-linux']=len(d['checks'])
vis=load(W/'visuales/resultados.json');assert vis['passed']and vis['binary_sha256']==binary and len(vis['cases'])==2
limits=['Sin optimización activa nueva: los prototipos no justifican sustituir la candidata r7. El pase selectivo sólo existe como herramienta opt-in AUTOFACT_R8_PREPASS=1, desactivada por defecto.','Referencia histórica recuperada byte-idéntica; r7 recompilada no es byte-idéntica al ELF r7 archivado. No confundir esa recompilación con la entrega anterior.','La caída histórica −6.54 % no se reproduce en las nuevas medianas del demo; no equivale a cierre estadístico ni a recuperación universal.','Tres muestras por grupo: dispersión y deriva visibles. Los porcentajes no prueban significación estadística ni se suman entre sesiones.','Mesa llvmpipe y tiempos serializados glFinish, no GPU física ni timestamps GPU. El modo submit puede cargar en HUD esperas anteriores.','Equivalencia:48 fixtures1920×1080 del FBO de escena, sin HUD; no todas las vistas, cargas, fases o hardware. Los vídeos nativos se capturan por separado.','Suite Wine no es Windows físico. No se repitieron pilotos nativos Windows/primera cadena ni progresión completa en esta auditoría.','Wasm compila; render WebGL en navegador no certificado. No se modificó el render web ni el formato de escena.','Las capturas nuevas usan fixtures aisladas, sin potencia. Prueban transporte visual y pausa, no costes/progresión.','Sin edificios añadidos, reglas o guardados cambiados. Alpha13 y partidas personales intactas; candidata r7 sigue experimental.']
state=dict(revision='r8-auditoria-rendimiento',experimental=True,new_candidate_released=False,active_optimization=False,diagnostic_binary_sha256=binary,references=load(W/'procedencia.json'),benchmarks=bm,profiles=profiles,checks=checks,equivalence=dict(cases=48,resolution=[1920,1080],target='scene FBO, world plus particles, no HUD',changed_pixels=0,repeat_changed_pixels=0,world_unchanged=True),native=vis,limits=limits,drive_folder_id=F)
css=''
for node in ast.parse((R/'scripts/package_transport_r6.py').read_text()).body:
 if isinstance(node,ast.Assign)and len(node.targets)==1 and isinstance(node.targets[0],ast.Name)and node.targets[0].id=='css':css=ast.literal_eval(node.value)
css+=' figure.gif img{max-width:1280px;margin:auto}.positive{color:#a6dcb0}.negative{color:#ffc178}.bar{background:#f0b45d;height:16px;border-radius:2px;min-width:2px}.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:16px}'
media=[]
def figure(p,caption):
 im=Image.open(p)
 if p.suffix=='.gif':assert im.size==(1280,720)and im.n_frames>1;raw=p.read_bytes();mime='image/gif'
 else:assert im.size==(1920,1080);buf=io.BytesIO();im.convert('RGB').save(buf,format='JPEG',quality=92,subsampling=0);raw=buf.getvalue();mime='image/jpeg'
 media.append(dict(source=p.relative_to(W).as_posix(),mime=mime,sha256=hashlib.sha256(raw).hexdigest(),size=list(im.size)))
 return '<figure class="'+('gif'if p.suffix=='.gif'else'still')+'"><img loading="lazy" width="'+str(im.width)+'" height="'+str(im.height)+'" src="data:'+mime+';base64,'+base64.b64encode(raw).decode()+'" alt="'+esc(caption)+'"><figcaption>'+esc(caption)+'</figcaption><button onclick="showNative(this)">Abrir al 100 %</button></figure>'
doc='<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Autofact r8 · Rendimiento medido</title><style>'+css+'</style></head><body><main><header><p class="badge">AUTOFACT R8 · AUDITORÍA DE RENDIMIENTO · EXPERIMENTAL</p><h1>Medir antes de activar.</h1><p>Referencia histórica recuperada. Perfil real de fábrica en marcha. Dos cambios de orden rechazados y dos pases de profundidad medidos. No se entrega un EXE nuevo ni se anuncia una mejora que los datos no sostienen.</p><div class="facts"><div class="fact"><strong>Referencia exacta</strong>SHA256 coincide con las tres muestras históricas «antes»</div><div class="fact"><strong>48 escenas</strong>1920×1080, cero diferencias en la prueba final</div><div class="fact"><strong>r7 conservada</strong>El experimento queda desactivado por defecto</div></div><p><a href="#capturas">Capturas y GIFs reales</a> · <a href="#mediciones">Muestras y resultados</a> · <a href="#archivo-historico'+F+'">Evidencia, fuentes y trazas en Drive</a></p></header>'
doc+='<section><h2>1. La referencia correcta, por fin comprobada</h2><p>Se reconstruyó y verificó el respaldo original. El ELF anterior a flujo4 tiene SHA256 <code>8db28b9930bff97fcc473282804fb27d86a32a38a44fda3ab11148ebf41d1876</code>, idéntico al de las tres muestras «antes» que originaron la caída del −6.5362 %. Aquellas ventanas fueron de unos <strong>8.08 segundos</strong>, según el JSON original, no de30 segundos.</p><p>Las comparaciones nuevas usan ventanas de30 segundos y calentamiento de3 segundos. La r7 recompilada tiene un hash distinto del ELF r7 archivado; se identifica como recompilación, no como binario byte-idéntico. La referencia histórica sí se recuperó byte a byte. Toda esa procedencia está documentada.</p><p class="note">Histórica→r7 recompilada: las medianas nuevas son prácticamente iguales. La caída original no se reproduce en este demo/entorno; eso no certifica recuperación universal ni permite sumar mejoras de sesiones distintas.</p></section>'
doc+='<section><h2>2. Dónde está el tiempo</h2><p>Perfil real de30 s por modo. El modo serializado inserta glFinish y altera el solapamiento: son tiempos de pared CPU+GL, no timestamps de GPU. Envío CPU puede incluir esperas de pases anteriores.</p><table><tr><th>Etapa</th><th>Mediana r7 recompilada</th><th>Proporción visual</th></tr>'
p0=profiles['perfil-r7']['modes']['serialized_finish']['stages_ms']
for key,label in [('update_ms','Simulación/actualización'),('scene_pack_ms','Preparar escena'),('instance_upload_ms','Subir instancias'),('shadow_ms','Sombras'),('world_ms','Mundo PBR'),('hud_cpu_ms','HUD CPU'),('hud_gl_ms','HUD GL')]:
 v=p0[key]['median'];doc+=f'<tr><td>{label}</td><td>{v:.3f} ms</td><td><div class="bar" style="width:{v/150*100:.2f}%"></div></td></tr>'
doc+='</table><p>En este demo el cuello de botella observado está en dibujar mundo y sombras, no en la simulación. Los97.8 ms de HUD en modo submit no son coste puro del HUD: incluyen espera pendiente.</p></section>'
doc+='<section id="mediciones"><h2>3. Qué pasó al medir</h2><table><tr><th>Comparación en marcha</th><th>Antes</th><th>Después</th><th>Medianas</th></tr>'
labels={'historico-vs-r7':'Referencia histórica → r7 recompilada','r7-vs-prepass':'r7 → pase de profundidad completo','r7-vs-selectivo':'r7 → pase selectivo de cuerpos grandes'}
for name,d in bm.items():doc+=f'<tr><td>{labels[name]}</td><td>{d["medians_observed_fps"]["before"]:.5f} FPS</td><td>{d["medians_observed_fps"]["after"]:.5f} FPS</td><td>{d["relative_median_percent"]:+.3f} %</td></tr>'
doc+='</table><p class="note"><strong>Decisión:</strong> pase completo rechazado por empeorar el rendimiento. Pase selectivo no activado: +1.38 % con variación temporal no establece una mejora robusta. No se cambia el umbral después de ver el resultado ni se anuncia una recuperación estadística.</p><details><summary>Ver las18 ventanas originales</summary><table><tr><th>Serie</th><th>Orden</th><th>Build</th><th>FPS</th><th>Segundos medidos</th></tr>'
for name,d in bm.items():
 for i,r in enumerate(d['runs']):doc+=f'<tr><td>{esc(name)}</td><td>{i+1}</td><td>{r["build"]}</td><td>{r["observed_frames_per_second"]:.5f}</td><td>{r["elapsed_seconds"]:.3f}</td></tr>'
doc+='</table></details><p>Sin compiladores ni otros pilotos durante cada medición. Misma cámara, viewport y cantidad de entidades dentro de cada serie; los mundos en marcha no son byte-idénticos entre arranques. No comparar FPS absolutos entre sesiones o equipos como si fueran el mismo ensayo.</p></section>'
doc+='<section><h2>4. Calidad antes que un número bonito</h2><table><tr><th>Hipótesis</th><th>Resultado</th><th>Decisión</th></tr><tr><td>Tres suelos al final</td><td>129 píxeles diferentes en42/48 escenas; máximo5 por escena.</td><td>Rechazado por no mantener equivalencia exacta.</td></tr><tr><td>Sólo terreno al final</td><td>339 píxeles diferentes en48/48 escenas; máximo12 por escena.</td><td>Rechazado. Se conserva el orden original.</td></tr><tr><td>Profundidad provisional completa</td><td>Escena idéntica, pero −6.88 % de mediana FPS.</td><td>Rechazado por coste.</td></tr><tr><td>Profundidad sólo de11 cuerpos grandes</td><td>Escena idéntica; +1.38 % observado.</td><td>Sólo diagnóstico opt-in; mejora robusta no demostrada.</td></tr></table><p>El pase probado usa profundidad provisional con offset positivo y después el pase original PBR con LESS y mismo orden. No reduce polígonos, luces, detalle, sombras ni resolución. La primera prueba A/B/A de presentación detectó una caducidad real de toast HUD en una repetición A→A; la comparación final aísla el FBO de escena, sin HUD, para no confundir reloj de pared con cambios de render. Se conservan los intentos y sus datos.</p></section>'
doc+='<section id="capturas"><h2>5. Capturas y grabaciones nuevas, no sólo texto</h2><p>Las capturas siguientes proceden de la ruta conservada por defecto del código final, con el experimento desactivado. Son pruebas aisladas de transporte, no progresión con costes. PNG originales1920×1080; en este HTML se embeben JPEG92 sin reducir píxeles. Los GIFs son recortes nativos1280×720 de grabaciones reales completas, sin interpolación.</p></section>'
for c in vis['cases']:
 name=('Horno'if c['kind']=='smelter'else'Ensambladora Mk.3');root=W/'visuales'/c['case'];doc+='<details class="case"'+(' open'if c['kind']=='smelter'else'')+'><summary>'+name+' · ruta conservada · este</summary>'
 for stage in c['stages']:
  label=stage['label'];doc+=f'<h3>{esc(label)}</h3><p>{stage["frames"]} muestras, {stage["duration_ms"]/1000:.2f} s de reproducción; silo {stage["stored_initial"]}→{stage["stored_final"]}. Estado QA previo a lectura de imagen, sin sincronía exacta estado/fotograma.</p>'
  doc+=figure(root/(label+'-real-1280.gif'),name+' · '+label+' · transporte real, ruta por defecto sin activar el prototipo.')
  doc+=figure(root/(label+'-marcha-1920.png'),name+' · '+label+' · ventana nativa1920×1080 en marcha.')
  doc+=figure(root/(label+'-pausa-1920.png'),name+' · '+label+' · pausa al finalizar, no sustituto del vídeo en marcha.')
 doc+='</details>'
doc+='<section><h2>6. Comparación exacta del render de escena</h2><p>Ejemplos de la matriz final: A=sin pase previo, B=prototipo selectivo. Ambos son FBOs reales1920×1080 de fixture, sin HUD; no son capturas de una partida ni vídeos. Cero píxeles diferentes en las48 parejas y en sus repeticiones A/B/A; World intacto y GL error0. Las96 imágenes completas y el CSV están en evidencia.</p></section>'
for name in ['w0-yaw0-night0-zoom3','w0-yaw0-night1-zoom3','w2-yaw2-night0-zoom1.25','w2-yaw3-night1-zoom3']:
 doc+='<details class="case"><summary>'+esc(name)+' · A y B</summary>'
 for mode in ['legacy','candidate']:doc+=figure(W/'equivalencia-final'/(name+'-'+mode+'.ppm'),name+' · '+('A, ruta conservada'if mode=='legacy'else'B, prototipo no promovido')+' · escena offscreen real, sin HUD; idéntica píxel a píxel.')
 doc+='</details>'
doc+='<section><h2>Regresiones ejecutadas sobre las fuentes finales</h2><table>'+''.join('<tr><th>'+esc(k)+'</th><td>'+str(v)+'</td></tr>'for k,v in checks.items())+'</table><p>Wasm compila; EGL60 de continuidad y equivalencia48 de escena pasan. Un microperfil CPU opt-in ignorado por plataforma. Las suites Wine son tests Rust, no pilotos Windows físicos ni partida nueva. Los dos casos visuales nuevos no sustituyen ni amplían toda la matriz r7.</p></section><section><h2>Límites y siguiente paso</h2><ul>'+''.join('<li>'+esc(v)+'</li>'for v in limits)+'</ul><p>El siguiente ensayo útil requiere perfilar en GPU física y contrastar el coste del shader de mundo en fábricas/cámaras distintas, no seguir optimizando el historial de cintas a ciegas. Sin una ganancia repetible, se conserva r7.</p></section><section><h2>Archivos y candidata conservada</h2><p><a href="#archivo-historico'+F+'">Fuentes, resultados, procedencia y evidencia r8</a>. Evidencia deduplicada sin pérdida: un índice mapea cada ruta original a bytes con SHA256. El ZIP incluye restaurador para recuperar exactamente todas las rutas; si hay partes, concatenarlas en orden antes de abrir.</p><p><a href="#archivo-historico">Candidata Windows r7 conservada, sin sustituir por otro EXE</a>. Extraer en carpeta nueva y usar Iniciar-candidata.cmd para aislar partidas.</p><p>Hash del binario diagnóstico final usado en los pilotos Linux: <code>'+binary+'</code>. No se distribuye como nueva candidata.</p></section></main><dialog id="native"><button onclick="document.getElementById(\'native\').close()">Cerrar</button><span id="native-label"></span><div class="native-scroll"><img id="native-image" alt=""></div></dialog><script>function showNative(b){const im=b.parentNode.querySelector("img"),d=document.getElementById("native");document.getElementById("native-image").src=im.src;document.getElementById("native-label").textContent=im.naturalWidth+" × "+im.naturalHeight+" px ·100 % ·desplázate";d.showModal()}</script></body></html>'
assert '<pre'not in doc and '```'not in doc and len(doc.encode())<99_000_000
(O/'Reporte_Autofact_R8.html').write_text(doc);state['embedded_media']=media
(O/'ESTADO_R8.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
(O/'LEEME_R8.md').write_text('''# Autofact r8 — auditoría, sin candidata nueva

Referencia histórica exacta recuperada y verificada. La comparación nueva de30s no reproduce la caída original en las medianas del demo; no cierra estadísticamente el problema ni certifica hardware. Se perfiló mundo/sombras y se rechazaron dos reordenaciones por píxeles y un pase completo por −6.88%. El selectivo dio +1.38% con variación; queda desactivado por defecto, sólo AUTOFACT_R8_PREPASS=1 para diagnóstico. No se entrega un EXE nuevo ni se sustituye r7/Alpha13.

Reporte HTML autocontenido con6GIFs reales1280×720 y20capturas/renderizaciones1920×1080 sin ampliar. Fixtures nativas y render de escena sin HUD claramente diferenciados. PNG originales y PPM de test en evidencia, junto con datos crudos e intentos descartados.

Evidencia deduplicada sin pérdida: concatenar .part01+.part02+... antes de abrir ZIP, verificar SHA256 de PAQUETES_R8.json. Dentro, INDICE_RUTAS.json mapea cada ruta original a un objeto SHA256 y RESTAURAR.py restaura los bytes originales. Fuentes y reporte son ZIP/HTML independientes. Recibos remotos por separado.
''')
# Sources: no generated directories.
source=O/'autofact-flujo4-r8-fuentes.zip'
with zipfile.ZipFile(source,'w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
 for p in sorted(R.rglob('*')):
  if p.is_file()and not any(v in p.relative_to(R).parts for v in ['target','.git','__pycache__']):z.write(p,'autofact/'+p.relative_to(R).as_posix())
records=[digest(source)]
# All new evidence, but not a redundant copy of the already backed-up 173MB historical ZIP.
# Every deduplicated byte remains recoverable through path map + SHA256 objects.
archive=O/'autofact-flujo4-r8-evidencia.zip';index=[];seen={}
restore='''from pathlib import Path
import json,hashlib,sys,shutil
root=Path(__file__).resolve().parent;out=Path(sys.argv[1]if len(sys.argv)>1 else "restaurado").resolve();out.mkdir(parents=True,exist_ok=True)
for r in json.loads((root/"INDICE_RUTAS.json").read_text()):
 p=(out/r["path"]).resolve();assert p.is_relative_to(out);src=root/r["object"];assert hashlib.sha256(src.read_bytes()).hexdigest()==r["sha256"];p.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(src,p);p.chmod(r["mode"])
print("Restored",len(json.loads((root/"INDICE_RUTAS.json").read_text())),"exact files")
'''
with zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED,compresslevel=6)as z:
 pairs=[(p.relative_to(W).as_posix(),p)for p in sorted(W.rglob('*'))if p.is_file()and p.name!='historico-flujo4.zip']+[('binarios/diagnostico-final-default-off',B)]
 for name,p in pairs:
  h=sha(p);obj='objetos/'+h
  if h not in seen:z.write(p,obj);seen[h]=p.stat().st_size
  index.append(dict(path=name,object=obj,sha256=h,bytes=p.stat().st_size,mode=stat.S_IMODE(p.stat().st_mode)))
 z.writestr('INDICE_RUTAS.json',json.dumps(index,ensure_ascii=False,indent=2));z.writestr('RESTAURAR.py',restore)
# Independently inspect every object once, then all path references.
with zipfile.ZipFile(archive)as z:
 assert z.testzip()is None
 for h,n in seen.items():raw=z.read('objetos/'+h);assert len(raw)==n and hashlib.sha256(raw).hexdigest()==h
 assert all(r['sha256']in seen for r in index)
whole=digest(archive)
if whole['bytes']>80_000_000:
 with archive.open('rb')as f:
  i=1
  while b:=f.read(80_000_000):p=O/(archive.name+f'.part{i:02}');p.write_bytes(b);records.append(digest(p));i+=1
 h=hashlib.sha256()
 for r in records:
  if '.part'in r['name']:h.update((O/r['name']).read_bytes())
 assert h.hexdigest()==whole['sha256']
else:records.append(whole)
records.extend(digest(O/n)for n in ['Reporte_Autofact_R8.html','ESTADO_R8.json','LEEME_R8.md'])
assert all(v['bytes']<100_000_000 for v in records)
manifest=dict(upload_files=records,evidence_reconstructed=whole,evidence_dedup=dict(original_paths=len(index),unique_objects=len(seen),original_bytes=sum(r['bytes']for r in index),unique_bytes=sum(seen.values()),all_object_hashes_and_zip_crc_verified=True),report_media=dict(gifs=sum(v['mime']=='image/gif'for v in media),stills=sum(v['mime']=='image/jpeg'for v in media),gifs_byte_identical=True,originals_native=True),remote_verification='Pending separate Drive metadata checks')
(O/'PAQUETES_R8.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n');print(json.dumps(manifest,ensure_ascii=False,indent=2))
