#!/usr/bin/env python3
"""Alpha.8 fail-closed package gate. Previous release archives stay immutable."""
from pathlib import Path
import json,re,hashlib,zipfile,struct,base64,io,html
from PIL import Image
R=Path(__file__).resolve().parents[1];A=R/'pruebas-alpha8'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
load=lambda p:json.loads(p.read_text())
win=R/'target/x86_64-pc-windows-gnu/release/autofact.exe';linux=R/'target/release/autofact'
for name,n in [('pruebas-linux.txt',173),('pruebas-wine.txt',176)]:
 s=(A/name).read_text();assert sum(map(int,re.findall(r'test result: ok\. (\d+) passed; 0 failed;',s)))==n and 'test result: FAILED'not in s
assert not(A/'formato.txt').read_text().strip()
for name in ['check-sin-ventana.txt','check-cpu-windows.txt','compilacion-linux.txt','compilacion-windows.txt']:
 s=(A/name).read_text();assert 'Finished'in s and 'error:'not in s
accepted={}
groups={
 'ports':[('puertos-linux-final2',linux),('puertos-wine-final',win),('puertos-wine-cpu-final',win)],
 'ux':[('ux-linux',linux),('ux-wine-02',win)],
 'atlas':[('atlas-linux',linux),('atlas-wine-cpu',win)],
 'hud':[('hud-wine-cpu-02',win)]}
for kind,entries in groups.items():
 for folder,binary in entries:
  d=load(A/folder/'resultados.json');assert d['passed']and d['binary_sha256']==sha(binary)
  if kind=='hud':assert d['screenshots']==7 and all(d['continuity'][k]for k in ['restart_restores_goal_and_destination','changed_save_copies_previous_bytes_to_bak','unchanged_save_preserves_backup'])
  else:
   assert len(d['checks'])==16 and len(d['screenshots'])==({'ports':6,'ux':5,'atlas':9}[kind])
   assert d['process_launches']==(3 if kind=='ux'else 2)
   for f in d['screenshots']:assert(A/folder/f).is_file()
  assert not(A/folder/'FALLO.txt').exists();accepted[folder]=d
for folder in ['ciclo-linux','ciclo-wine-02']:
 d=load(A/folder/'ventana-resultados.json');assert d['passed']and 'alpha.8'in d['version']and d['process_launches']==6 and d['opengl_windows_verified']==5 and d['cpu_windows_verified']==1;accepted[folder]=d
replay=load(A/'replay-comparado.json');assert replay['passed']and replay['current_platform_map_matches']==186 and replay['historical_observation_matches']==186 and len(replay['intentional_generation_delta'])==13 and replay['trace_matches']==8
raw=win.read_bytes();pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[:2]==b'MZ'and raw[pe:pe+4]==b'PE\0\0'and struct.unpack_from('<H',raw,pe+4)[0]==0x8664 and struct.unpack_from('<H',raw,pe+24+68)[0]==2
sources=[]
for root in ['crates','vendor','scripts','.github']:sources.extend(p for p in(R/root).rglob('*')if p.is_file()and '__pycache__'not in p.parts)
sources.extend(R/p for p in ['Cargo.toml','Cargo.lock','LEEME_PUERTOS_ALPHA8.md','QA_AUTONOMO.md'])
state={'version':'0.9-native-alpha.8','windows_executable_sha256':sha(win),'linux_executable_sha256':sha(linux),'rust_linux_tests':173,'rust_windows_tests_under_wine':176,'new_unit_tests_since_alpha7':4,'receiver_parity_cases':2304,'ports_checks_per_backend':16,'ports_process_launches':6,'ports_screenshots':18,'accepted_evidence':list(accepted),'regression_matrix':{k:[f for f,_ in v]for k,v in groups.items()},'lifecycle_process_launches':12,'replay_current_platform_matches':186,'trace_matches':8,'general_hud_dpi_scaling_implemented':False,'native_port_inspection_implemented':True,'unknown_receivers':['generator','depot','other unsupported types'],'flow_scope':'hover/inspector on smelter, assembler, miner, belt, inserter; instantaneous acceptance only; no throughput promise','core_simulation_rules_changed':False,'map_format_changed':False,'real_windows_verified':False,'physical_gpu_verified':False,'remote_ci_executed':False,'player_qa_performed':False,'unattended_service_installed':False,'source_sha256':{p.relative_to(R).as_posix():sha(p)for p in sorted(sources)}}
(A/'estado.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
parts=['''<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Autofact · alpha.8</title><style>body{margin:0;background:#0d161f;color:#dfe9ef;font:16px/1.6 system-ui,sans-serif}main{max-width:1020px;margin:auto;padding:36px 22px}h1{font-size:42px;line-height:1.1}h2{color:#f4ba75}section,figure{background:#15232e;border:1px solid #304655;border-radius:12px;margin:20px 0;padding:22px}figure{padding:12px}img{width:100%;border-radius:5px}figcaption{padding:10px;color:#efbf8c}.tag,b{color:#76dfcd}code{overflow-wrap:anywhere}li{margin:8px 0}small{color:#aac1cf}</style><main><p class="tag">AUTOFACT · NATIVE DESKTOP · ALPHA.8</p><h1>Entender el atasco.<br>Reparar la cadena.</h1><p>Puertos legibles sobre máquinas existentes y diagnóstico específico, comprobados con una reparación real mediante teclado y ratón del sistema.</p><section><b>173 / 176</b> pruebas Rust Linux / Windows-target bajo Wine<br><b>16 checks × 3 configuraciones</b> de puertos · 6 procesos · 18 capturas<br><b>2,304 casos</b> de previsualización contrastados con entrega real<br><b>186 estados</b> iguales Linux/Wine · 8 trazas iguales</section><h2>Qué cambia</h2><ul><li>E azul: celdas de admisión de hornos y ensambladoras; S1/S2/S3/S4: destinos externos exactos según dirección y huella real.</li><li>Tarjetas de flujo también en extractores, cintas y brazos. Se explica la excepción de brazos y la admisión por cualquier cara de las cintas vacías.</li><li>El inspector explica falta de ingredientes para un ciclo y estado de cada salida. El contenido largo conserva desplazamiento.</li><li>“ACEPTA ahora” es capacidad instantánea, no caudal ni reserva. SIN evaluar se usa para destinos no cubiertos o sin objeto conocido.</li><li>No se cambian recetas, costes, entregas ni formato de mapa. Alpha.7 se conserva como alternativa.</li></ul><h2>Prueba: de horno lleno a ocho placas en el silo</h2>''']
for name,title in [('01-salida-sin-receptor.png','1. Horno lleno, sin destino que acepte'),('02-inspector-causa.png','2. Inspector con causa y coordenadas'),('03-receta-faltante.png','3. Ensambladora Mk.2: ingredientes que faltan para un ciclo'),('04-salida-reparada.png','4. Cinta colocada con entrada real: S1 acepta'),('06-reapertura.png','5. Fábrica reparada reabierta en otro proceso')]:
 im=Image.open(A/'puertos-wine-final'/name).convert('RGB');im.thumbnail((900,670));b=io.BytesIO();im.save(b,format='JPEG',quality=80)
 parts.append('<figure><img alt="'+html.escape(title)+'" src="data:image/jpeg;base64,'+base64.b64encode(b.getvalue()).decode()+'"><figcaption>'+html.escape(title)+' · captura nativa reducida · Windows PE / Wine / OpenGL Mesa.</figcaption></figure>')
parts.append('''<section>El piloto partió de un horno con 8 placas atascadas. Colocó la cinta ausente, corrió la simulación hasta observar 8 objetos en el silo, pausó y guardó. El archivo resultante confirma exactamente 0 placas en la salida del horno y 8 en el silo. Se reabrió la fábrica y se comprobó su persistencia. Linux/OpenGL, Windows-Wine/OpenGL y Windows-Wine/CPU pasaron el mismo objetivo.</section><h2>Regresiones y fallos encontrados</h2><p>Filtros/Unicode: Linux y Wine/OpenGL. Mapa/juego: Linux y Wine/CPU. Continuidad HUD: Wine/CPU. Ciclo de vida: 12 procesos Linux/Wine. Replay: 186 estados y observaciones históricas iguales, con las 13 diferencias históricas GENERATED/VEIN ya documentadas en alpha.6, sin cambio de formato.</p><p>Se corrigió una línea recortada del footer de la tarjeta. El piloto ahora activa realmente la ventana en el fondo inocuo de Start, mantiene clics a través de frames observados y espera el inventario, no segundos de reloj. Un error del parser de prueba confundía salida con alternador: se corrigió sin rebajar las ocho placas esperadas. Los intentos intermedios fallidos se preservan aparte de la evidencia aprobada.</p><h2>Límites explícitos</h2><p><b>No es certificación Windows real, GPU física, DPI o rendimiento.</b> Los puertos señalados son celdas del plano del suelo. La previsualización no cubre generadores ni estaciones y no garantiza caudal. No se hizo QA del jugador ni ejecución remota de CI.</p><p>El escalado global de paneles, botones y tipografía sigue pendiente; esta entrega completa el primer bloque de puertos/diagnóstico, no todo el plan de interfaz. Tampoco se completa IME, pegado o grafemas. No hay observación de tu PC ni servicio autónomo fuera de la sesión activa.</p><small>Windows EXE SHA256: <code>'''+sha(win)+'''</code><br>Reproducibilidad: QA_AUTONOMO.md · Manifiesto: ESTADO.json y SHA256SUMS.txt.</small></main></html>''')
(A/'INFORME_QA_ALPHA8.html').write_text(''.join(parts))
name='autofact-native-alpha.8-windows-x86_64';members={'Autofact.exe':raw,'LEEME.md':(R/'LEEME_PUERTOS_ALPHA8.md').read_bytes(),'LEEME_INTERFAZ_ALPHA7.md':(R/'LEEME_INTERFAZ_ALPHA7.md').read_bytes(),'LEEME_MAPA_ALPHA6.md':(R/'LEEME_MAPA_ALPHA6.md').read_bytes(),'QA_AUTONOMO.md':(R/'QA_AUTONOMO.md').read_bytes(),'ESTADO.json':(A/'estado.json').read_bytes(),'INFORME_QA.html':(A/'INFORME_QA_ALPHA8.html').read_bytes(),'Iniciar-CPU.cmd':b'@echo off\r\nstart "" "%~dp0Autofact.exe" --cpu\r\n','pruebas/replay-comparado.json':(A/'replay-comparado.json').read_bytes()}
for folder in accepted:
 f='ventana-resultados.json'if folder.startswith('ciclo-')else'resultados.json';members['pruebas/'+folder+'/'+f]=(A/folder/f).read_bytes()
for folder,_ in groups['ports']:members['pruebas/'+folder+'/cadena-guardada.map']=(A/folder/'cadena-guardada.map').read_bytes()
with zipfile.ZipFile(R/'releases/autofact-native-alpha.7-windows-x86_64.zip')as z:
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
