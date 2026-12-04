#!/usr/bin/env python3
"""Verified experimental candidate and full overlay on separately restored alpha13."""
from pathlib import Path
import json,hashlib,zipfile,re,io,base64,html
from PIL import Image
R=Path(__file__).resolve().parents[1];A=R/'pruebas-flujo4'
def load(p):return json.loads(p.read_text())
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def record(p):return {'path':p.relative_to(R).as_posix(),'bytes':p.stat().st_size,'md5':hashlib.md5(p.read_bytes()).hexdigest(),'sha256':sha(p)}
def zip_verify(p,members,prefix=''):
 members=dict(members);members['SHA256SUMS.txt']=''.join(hashlib.sha256(b).hexdigest()+'  '+n+'\n'for n,b in sorted(members.items())).encode()
 with zipfile.ZipFile(p,'w',zipfile.ZIP_DEFLATED,compresslevel=9)as z:
  for n,b in sorted(members.items()):z.writestr(prefix+n,b)
 with zipfile.ZipFile(p)as z:
  assert z.testzip()is None
  for line in z.read(prefix+'SHA256SUMS.txt').decode().splitlines():
   h,n=line.split('  ',1);assert hashlib.sha256(z.read(prefix+n)).hexdigest()==h
 return record(p)
stable=R/'releases/autofact-native-alpha.13-windows-x86_64.zip';assert sha(stable)=='7d5594d15f476cbaa605c0a8674e4b0f112a3a4b1c3593d105a7c42f62c2abe3'
base=load(R/'pruebas-alpha13/estado.json')['source_sha256'];assert all(sha(R/p)==h for p,h in base.items()if p.startswith('crates/autofact-core/'))
changed={p.relative_to(R).as_posix():sha(p)for p in (R/'crates').rglob('*')if p.is_file()and (p.relative_to(R).as_posix()not in base or sha(p)!=base[p.relative_to(R).as_posix()])}
bins={'linux':sha(R/'target/release/autofact'),'wine':sha(R/'target/x86_64-pc-windows-gnu/release/autofact.exe')}
oldbins=load(A/'binarios-antes-ajuste-etiqueta.json')
tests={};newgame={};matrix={};routes={}
for k in bins:
 s=(A/('pruebas-'+k+'-final.txt')).read_text();assert 'test result: FAILED'not in s;tests[k]=sum(int(n)for n in re.findall(r'test result: ok\. (\d+) passed',s))
 newgame[k]=load(A/('partida-'+k+'-final')/'resultados.json');matrix[k]=load(A/('estados-'+k)/'resultados.json');routes[k]=load(A/('rutas-'+k)/'resultados.json')
 assert newgame[k]['passed'] and len(newgame[k]['checks'])==31 and newgame[k]['merge_entries_seen']==['North','West']
 assert newgame[k]['binary_sha256']==oldbins['target/release/autofact'if k=='linux'else'target/x86_64-pc-windows-gnu/release/autofact.exe']
 for d in [matrix[k],routes[k]]:assert d['passed']and d['binary_sha256']==bins[k]
 assert len(routes[k]['checks'])==35
assert tests=={'linux':241,'wine':244}
bench={name:load(A/('rendimiento-'+name)/'resultados.json')for name in ['pausa','marcha']}
for b in bench.values():
 assert all(v['binary_sha256']==(bins['linux']if v['build']=='after'else sha(R/'target/release/autofact-antes-flujo4'))for v in b['runs'])
limits=['Windows GNU executed under Wine; no physical Windows/GPU/DPI certification.','Belt presentation intentionally delayed one fixed tick (50 ms), not extrapolated; simulation, saves and transport priorities unchanged.','Entry inference uses before/after belt samples when one released feeder matches; ambiguous/imported/non-belt cases fall back to static path. This is not persistent item identity or a full event log.','3D machine lights mean current prerequisites, not guaranteed throughput; global pause is cyan instead of running green.','New-game passes (31 each) precede final compact-label and rotated-loaded-belt cache invalidation fixes. Final 241/244 tests, matrix and 35-route checks each use exact final candidate binaries. Hashes are separate, not presented as one build.','Mesa software frame-counter benchmark only, no GPU timer-query or latency percentiles. Basic bridge in both final builds; detailed motion telemetry is opt-in and disabled in the final comparison. No zero-cost guarantee.','Night is improved ambient readability, still deliberately dark away from lamps.','Final running Mesa benchmark still approximately -6.5 percent median; performance goal remains open. No complete research/progression/fun or player QA. CPU 2D diagnostic does not get GLSL changes or the new 3D belt interpolation.','First OS pilot stopped because its parser assumed a BACKPACK line for an empty inventory; game intentionally omits it. Parser corrected, both new-game reruns passed. Initial unit-test power fixture was inside EV07 supply, fixed to a remote site.']
closeup=load(A/'detalle-final/resultados.json');assert closeup['passed']and closeup['binary_sha256']==bins['linux']
state={'continued_game_on_final_binary':closeup,'stage':'factory_flow_4_experimental_candidate_not_alpha14','date':'2026-11-26','tests':tests,'candidate_binary_sha256':bins,'new_game_evidence':newgame,'final_state_matrix':{k:{'checks':v['checks'],'binary_sha256':v['binary_sha256']}for k,v in matrix.items()},'final_route_checks':{k:len(v['checks'])for k,v in routes.items()},'benchmarks':bench,'changed_sources_vs_alpha13':changed,'core_changed':False,'stable_alpha13_unchanged':True,'geometry_changed_vs_environment3':False,'extra_render_passes':0,'extra_textures':0,'instance_packet_changed':False,'limits':limits}
(A/'ESTADO.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
parts=['''<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Autofact · fábrica en movimiento</title><style>*{box-sizing:border-box}body{margin:0;background:#171a18;color:#e1e4d9;font:16px/1.65 system-ui,sans-serif}main{max-width:1080px;margin:auto;padding:36px 22px}h1{font-size:46px;line-height:1.1}h2{color:#efb46d}section,figure{background:#232722;border:1px solid #4d5145;padding:22px;margin:24px 0}figure{padding:10px}img{display:block;width:100%}figcaption{padding:10px;color:#d9caaa}b,.tag{color:#9bcead}code{overflow-wrap:anywhere}li{margin:7px 0}table{width:100%;border-collapse:collapse}td,th{padding:10px;text-align:left;border-bottom:1px solid #4d5145}</style><main><p class="tag">AUTOFACT · CANDIDATA EXPERIMENTAL DE PULIDO · NO ALPHA.14</p><h1>Que el flujo se vea.<br>Que las máquinas no mientan.</h1><p>Se completan las cuatro tareas propuestas: continuidad visual de materiales, estados operativos, noche/orientación y una partida nueva hasta ampliar la primera cadena. Se conserva la maquinaria pesada y el entorno de la pasada anterior. Sin edificios, reglas económicas ni recursos nuevos.</p><section><b>241 / 244</b> pruebas Rust finales · Linux / Windows GNU bajo Wine<br><b>31 comprobaciones de partida nueva × 2 plataformas</b><br><b>35 comprobaciones de rutas × 2 plataformas en la candidata final</b><br>Revisión nativa de estados y noche, con capturas y GIF de la aplicación real. Core y ZIP estable alpha.13 intactos.</section><h2>1 · Materiales: continuidad sin inventar entregas</h2><p>Los objetos 3D interpolan las muestras de simulación con un retraso visual de un tick (50 ms). No se extrapolan hacia un receptor lleno. Al transferirse entre cintas, el objeto termina de recorrer la cinta anterior antes de aparecer en la siguiente, evitando la doble llegada. Las fusiones recuerdan el lado de entrada cuando la observación identifica un único alimentador compatible; al girar una cinta cargada se invalida la orientación vieja.</p><p>La partida nativa observó entradas <b>desde el oeste y desde el norte</b> en la misma fusión. No cambia el transporte del core ni la prioridad de entrada. Importaciones, llegadas no identificables o de otros mecanismos usan la trayectoria estática: no se está prometiendo identidad persistente de cada objeto ni animación perfecta de todos los casos de brazos/subterráneas.</p>''']
def figure(folder,file,title,gif=False):
 p=A/folder/file
 if gif:raw=p.read_bytes();mime='image/webp'if p.suffix=='.webp'else'image/gif'
 else:
  im=Image.open(p).convert('RGB');im.thumbnail((1080,850));b=io.BytesIO();im.save(b,'JPEG',quality=84);raw=b.getvalue();mime='image/jpeg'
 parts.append('<figure><img alt="'+html.escape(title)+'" src="data:'+mime+';base64,'+base64.b64encode(raw).decode()+'"><figcaption>'+html.escape(title)+'</figcaption></figure>')
figure('detalle-final','02-flujo-nativo.webp','Candidata final: continuación de la fábrica construida desde cero. Grabación nativa de cerca, recortada/comprimida, sin fotogramas generados. Tiempos y recorte guardados.',True)
parts.append('<h2>2 · Movimiento y estados fieles</h2><p>El minero ya no taladra sin energía o estando detenido. El ventilador del horno y el cabezal de la ensambladora conservan su fase al parar, sin seguir girando ni saltar a una posición de reposo. El laboratorio deja de girar cuando no investiga. Las condiciones de salida usan las capacidades reales: horno 8; ensambladora 10 y tamaño del próximo lote, no un umbral visual fijo de seis.</p><table><tr><th>Luz 3D</th><th>Significado</th></tr><tr><td>Verde</td><td>Requisitos para procesar disponibles; no garantiza caudal</td></tr><tr><td>Cian tenue</td><td>Requisitos disponibles, pero simulación global pausada</td></tr><tr><td>Gris</td><td>Detenida manualmente</td></tr><tr><td>Azul</td><td>Sin suministro eléctrico</td></tr><tr><td>Ámbar</td><td>Faltan insumos, recurso o proyecto</td></tr><tr><td>Rojo</td><td>Salida llena/bloqueada</td></tr></table><p>Los avisos con letras existentes siguen explicando la causa sin depender solo del color; no se añaden paneles permanentes ni una nube nueva de etiquetas. La comprobación de parada/reactivación usa el inspector real y verifica que el reloj mecánico quede congelado y luego avance.</p>')
figure('estados-linux','01-requisitos-dia.png','Candidata final Linux: primera fila lista / sin mineral / salida llena; segunda fila parada manual / ensambladora con espacio / ensambladora llena.')
figure('estados-wine','03-sin-energia.png','Candidata final Windows bajo Wine: máquina fuera de red; aviso E!, estado sin energía y mecánica inmóvil.')
parts.append('<h2>3 · Noche y orientación</h2><p>Se eleva moderadamente la luz ambiental hemisférica y el relleno nocturno, sin nuevos focos, pases ni muestras de textura. El suelo conserva lectura fuera de la linterna, pero la noche no se convierte en día.</p><p>La señal de destino separa dos cosas antes confundidas: limitar una flecha para evitar el HUD y tener el destino fuera del viewport. A 100/125/150 % se prueba que una señal desplazada no afirme que el destino está fuera de pantalla. Una revisión visual detectó que el primer texto era demasiado largo a 150 %; se acortó en la candidata final.</p>')
figure('estados-linux','02-requisitos-noche.png','Noche nativa de la candidata final: contraste entre calor de los hornos y ambiente más legible; sigue habiendo oscuridad.')
figure('estados-wine','04-noche-150-etiqueta-final.png','Texto compacto final a 150 % bajo Windows/Wine: la flecha puede estar desplazada sin declarar el destino fuera de vista.')
parts.append('<h2>4 · Partida nueva, no demo preparada</h2><p>En Linux y Windows/Wine se pulsó <b>Nueva partida</b> por entrada real del sistema operativo. Energía y vetas activas. Sin importar una fábrica, cambiar a sandbox, conceder inventario ni teletransportar al ingeniero.</p><ol><li>Inicio con 36 placas de hierro, silo y poste iniciales.</li><li>Construcción de un minero, un horno y seis cintas: coste exacto 26 placas; quedan 10.</li><li>La primera cadena entrega al menos ocho placas al silo.</li><li>Ampliación con un segundo minero y dos cintas hacia una entrada lateral: se gastan las diez placas restantes.</li><li>La cadena ampliada sigue entregando; se observan ambas entradas, se detiene/reactiva el horno, se revisa día/noche a 100/150 %, se guarda y se reabre en otro proceso.</li></ol>')
figure('partida-linux-final','03-primera-produccion.png','Primera producción real: la cadena funciona en modo costo; todavía quedan las diez placas para ampliar.')
figure('partida-wine-final','04-ampliacion.png','Ampliación construida con los recursos iniciales, también en Windows/Wine. No se alteró el balance para facilitar la prueba.')
parts.append('<section><b>Qué permite concluir esta prueba</b><p>El recorrido inicial y la ampliación son realizables con el inventario normal, se conserva la posición del ingeniero y la fábrica sobrevive al reinicio. La entrada lateral y las paradas son observables. La vista general sigue haciendo pequeñas las máquinas en una plataforma inicial amplia: es útil para orientarse, no para evaluar de cerca cada entrega.</p><p>Los tiempos de unos cinco minutos por piloto incluyen muchas pausas y automatización lenta de teclado/ratón. <b>No son una medición del ritmo humano, retención ni diversión.</b> No se recorrió toda la investigación. La ampliación aumenta extracción, pero no se afirma que aumente el caudal si el horno es el cuello de botella.</p></section><h2>Rendimiento: pausa y marcha</h2><table><tr><th>Escenario Mesa software</th><th>Antes</th><th>Después</th><th>Δ mediana</th></tr>')
for name,b in bench.items():
 m=b['medians_observed_fps'];parts.append(f'<tr><td>{"Pausa"if name=="pausa"else"En marcha"}</td><td>{m["before"]:.2f} fps</td><td>{m["after"]:.2f} fps</td><td>{b["relative_median_percent"]:+.1f}%</td></tr>')
parts.append('</table><section><b>Rendimiento no cerrado</b><p>La comparación final en marcha sigue mostrando alrededor de −6,5 % de mediana en este entorno Mesa software. Hacer opcional la telemetría mejoró la equivalencia de la comparación, pero no eliminó esa diferencia. No se presenta como costo cero ni se reemplaza la versión estable con esta candidata. La pausa es una carga distinta y su resultado no compensa automáticamente la regresión en marcha.</p></section><p>Seis ventanas reales alternadas por escenario; 3 s de calentamiento y 8 s medidos por muestra. Misma cámara, viewport y número de entidades. El escenario en marcha ejercita los nuevos historiales de movimiento. No se compila ni ejecuta otra prueba a la vez. La telemetría detallada de movimiento es ahora opcional y está desactivada en ambas mediciones finales. Una comparación preliminar con distinto volumen de observación dio −6,5 % en marcha; se conserva, no se oculta ni se mezcla con esta comparación final. La repetición controlada mantiene una diferencia semejante: no se atribuye todo a la telemetría.</p><p>Son contadores de fotograma con Mesa llvmpipe por CPU en un entorno remoto, <b>no FPS esperados en tu PC</b>. No son tiempos GPU ni percentiles de latencia; no garantizan cero pérdida en otra máquina o una fábrica masiva. Mismo total de geometría que entorno3 (42 097 vértices / 54 795 índices), sin pases/texturas adicionales; sí existe un coste CPU/memoria del historial por cinta.</p><h2>Trazabilidad de builds</h2><p>Las dos partidas nuevas completas corresponden a una build anterior al último ajuste del texto y a la invalidación del historial al girar cintas cargadas. Ambos cambios tienen pruebas unitarias. Después también se hizo opcional la observación detallada de QA, sin alterar la simulación. La candidata final repite toda la suite Rust, la matriz nativa de estados y 35 verificaciones de rutas/producción por plataforma. No se mezclan los hashes: cada evidencia registra el suyo en ESTADO.json. No se volvió a ejecutar toda la construcción inicial desde cero sobre la última build; sí se cargó esa misma fábrica, se comprobó producción adicional y se grabó el detalle sobre el binario final.</p><h2>Límites</h2><ul>')
for t in limits:parts.append('<li>'+html.escape(t)+'</li>')
parts.append('</ul><h2>Candidata y respaldo</h2><p>Se prepara un ZIP Windows independiente, identificado como experimental, con lanzador que usa <code>partidas-candidata</code> junto al ejecutable. Extraer en otra carpeta y abrir <code>Iniciar-candidata.cmd</code>, no sustituir alpha.13. El modo CPU es diagnóstico y no representa este pulido 3D.</p><p>El respaldo de fuentes es un overlay completo contra el respaldo alpha.13: incluye todos los cambios industriales acumulados y esta pasada, scripts, evidencias y binarios exactos; no necesita encadenar deltas anteriores.</p><small>Linux candidato SHA256: <code>'+bins['linux']+'</code><br>Windows candidato SHA256: <code>'+bins['wine']+'</code></small></main></html>')
(A/'REVISION_FLUJO4.html').write_text(''.join(parts))
readme='''# Autofact · candidata experimental de pulido de flujo 4

NO es alpha.14 ni reemplaza alpha.13 estable. Conserva la versión interna histórica.

## Abrir sin tocar tus partidas estables
1. Extrae este ZIP en una carpeta NUEVA.
2. Abre `Iniciar-candidata.cmd`. Guarda exclusivamente en `partidas-candidata` junto al ejecutable.
3. Elige Nueva partida. No copies tu único save ni ejecutes directamente el EXE para esta prueba: el lanzador es el que aísla la ruta de datos.

El modo 3D usa OpenGL. `Iniciar-diagnostico-CPU.cmd` es solo alternativa diagnóstica 2D; no contiene estos shaders/interpolación 3D.

## Qué mirar cuando quieras jugarla
- Primera cadena: minero → cintas → horno → silo; curvas y entrada lateral sin doble llegada.
- Parar/reactivar una máquina: gris manual; verde requisitos listos; cian pausa global; azul sin energía; ámbar falta de requisito; rojo salida.
- Día/noche con L y UI 100/150 %. La señal no debe declarar fuera de vista solo por apartarse del HUD.
- Guardar, cerrar y continuar. Conserva siempre una copia separada de tu partida original.

No se exige QA del jugador ahora. Informe con capturas: REVISION_FLUJO4.html. Resultados: ESTADO.json. Windows probado bajo Wine, no Windows físico ni GPU real. La medición Mesa software NO certifica cero pérdida de rendimiento. No se ha certificado progresión completa ni diversión.
'''
(A/'LEEME_CANDIDATA.md').write_text(readme)
for file in ['PULIDO_VISUAL.md','diseno/DIRECCION_INDUSTRIAL.md']:
 p=R/file;txt=p.read_text();heading='## Flujo 4 — movimiento, estados y partida nueva'
 if heading not in txt:p.write_text(txt+'\n\n'+heading+'\n\nSe implementó interpolación 3D de cintas con un tick de demora, inferencia conservadora de entradas laterales y relojes mecánicos que se congelan al detenerse. Estados según requisitos/capacidades reales, luz nocturna ambiental y etiqueta que diferencia viewport de margen HUD. Partidas nuevas reales Linux/Wine hasta primera ampliación: 31 checks cada una. Candidata final: 241/244 Rust, matriz nativa y 35 rutas cada plataforma. Los últimos ajustes de etiqueta/rotación se validan en la candidata final; hashes separados de las partidas nuevas anteriores. Core/saves/release estable sin cambios. Informe: `pruebas-flujo4/REVISION_FLUJO4.html`. No alpha.14, sin certificación GPU física/costo cero ni diversión.\n')
 if file=='PULIDO_VISUAL.md'and not txt.startswith('> **PASADA VIGENTE: FLUJO 4.**'):p.write_text('> **PASADA VIGENTE: FLUJO 4.** Ver `pruebas-flujo4/REVISION_FLUJO4.html`; candidata experimental, no alpha.14. Estados inferiores históricos.\n\n'+p.read_text())
# Portable candidate, isolated launchers and existing licenses.
candidate={'Autofact-experimental.exe':(R/'target/x86_64-pc-windows-gnu/release/autofact.exe').read_bytes(),'LEEME.md':readme.encode(),'REVISION_FLUJO4.html':(A/'REVISION_FLUJO4.html').read_bytes(),'ESTADO.json':(A/'ESTADO.json').read_bytes()}
for name,arg in [('Iniciar-candidata.cmd',''),('Iniciar-diagnostico-CPU.cmd',' --cpu')]:candidate[name]=('@echo off\r\nset "AUTOFACT_DATA_DIR=%~dp0partidas-candidata"\r\nif not exist "%AUTOFACT_DATA_DIR%" mkdir "%AUTOFACT_DATA_DIR%"\r\nstart "" "%~dp0Autofact-experimental.exe"'+arg+'\r\n').encode()
with zipfile.ZipFile(stable)as z:
 for p in z.namelist():
  if '/licencias/'in p and not p.endswith('/'):candidate['licencias/'+p.split('/licencias/',1)[1]]=z.read(p)
assert any(n.startswith('licencias/')for n in candidate)
C=R/'respaldos/autofact-candidata-flujo4-windows-x86_64.zip';crec=zip_verify(C,candidate,'autofact-candidata-flujo4/')
# Complete source overlay and all new evidence (including rejected attempts).
members={p:(R/p).read_bytes()for p in changed}
for folder in ['pruebas-flujo4','diseno/referencias-industriales']:
 for p in (R/folder).rglob('*'):
  if p.is_file():members[p.relative_to(R).as_posix()]=p.read_bytes()
for p in ['scripts/package_factory_flow.py','scripts/review_factory_flow.py','scripts/review_machine_states.py','scripts/review_flow_closeup.py','scripts/benchmark_factory_flow.py','scripts/native_pilot.py','scripts/test_native_route_order.py','PULIDO_VISUAL.md','diseno/DIRECCION_INDUSTRIAL.md','Cargo.toml','Cargo.lock']:
 members[p]=(R/p).read_bytes()
for name,path in [('experimental-bin/linux/autofact',R/'target/release/autofact'),('experimental-bin/windows/Autofact.exe',R/'target/x86_64-pc-windows-gnu/release/autofact.exe'),('benchmark-before/autofact',R/'target/release/autofact-antes-flujo4'),('experimental-bin/windows/native_window_resize.exe',R/'target/x86_64-pc-windows-gnu/debug/examples/native_window_resize.exe')]:members[name]=path.read_bytes()
members['LEEME_RESTAURACION.txt']=('Restaurar el respaldo completo alpha.13 en carpeta SEPARADA, superponer estas fuentes completas. No requiere deltas industriales previos. No tocar saves ni releases estables. No es alpha.14.\nCandidata binaria y limitaciones: pruebas-flujo4/REVISION_FLUJO4.html y ESTADO.json.\n').encode()
D=R/'respaldos/autofact-flujo4-delta-con-evidencia.zip';drec=zip_verify(D,members)
parts=[]
if D.stat().st_size>100_000_000:
 with D.open('rb')as source:
  i=1
  while True:
   raw=source.read(80*1024*1024)
   if not raw:break
   part=D.with_name(D.name+f'.part{i:02d}');part.write_bytes(raw);parts.append(record(part));i+=1
 h=hashlib.sha256()
 for entry in parts:
  with (R/entry['path']).open('rb')as f:
   while chunk:=f.read(1024*1024):h.update(chunk)
 assert h.hexdigest()==drec['sha256']
(A/'paquetes-verificados.json').write_text(json.dumps({'candidate':crec,'source_overlay':drec,'source_overlay_parts':parts,'report':record(A/'REVISION_FLUJO4.html')},ensure_ascii=False,indent=2)+'\n');print((A/'paquetes-verificados.json').read_text())
