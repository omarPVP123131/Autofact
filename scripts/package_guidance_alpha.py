#!/usr/bin/env python3
"""Fail-closed alpha.10 desktop package tied to final native binary hashes."""
from pathlib import Path
import json,hashlib,re,zipfile,struct,io,base64,html
from PIL import Image
R=Path(__file__).resolve().parents[1];A=R/'pruebas-alpha10'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
load=lambda p:json.loads(p.read_text())
linux=R/'target/release/autofact';win=R/'target/x86_64-pc-windows-gnu/release/autofact.exe'
for name,count in [('pruebas-linux.txt',189),('pruebas-wine.txt',192)]:
 s=(A/name).read_text();assert 'test result: FAILED'not in s and sum(map(int,re.findall(r'test result: ok\. (\d+) passed; 0 failed;',s)))==count
assert not(A/'formato.txt').read_text().strip()
for name in ['check-sin-ventana.txt','check-cpu-windows.txt','compilacion-linux.txt','compilacion-windows.txt']:
 s=(A/name).read_text();assert 'Finished'in s and 'error:'not in s
primary=[('guia-linux-final',linux),('guia-wine-final',win),('guia-wine-cpu-final',win)]
reg=[('escala-wine-final',win,36,16),('puertos-linux-final',linux,16,6),('atlas-linux-final',linux,16,9)]
accepted={}
for folder,binary,count,nshots in [(f,b,24,10)for f,b in primary]+reg:
 d=load(A/folder/'resultados.json');assert d['passed']and d['binary_sha256']==sha(binary) and len(d['checks'])==count and len(d['screenshots'])==nshots and not(A/folder/'FALLO.txt').exists()
 for f in d['screenshots']:assert(A/folder/f).is_file()
 accepted[folder]=d
folder='hud-wine-cpu-final';d=load(A/folder/'resultados.json');assert d['passed']and d['binary_sha256']==sha(win)and d['screenshots']==7 and all(d['continuity'][k]for k in ['restart_restores_goal_and_destination','changed_save_copies_previous_bytes_to_bak','unchanged_save_preserves_backup']);accepted[folder]=d
folder='ciclo-wine-final';d=load(A/folder/'ventana-resultados.json');assert d['passed']and 'alpha.10'in d['version']and d['process_launches']==6 and d['opengl_windows_verified']==5 and d['cpu_windows_verified']==1;accepted[folder]=d
replay=load(A/'replay-comparado.json');assert replay['passed']and replay['current_platform_map_matches']==186 and replay['historical_observation_matches']==186 and replay['trace_matches']==8 and len(replay['intentional_generation_delta'])==13
assert sha(R/'releases/autofact-native-alpha.9-windows-x86_64.zip')=='1608ff46ef3476cfd18d376ec5bb42b71df32e41919c589f635ea707cb802dfc'
old=load(R/'pruebas-alpha9/estado.json')['source_sha256'];assert all(sha(R/p)==h for p,h in old.items()if p.startswith('crates/autofact-core/')or p=='crates/autofact-render/src/lib.rs')
sources=[]
for root in ['crates','vendor','scripts','.github']:sources.extend(p for p in(R/root).rglob('*')if p.is_file()and '__pycache__'not in p.parts)
sources.extend(R/p for p in ['Cargo.toml','Cargo.lock','LEEME_GUIA_ALPHA10.md','QA_AUTONOMO.md'])
state={'version':'0.9-native-alpha.10','windows_executable_sha256':sha(win),'linux_executable_sha256':sha(linux),'rust_linux_tests':189,'rust_windows_tests_under_wine':192,'new_unit_tests_since_alpha9':9,'guidance_checks_per_configuration':24,'guidance_configurations':[f for f,_ in primary],'guidance_process_launches':6,'guidance_screenshots':30,'guidance_sizes_tested':[[1600,1200],[800,600]],'guidance_requested_scale':150,'preview_types':['new smelter','new assembler Mk.1','belt','inserter','miner'],'known_preview_material':'initial assembler recipe CopperWire only; others unknown','receipts':'last recognised action, three-second UI lifetime; fresh build beam required; nonpersistent','gesture_capture_until_release':True,'accepted_evidence':list(accepted),'superseded_or_failed_attempts_not_accepted':sorted(p.name for p in A.iterdir()if p.is_dir()and p.name not in accepted),'replay_current_platform_matches':186,'replay_historical_observation_matches':186,'trace_matches':8,'historical_generated_vein_deltas':13,'core_simulation_rules_changed':False,'map_format_changed':False,'shared_session_lib_unchanged_from_alpha9':True,'alpha9_package_unchanged':True,'real_windows_verified':False,'physical_gpu_verified':False,'os_dpi_switching_verified':False,'remote_ci_executed':False,'player_qa_performed':False,'unattended_service_installed':False,'source_sha256':{p.relative_to(R).as_posix():sha(p)for p in sorted(sources)}}
(A/'estado.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
parts=['''<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Autofact · alpha.10 · orientación y feedback</title><style>*{box-sizing:border-box}body{margin:0;background:#0c151f;color:#e0eaf0;font:16px/1.65 system-ui,sans-serif}main{max-width:1040px;margin:auto;padding:38px 22px}h1{font-size:44px;line-height:1.1}h2{color:#ffc17d}section,figure{background:#14232e;border:1px solid #304758;border-radius:12px;padding:22px;margin:22px 0}figure{padding:12px}img{display:block;width:100%;border-radius:6px}figcaption{padding:12px;color:#f3c698}b,.tag{color:#7ee3d2}code{overflow-wrap:anywhere}small{color:#a4becc}li{margin:7px 0}</style><main><p class="tag">AUTOFACT · NATIVE DESKTOP · ALPHA.10</p><h1>Saber dónde estás.<br>Entender qué acabas de hacer.</h1><p>Indicador de destino fuera de vista, puertos antes de construir y confirmaciones breves de acciones. Aplicación nativa: estas imágenes proceden de ventanas reales, no de una maqueta web.</p><section><b>189 / 192</b> pruebas Rust · Linux / Windows-target bajo Wine<br><b>24 checks × 3 configuraciones</b> de orientación y feedback<br><b>6 procesos · 30 capturas</b> del piloto específico<br><b>186 estados · 8 trazas</b> iguales entre las plataformas actuales</section><h2>Un destino que no desaparece al alejar la cámara</h2><p>Flecha en el borde del área despejada si el destino queda fuera; rombo si está dentro. Distancia desde el ingeniero y clic para ver la zona, sin teletransporte. Sin destino activo se usa Base EV-07. La etiqueta no invade el radar y cede temporalmente el espacio a las confirmaciones.</p>''']
def figure(folder,file,title):
 im=Image.open(A/folder/file).convert('RGB');im.thumbnail((980,760));b=io.BytesIO();im.save(b,format='JPEG',quality=82)
 parts.append('<figure><img alt="'+html.escape(title)+'" src="data:image/jpeg;base64,'+base64.b64encode(b.getvalue()).decode()+'"><figcaption>'+html.escape(title)+' · captura nativa reducida.</figcaption></figure>')
figure('guia-wine-final','01-destino-fuera-de-vista.png','Destino a 48 celdas · escala 150 % · Windows PE/Wine/OpenGL Mesa')
figure('guia-wine-cpu-final','03-guia-compacta.png','Guía dentro de una ventana de 800×600 · escala efectiva 100 % · Windows PE/Wine/CPU')
parts.append('''<h2>Previsualización que explica conexiones, no que las inventa</h2><ul><li>Horno y ensambladora nueva: celdas E laterales y S de salida con la misma geometría que la simulación.</li><li>Cinta: dirección de transporte y celda de entrega; admite por cualquier cara si está vacía.</li><li>Brazo: recoge detrás y entrega delante. Extractor: obtiene material de la veta bajo su celda.</li><li>La tarjeta nombra el receptor existente. Solo se evalúa aceptación si el material previsto se conoce: Cable de la receta inicial de ensambladora. En los demás casos se indica material por evaluar.</li><li>Subterráneas emparejadas y otros tipos no reciben puertos ficticios. Aceptar ahora no garantiza caudal.</li></ul>''')
figure('guia-wine-final','04-vista-previa-este.png','Cinta aún sin colocar: S1 apunta al silo real, sin afirmar compatibilidad de un material desconocido')
parts.append('''<h2>Confirmar sin interrumpir</h2><p>Colocado, orientación actualizada, reorientado, desmontado y acción no completada. Son confirmaciones de la última acción reconocida, no un historial exhaustivo. Expiran también en pausa y no se guardan en la partida. La razón concreta de un rechazo sigue visible en la tarjeta de construcción.</p>''')
figure('guia-wine-final','06-colocacion-confirmada.png','Colocación real confirmada; el piloto mantiene pulsado sobre la tarjeta hasta que desaparece')
figure('guia-wine-final','07-desmontaje-confirmado.png','Desmontaje real confirmado, con marco sobre el punto afectado')
figure('guia-wine-final','09-error-confirmado.png','Construcción rechazada por falta de materiales: no se anuncia éxito ni se crea una entidad')
parts.append('''<h2>El fallo que encontró el piloto</h2><p>Al expirar una confirmación con el ratón aún pulsado, el botón mantenido podía llegar al mundo y colocar otra cinta. Se corrigió capturando el gesto UI hasta soltar físicamente el ratón. Una prueba unitaria retira la tarjeta entre frames; el piloto nativo la pulsa mientras existe, sostiene el botón hasta su desaparición y exige que no aparezca otra entidad.</p><p>También se corrigieron supuestos del piloto: dos botones legítimos Seguirme, tecla de órbita GPU U/Z, coordenada obsoleta de Fijar objetivo y capturas de ventanas Linux agrandadas fuera del display. El capturador ahora rechaza una ventana recortada. Los intentos anteriores se preservan separados de la evidencia final.</p><h2>QA ejecutado</h2><p>Orientación y feedback: Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU. Tres escalas y cuatro tamaños se repitieron en Wine/OpenGL mediante el piloto de escala. Regresiones: puertos con entrega productiva y atlas/juego en Linux; continuidad HUD y backup exacto en Wine/CPU; ciclo de vida en Wine/OpenGL y CPU.</p><p>El recorrido crea un destino lejano, vuelve al ingeniero, gira cámara (zoom en el diagnóstico CPU), previsualiza, gira/coloca/desmonta una cinta y rechaza construir sin inventario. Al terminar, el mapa vuelve a ser byte a byte idéntico al inicial. Reapertura: destino y escala restaurados, sin confirmaciones obsoletas. No cambió el core, Session compartido ni el formato de mapa. Replay: 186 estados/observaciones y ocho trazas iguales, conservando las trece diferencias históricas GENERATED/VEIN ya documentadas.</p><h2>Límites explícitos</h2><section><b>No certifica Windows real, GPU física, cambios de DPI ni rendimiento.</b><p>No se ejecutó CI remoto ni QA del jugador. No hay servicio permanente, observación de tu PC ni sincronización de partidas con Drive. El modo CPU sigue siendo diagnóstico 2D, no órbita 3D. Las confirmaciones muestran la última acción reconocida y la previsualización no cubre todos los materiales o receptores. Alpha.9 se mantiene intacta como alternativa.</p></section><small>Windows EXE SHA256: <code>'''+sha(win)+'''</code><br>Evidencia y fuentes: ESTADO.json · Reproducción: QA_AUTONOMO.md.</small></main></html>''')
(A/'INFORME_QA_ALPHA10.html').write_text(''.join(parts))
raw=win.read_bytes();pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[:2]==b'MZ'and raw[pe:pe+4]==b'PE\0\0'and struct.unpack_from('<H',raw,pe+4)[0]==0x8664 and struct.unpack_from('<H',raw,pe+24+68)[0]==2
name='autofact-native-alpha.10-windows-x86_64';members={'Autofact.exe':raw,'LEEME.md':(R/'LEEME_GUIA_ALPHA10.md').read_bytes(),'LEEME_ESCALA_ALPHA9.md':(R/'LEEME_ESCALA_ALPHA9.md').read_bytes(),'QA_AUTONOMO.md':(R/'QA_AUTONOMO.md').read_bytes(),'ESTADO.json':(A/'estado.json').read_bytes(),'INFORME_QA.html':(A/'INFORME_QA_ALPHA10.html').read_bytes(),'Iniciar-CPU.cmd':b'@echo off\r\nstart "" "%~dp0Autofact.exe" --cpu\r\n','pruebas/replay-comparado.json':(A/'replay-comparado.json').read_bytes()}
for folder in accepted:
 f='ventana-resultados.json'if folder.startswith('ciclo-')else'resultados.json';members['pruebas/'+folder+'/'+f]=(A/folder/f).read_bytes()
with zipfile.ZipFile(R/'releases/autofact-native-alpha.9-windows-x86_64.zip')as z:
 for p in z.namelist():
  if '/licencias/'in p and not p.endswith('/'):members['licencias/'+p.split('/licencias/',1)[1]]=z.read(p)
assert any(p.startswith('licencias/')for p in members)
members['SHA256SUMS.txt']=''.join(hashlib.sha256(b).hexdigest()+'  '+p+'\n'for p,b in sorted(members.items())).encode()
release=R/'releases'/(name+'.zip')
with zipfile.ZipFile(release,'w',zipfile.ZIP_DEFLATED,compresslevel=9)as z:
 for p,b in sorted(members.items()):z.writestr(name+'/'+p,b)
with zipfile.ZipFile(release)as z:
 assert z.testzip()is None
 for line in z.read(name+'/SHA256SUMS.txt').decode().splitlines():
  h,p=line.split('  ',1);assert hashlib.sha256(z.read(name+'/'+p)).hexdigest()==h
record={'path':release.relative_to(R).as_posix(),'size':release.stat().st_size,'md5':hashlib.md5(release.read_bytes()).hexdigest(),'sha256':sha(release),'verified_members':len(members)}
(A/'paquete-verificado.json').write_text(json.dumps(record,indent=2)+'\n');print(json.dumps(record))
