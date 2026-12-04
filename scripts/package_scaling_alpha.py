#!/usr/bin/env python3
"""Fail-closed alpha.9 package. Only named accepted evidence, exact executable hashes."""
from pathlib import Path
import json,hashlib,zipfile,re,struct,io,base64,html
from PIL import Image
R=Path(__file__).resolve().parents[1];A=R/'pruebas-alpha9'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
load=lambda p:json.loads(p.read_text())
linux=R/'target/release/autofact';win=R/'target/x86_64-pc-windows-gnu/release/autofact.exe'
for name,count in [('pruebas-linux.txt',180),('pruebas-wine-final.txt',183)]:
 s=(A/name).read_text();assert 'test result: FAILED'not in s and sum(map(int,re.findall(r'test result: ok\. (\d+) passed; 0 failed;',s)))==count
assert not(A/'formato.txt').read_text().strip()
for name in ['check-sin-ventana.txt','check-cpu-windows.txt','compilacion-linux.txt','compilacion-windows.txt']:
 s=(A/name).read_text();assert 'Finished'in s and 'error:'not in s
scales=[('escala-linux-03',linux),('escala-wine-03',win),('escala-wine-cpu',win)];reg=[('puertos-linux',linux),('atlas-linux',linux),('ux-wine',win)];accepted={}
for folder,binary in scales+reg:
 d=load(A/folder/'resultados.json');assert d['passed']and d['binary_sha256']==sha(binary) and not(A/folder/'FALLO.txt').exists()
 assert len(d['checks'])==(36 if folder.startswith('escala-')else 16)
 assert len(d['screenshots'])==(16 if folder.startswith('escala-')else 6 if folder.startswith('puertos-')else 9 if folder.startswith('atlas-')else 5)
 for f in d['screenshots']:assert(A/folder/f).is_file()
 accepted[folder]=d
for folder in ['ciclo-linux','ciclo-wine']:
 d=load(A/folder/'ventana-resultados.json');assert d['passed']and 'alpha.9'in d['version']and d['process_launches']==6 and d['opengl_windows_verified']==5 and d['cpu_windows_verified']==1;accepted[folder]=d
replay=load(A/'replay-comparado.json');assert replay['passed']and replay['current_platform_map_matches']==186 and replay['historical_observation_matches']==186 and replay['trace_matches']==8 and len(replay['intentional_generation_delta'])==13
assert sha(R/'releases/autofact-native-alpha.8-windows-x86_64.zip')=='7c7adf94a5da6800ae923c7d17e4e05126ed73bc0de2b87af36d9577bb9b52df'
assert sha(R/'releases/autofact-native-alpha.7-windows-x86_64.zip')=='9992bc9b1c3b50911119373a51f754a05fb9cb6b0533c30ae5584ad087180aa8'
old=load(R/'pruebas-alpha8/estado.json')['source_sha256'];assert all(sha(R/p)==h for p,h in old.items()if p.startswith('crates/autofact-core/'))
sources=[]
for root in ['crates','vendor','scripts','.github']:
 sources.extend(p for p in(R/root).rglob('*')if p.is_file()and '__pycache__'not in p.parts)
sources.extend(R/p for p in ['Cargo.toml','Cargo.lock','LEEME_ESCALA_ALPHA9.md','QA_AUTONOMO.md'])
state={'version':'0.9-native-alpha.9','windows_executable_sha256':sha(win),'linux_executable_sha256':sha(linux),'rust_linux_tests':180,'rust_windows_tests_under_wine':183,'new_unit_tests_since_alpha8':7,'global_ui_scale_percent':[100,125,150],'requested_scale_auto_fit':True,'minimum_logical_work_area':[800,600],'scale_sizes_verified':[[1600,1200],[1100,820],[800,600],[640,480]],'scale_checks_per_configuration':36,'scale_configurations':[f for f,_ in scales],'scale_process_launches':9,'scale_screenshots':48,'scale_implementation':'shared logical raster/UI hit transform; world camera remains physical; nearest-neighbour sampling','preferences':'independent checked UI_SCALE 1 extension; legacy and corrupt scale tested','accepted_evidence':list(accepted),'failed_attempts_not_accepted':['escala-linux','escala-linux-02','escala-wine','escala-wine-02','pruebas-wine.txt','pruebas-wine-secuenciales.txt'],'additional_native_regression':[f for f,_ in reg]+['ciclo-linux','ciclo-wine'],'replay_current_platform_matches':186,'replay_historical_observation_matches':186,'trace_matches':8,'historical_generated_vein_deltas':13,'core_simulation_rules_changed':False,'map_format_changed':False,'real_windows_verified':False,'physical_gpu_verified':False,'os_dpi_switching_verified':False,'remote_ci_executed':False,'player_qa_performed':False,'unattended_service_installed':False,'alpha8_package_unchanged':True,'source_sha256':{p.relative_to(R).as_posix():sha(p)for p in sorted(sources)}}
(A/'estado.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
parts=['''<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Autofact · alpha.9 · escala general</title><style>*{box-sizing:border-box}body{margin:0;background:#0c151f;color:#e0eaf0;font:16px/1.65 system-ui,sans-serif}main{max-width:1040px;margin:auto;padding:38px 22px}h1{font-size:46px;line-height:1.1;margin:14px 0 24px}h2{color:#ffc17d}section,figure{background:#14232e;border:1px solid #304758;border-radius:12px;padding:22px;margin:22px 0}figure{padding:12px}img{display:block;width:100%;border-radius:6px}figcaption{padding:12px;color:#f3c698}b,.tag{color:#7ee3d2}table{border-collapse:collapse;width:100%}td,th{padding:9px;text-align:left;border-bottom:1px solid #304758}code{overflow-wrap:anywhere}small{color:#a4becc}li{margin:7px 0}</style><main><p class="tag">AUTOFACT · NATIVE DESKTOP · ALPHA.9</p><h1>Una interfaz más grande.<br>El mismo mundo.</h1><p>Escala general de 100, 125 y 150 %, con clics alineados y preferencia persistida. No es una réplica web: las capturas proceden de las ventanas reales del juego.</p><section><b>180 / 183</b> pruebas Rust · Linux / Windows-target bajo Wine<br><b>36 checks × 3 configuraciones</b> · escalado, ratón, cámara, ventanas y persistencia<br><b>9 procesos · 48 capturas</b> del piloto de escala<br><b>186 estados · 8 trazas</b> iguales entre las plataformas actuales</section><h2>Escalado de verdad, no solo letras</h2><p>Paneles, botones, iconos y texto se dibujan en un mismo espacio lógico. El puntero usa la transformación inversa. La selección de celdas y la cámara del mundo mantienen coordenadas físicas.</p>''']
def figure(folder,file,title):
 im=Image.open(A/folder/file).convert('RGB');im.thumbnail((980,760));b=io.BytesIO();im.save(b,format='JPEG',quality=82)
 parts.append('<figure><img alt="'+html.escape(title)+'" src="data:image/jpeg;base64,'+base64.b64encode(b.getvalue()).decode()+'"><figcaption>'+html.escape(title)+' · captura nativa reducida, no mockup.</figcaption></figure>')
figure('escala-wine-03','ajustes-150.png','Ajustes a 150 % · Windows PE/Wine/OpenGL Mesa · ventana interior 1600×1200')
figure('escala-wine-03','hud-150.png','HUD a 150 % · la fábrica conserva su proyección mientras aumenta la interfaz')
parts.append('''<h2>Ventanas pequeñas sin perder los controles</h2><p>La escala solicitada se limita para conservar un área lógica de 800×600. Ajustes muestra la escala efectiva; agrandar la ventana recupera la solicitada. En ventanas diminutas los textos necesariamente se reducen: acceso no equivale a comodidad.</p><table><tr><th>Ventana interior</th><th>Solicitada</th><th>Efectiva</th></tr><tr><td>1600×1200</td><td>150 %</td><td>150 %</td></tr><tr><td>1100×820</td><td>150 %</td><td>137 %</td></tr><tr><td>800×600</td><td>150 %</td><td>100 %</td></tr><tr><td>640×480</td><td>150 %</td><td>80 %</td></tr></table><ul><li>Inventario compacto: materiales fijos y lista desplazable de recetas, edificios y tareas.</li><li>Ajustes desplazables, con cerrar fijo y todos los filtros alcanzables.</li><li>Mapa con acciones dentro de la ventana y páginas para los doce marcadores cuando hace falta.</li><li>HUD compacto y avisos paginados según altura.</li><li>El diagnóstico CPU también redimensiona ahora el framebuffer real.</li></ul>''')
figure('escala-wine-cpu','inventario-800.png','Inventario compacto a 800×600 · Windows PE/Wine/CPU · último edificio alcanzado con rueda real')
figure('escala-wine-03','mapa-640.png','Mapa a 640×480 · escala efectiva 80 % · botones de marcador dentro de la ventana')
parts.append('''<h2>QA ejecutado</h2><p>El piloto hizo clic en las tres escalas, comparó rectángulos y píxeles, comprobó pausa y selección física de un horno, desplazó ajustes e inventario, creó y usó marcadores en cuatro tamaños y verificó las preferencias en procesos nuevos. Corromper solo la sección de escala restableció 100 % sin borrar opciones válidas ni marcadores. El mapa guardado permaneció byte a byte igual durante el recorrido de interfaz.</p><p>Configuraciones del piloto: Linux/OpenGL Mesa, Windows PE/Wine/OpenGL Mesa y Windows PE/Wine/CPU. Regresiones: puertos y reparación productiva + atlas/juego en Linux; filtros/Unicode en Wine/OpenGL; ciclo de vida en Linux y Wine con OpenGL y CPU. Replay: 186 estados y observaciones actuales iguales, ocho trazas y las trece diferencias históricas GENERATED/VEIN ya documentadas. No se cambió el core ni el formato del mapa.</p><h2>Fallos detectados, no escondidos</h2><p>Se corrigieron un test de intersección que confundía separación con solapamiento y dos errores del piloto (clave de observación inexistente y pestaña de catálogo persistida). Redimensionar el X11 exterior de Wine no cambió el cliente Win32: el piloto usa ahora una herramienta externa SetWindowPos con PID verificado. Un prefix Wine arrancado sin DISPLAY produjo fallos de filesystem/ventana; tras reiniciar el servidor y unificar el entorno pasó la suite completa, sin cambios en almacenamiento ni relajación de tests. Los intentos fallidos están separados de la evidencia aceptada.</p><h2>Qué NO se certifica</h2><section><b>Windows real, GPU física, cambios de DPI entre monitores ni rendimiento.</b><p>La ampliación raster usa vecino más cercano y puede verse pixelada. No se ejecutó CI remoto ni QA del jugador. No hay IME/portapapeles certificado, servicio autónomo, observación de tu PC ni sincronización de partidas con Drive. Alpha.8 permanece intacta como alternativa. Al alternar a alpha.8 y reescribir ajustes, puede descartarse la nueva sección de escala.</p></section><small>Binario Windows SHA256: <code>'''+sha(win)+'''</code><br>Evidencia aceptada y fuentes: ESTADO.json · Reproducción: QA_AUTONOMO.md.</small></main></html>''')
(A/'INFORME_QA_ALPHA9.html').write_text(''.join(parts))
raw=win.read_bytes();pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[:2]==b'MZ'and raw[pe:pe+4]==b'PE\0\0'and struct.unpack_from('<H',raw,pe+4)[0]==0x8664 and struct.unpack_from('<H',raw,pe+24+68)[0]==2
name='autofact-native-alpha.9-windows-x86_64';members={'Autofact.exe':raw,'LEEME.md':(R/'LEEME_ESCALA_ALPHA9.md').read_bytes(),'QA_AUTONOMO.md':(R/'QA_AUTONOMO.md').read_bytes(),'ESTADO.json':(A/'estado.json').read_bytes(),'INFORME_QA.html':(A/'INFORME_QA_ALPHA9.html').read_bytes(),'Iniciar-CPU.cmd':b'@echo off\r\nstart "" "%~dp0Autofact.exe" --cpu\r\n','pruebas/replay-comparado.json':(A/'replay-comparado.json').read_bytes()}
for folder in accepted:
 f='ventana-resultados.json'if folder.startswith('ciclo-')else'resultados.json';members['pruebas/'+folder+'/'+f]=(A/folder/f).read_bytes()
with zipfile.ZipFile(R/'releases/autofact-native-alpha.8-windows-x86_64.zip')as z:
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
