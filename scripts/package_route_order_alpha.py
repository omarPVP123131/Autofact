#!/usr/bin/env python3
"""Fail-closed alpha.13 packaging. No upload, no deletion; preserves alpha.12."""
from pathlib import Path
import json,hashlib,re,zipfile,struct,io,base64,html
from PIL import Image
R=Path(__file__).resolve().parents[1];A=R/'pruebas-alpha13'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
load=lambda p:json.loads(p.read_text())
linux=R/'target/release/autofact';win=R/'target/x86_64-pc-windows-gnu/release/autofact.exe'
for name,count in [('pruebas-linux.txt',224),('pruebas-wine.txt',227)]:
 s=(A/name).read_text();assert 'test result: FAILED'not in s and sum(map(int,re.findall(r'test result: ok\. (\d+) passed; 0 failed;',s)))==count
assert not(A/'formato.txt').read_text().strip()
for name in ['check-sin-ventana.txt','check-cpu-windows.txt','compilacion-linux.txt','compilacion-windows.txt']:
 s=(A/name).read_text();assert 'Finished'in s and 'error:'not in s
primary=[('codos-linux',linux),('codos-winegl',win),('codos-winecpu',win)]
reg=[('construccion-linux',linux,32,10),('guia-wine',win,24,10),('escala-winecpu',win,36,16)]
accepted={}
for folder,binary,count,nshots in [(f,b,35,8)for f,b in primary]+reg:
 d=load(A/folder/'resultados.json');assert d['passed']and d['binary_sha256']==sha(binary)and len(d['checks'])==count and len(d['screenshots'])==nshots and not(A/folder/'FALLO.txt').exists(),folder
 for f in d['screenshots']:assert(A/folder/f).is_file()
 accepted[folder]=d
folder='ciclo-wine';d=load(A/folder/'ventana-resultados.json');assert d['passed']and 'alpha.13'in d['version']and d['process_launches']==6 and d['opengl_windows_verified']==5 and d['cpu_windows_verified']==1;accepted[folder]=d
replay=load(A/'replay-comparado.json');assert replay['passed']and replay['current_platform_map_matches']==186 and replay['historical_observation_matches']==186 and replay['trace_matches']==8 and len(replay['intentional_generation_delta'])==13
fallback=R/'releases/autofact-native-alpha.12-windows-x86_64.zip';assert sha(fallback)=='fe9284fe9544766960efe3570cf88c33d6936c12a813e25ca78eee6bc3492b59'
old=load(R/'pruebas-alpha12/estado.json')['source_sha256'];assert all(sha(R/p)==h for p,h in old.items()if p.startswith('crates/autofact-core/'))
p='crates/autofact-render/src/lib.rs';assert sha(R/p)==old[p]
sources=[]
for root in ['crates','vendor','scripts','.github']:sources.extend(p for p in(R/root).rglob('*')if p.is_file()and '__pycache__'not in p.parts)
sources.extend(R/p for p in ['Cargo.toml','Cargo.lock','LEEME_CODOS_ALPHA13.md','QA_AUTONOMO.md'])
state={'version':'0.9-native-alpha.13','windows_executable_sha256':sha(win),'linux_executable_sha256':sha(linux),'rust_linux_tests':224,'rust_windows_tests_under_wine':227,'new_unit_tests_since_alpha12':6,'route_order_checks_per_configuration':35,'construction_configurations':[f for f,_ in primary],'route_order_process_launches':12,'route_order_screenshots':24,'accepted_evidence':list(accepted),'superseded_or_failed_attempts_not_accepted':sorted(p.name for p in A.iterdir()if p.is_dir()and p.name not in accepted and p.name!='replay'),'replay_current_platform_matches':186,'replay_historical_observation_matches':186,'trace_matches':8,'historical_generated_vein_deltas':13,'core_simulation_rules_changed':False,'map_format_changed':False,'session_lib_changed':False,'alpha12_package_unchanged':True,'belt_route_opt_in':True,'max_route_cells':64,'elbow':'selectable horizontal/vertical first; Shift temporary inversion','existing_belt_reorientation_in_route':False,'clipboard_contents':'assembler recipe or smelter mode + output direction only','clipboard_persisted':False,'real_windows_verified':False,'physical_gpu_verified':False,'os_dpi_switching_verified':False,'remote_ci_executed':False,'player_qa_performed':False,'unattended_service_installed':False,'windows_unit_locale':'C.UTF-8','source_sha256':{p.relative_to(R).as_posix():sha(p)for p in sorted(sources)}}
(A/'estado.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
parts=['''<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Autofact · alpha.13 · elige el codo</title><style>*{box-sizing:border-box}body{margin:0;background:#0c151f;color:#e0eaf0;font:16px/1.65 system-ui,sans-serif}main{max-width:1040px;margin:auto;padding:38px 22px}h1{font-size:44px;line-height:1.1}h2{color:#ffc17d}section,figure{background:#14232e;border:1px solid #304758;border-radius:12px;padding:22px;margin:22px 0}figure{padding:12px}img{display:block;width:100%;border-radius:6px}figcaption{padding:12px;color:#f3c698}b,.tag{color:#7ee3d2}code{overflow-wrap:anywhere}small{color:#a4becc}li{margin:7px 0}</style><main><p class="tag">AUTOFACT · NATIVO · ALPHA.13</p><h1>Elige por dónde doblar.<br>Mira hacia dónde sale.</h1><p>Dos mejoras acotadas a la construcción: codo horizontal o vertical primero y un extremo de salida explícito. Sin cambiar core, Session, recetas ni formato de partidas. Capturas reales de la aplicación nativa, no una maqueta web.</p><section><b>224 / 227</b> pruebas Rust · Linux / target Windows bajo Wine<br><b>35 checks × 3 configuraciones</b> del piloto nuevo<br><b>12 procesos · 24 capturas</b> del piloto específico<br><b>Ambos codos:</b> 7 cintas, coste 7 placas, entrega 8 placas, guardar y reabrir<br><b>186 estados · 8 trazas</b> iguales entre plataformas</section><h2>H primero o V primero</h2><p>Con Cinta y Tramo activados, el botón «Codo: H primero» alterna a «Codo: V primero». La preferencia determina el orden de los dos ejes; no busca caminos ni esquiva obstáculos automáticamente. El presupuesto se calcula para todo el tramo antes de construir.</p>''']
def figure(folder,file,title):
 im=Image.open(A/folder/file).convert('RGB');im.thumbnail((980,760));b=io.BytesIO();im.save(b,format='JPEG',quality=83)
 parts.append('<figure><img alt="'+html.escape(title)+'" src="data:image/jpeg;base64,'+base64.b64encode(b.getvalue()).decode()+'"><figcaption>'+html.escape(title)+' · captura nativa reducida.</figcaption></figure>')
gpu='codos-winegl';cpu='codos-winecpu'
figure(gpu,'horizontal-01-tramo-listo.png','Horizontal primero: siete celdas exactas, giro hacia el sur y salida final hacia el silo · Wine/OpenGL Mesa · 150 %')
figure(gpu,'vertical-01-tramo-listo.png','Vertical primero: mismos extremos y presupuesto, recorrido distinto')
parts.append('''<h2>Shift compara, sin comprometer nada</h2><p>Mantener Shift invierte temporalmente el orden del codo. Soltar Shift restaura la preferencia del botón. Soltar el ratón coloca el trazado previsualizado en ese momento, si es válido. Nada se construye mientras sigues pulsando.</p><p>En cada prueba se colocó un poste que bloquea únicamente el otro codo. Al mantener Shift, el otro trazado marca una celda ocupada y se vuelve inválido. No se modifica ni cobra nada. Volver al codo original permite colocar el tramo entero.</p>''')
figure(gpu,'vertical-02-otro-codo-bloqueado.png','Shift muestra H primero bloqueado por el poste, aunque la preferencia elegida sigue siendo V primero')
parts.append('''<h2>Un extremo que se puede comprobar</h2><p>La última celda lleva FIN y la tarjeta indica «FIN (10, 6) · salida S hacia (10, 7)». Rige la dirección elegida con R antes de pulsar; cada cinta interior apunta a la siguiente, incluido el giro. No es una promesa de capacidad: la celda de salida puede tener un receptor ocupado, no existir o requerir reglas adicionales.</p><p>Se conserva el límite de 64 celdas, el rechazo completo ante obstáculos/presupuesto insuficiente y la cancelación al cruzar UI, Escape o redimensionar. El modo inmediato anterior sigue siendo predeterminado. Las preferencias del tramo son temporales de sesión.</p>''')
figure(cpu,'vertical-01-tramo-listo.png','Mismo recorrido y extremo en diagnóstico 2D · Wine/CPU · escala 150 %')
parts.append('''<h2>Se probaron cadenas, no solo la vista previa</h2><p>Cada uno de los tres backends ejecutó dos partidas aisladas: un codo H y otro V. Se verificaron siete posiciones/direcciones exactas, gasto de siete placas, ocho placas entregadas al silo y partida conservada tras abrir un proceso nuevo. El ingeniero no se teletransportó. Tras reiniciar, el orden y el modo de tramo vuelven al estado temporal inicial.</p>''')
figure(gpu,'vertical-04-produccion-real.png','Codo V colocado y ocho placas entregadas; luego se guarda, cierra y verifica en otro proceso')
parts.append('''<h2>Matriz aceptada</h2><ul><li>Nuevo piloto: 35 comprobaciones por backend; Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU.</li><li>Seis unidades nuevas: cuadrantes y enlaces, preferencia no destructiva, Shift reversible, rechazo independiente de obstáculos, coste/serialización y botón dentro de la tarjeta mínima.</li><li>Regresión alpha.12: construcción, ajustes y fijación de conexiones, 32 checks Linux.</li><li>Guía previa: 24 Wine; escala: 36 Wine/CPU; ciclo de vida: seis procesos Wine, cinco GL y uno CPU.</li><li>Replay: 186 estados y observaciones históricas iguales, ocho trazas; trece diferencias históricas limitadas a GENERATED/VEIN.</li></ul><section><b>Límites explícitos</b><p>Wine no es Windows físico. No se certificaron GPU real, DPI del SO, IME ni rendimiento. No se ejecutó CI remoto ni QA del jugador; el nuevo piloto está integrado en el gate y la configuración CI. No se repitieron todas las suites antiguas de diagnóstico, puertos, accesibilidad, atlas y HUD. No se afirma haber ejecutado el gate completo como una sola orden.</p><p>El cambio no añade búsqueda automática de rutas, deshacer ni reserva de capacidad. La salida final se elige antes del arrastre. Sin servicio permanente ni sincronización automática de partidas con Drive. Alpha.12 se conserva intacta como alternativa.</p></section><small>Windows EXE SHA256: <code>'''+sha(win)+'''</code><br>Linux ELF SHA256: <code>'''+sha(linux)+'''</code><br>Reproducción: QA_AUTONOMO.md · Estado y hashes: ESTADO.json.</small></main></html>''')
(A/'INFORME_QA_ALPHA13.html').write_text(''.join(parts))
raw=win.read_bytes();pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[:2]==b'MZ'and raw[pe:pe+4]==b'PE\0\0'and struct.unpack_from('<H',raw,pe+4)[0]==0x8664 and struct.unpack_from('<H',raw,pe+24+68)[0]==2
name='autofact-native-alpha.13-windows-x86_64';members={'Autofact.exe':raw,'LEEME.md':(R/'LEEME_CODOS_ALPHA13.md').read_bytes(),'LEEME_CONSTRUCCION_ALPHA12.md':(R/'LEEME_CONSTRUCCION_ALPHA12.md').read_bytes(),'QA_AUTONOMO.md':(R/'QA_AUTONOMO.md').read_bytes(),'ESTADO.json':(A/'estado.json').read_bytes(),'INFORME_QA.html':(A/'INFORME_QA_ALPHA13.html').read_bytes(),'Iniciar-CPU.cmd':b'@echo off\r\nstart "" "%~dp0Autofact.exe" --cpu\r\n','pruebas/replay-comparado.json':(A/'replay-comparado.json').read_bytes()}
for folder in accepted:
 f='ventana-resultados.json'if folder.startswith('ciclo-')else'resultados.json';members['pruebas/'+folder+'/'+f]=(A/folder/f).read_bytes()
with zipfile.ZipFile(fallback)as z:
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
