#!/usr/bin/env python3
"""Fail-closed alpha.11 release, accepted final binaries only. No network upload."""
from pathlib import Path
import json,hashlib,re,zipfile,struct,io,base64,html
from PIL import Image
R=Path(__file__).resolve().parents[1];A=R/'pruebas-alpha11'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
load=lambda p:json.loads(p.read_text())
linux=R/'target/release/autofact';win=R/'target/x86_64-pc-windows-gnu/release/autofact.exe'
for name,count in [('pruebas-linux.txt',204),('pruebas-wine.txt',207)]:
 s=(A/name).read_text();assert 'test result: FAILED'not in s and sum(map(int,re.findall(r'test result: ok\. (\d+) passed; 0 failed;',s)))==count
assert not(A/'formato.txt').read_text().strip()
for name in ['check-sin-ventana.txt','check-cpu-windows.txt','compilacion-linux.txt','compilacion-windows.txt']:
 s=(A/name).read_text();assert 'Finished'in s and 'error:'not in s
primary=[('diagnostico-linux-final-02',linux),('diagnostico-wine-final-03',win),('diagnostico-wine-cpu-final-02',win)]
reg=[('guia-wine-final-03',win,24,10),('escala-wine-cpu-final',win,36,16),('puertos-linux-final',linux,16,6),('accesibilidad-linux-final',linux,16,5)]
accepted={}
for folder,binary,count,nshots in [(f,b,25,9)for f,b in primary]+reg:
 d=load(A/folder/'resultados.json');assert d['passed']and d['binary_sha256']==sha(binary)and len(d['checks'])==count and len(d['screenshots'])==nshots and not(A/folder/'FALLO.txt').exists(),folder
 for f in d['screenshots']:assert(A/folder/f).is_file()
 accepted[folder]=d
folder='ciclo-wine-final';d=load(A/folder/'ventana-resultados.json');assert d['passed']and 'alpha.11'in d['version']and d['process_launches']==6 and d['opengl_windows_verified']==5 and d['cpu_windows_verified']==1;accepted[folder]=d
replay=load(A/'replay-comparado.json');assert replay['passed']and replay['current_platform_map_matches']==186 and replay['historical_observation_matches']==186 and replay['trace_matches']==8 and len(replay['intentional_generation_delta'])==13
fallback=R/'releases/autofact-native-alpha.10-windows-x86_64.zip';assert sha(fallback)=='8907c733e8a455a4f94c5744066bd06ef2a143990fa8edc50c6bd9298123a9ed'
old=load(R/'pruebas-alpha10/estado.json')['source_sha256'];assert all(sha(R/p)==h for p,h in old.items()if p.startswith('crates/autofact-core/'))
p='crates/autofact-render/src/lib.rs';assert hashlib.sha256((R/p).read_text().replace('pub mod production_diagnosis;\n','').encode()).hexdigest()==old[p]
sources=[]
for root in ['crates','vendor','scripts','.github']:sources.extend(p for p in(R/root).rglob('*')if p.is_file()and '__pycache__'not in p.parts)
sources.extend(R/p for p in ['Cargo.toml','Cargo.lock','LEEME_DIAGNOSTICO_ALPHA11.md','QA_AUTONOMO.md'])
state={'version':'0.9-native-alpha.11','windows_executable_sha256':sha(win),'linux_executable_sha256':sha(linux),'rust_linux_tests':204,'rust_windows_tests_under_wine':207,'new_unit_tests_since_alpha10':15,'diagnosis_checks_per_configuration':25,'diagnosis_configurations':[f for f,_ in primary],'diagnosis_process_launches':9,'diagnosis_screenshots':27,'badge_limit':16,'badge_neighbor_pick_regression_tested':True,'sticky_assembler_close':True,'accepted_evidence':list(accepted),'superseded_or_failed_attempts_not_accepted':sorted(p.name for p in A.iterdir()if p.is_dir()and p.name not in accepted),'replay_current_platform_matches':186,'replay_historical_observation_matches':186,'trace_matches':8,'historical_generated_vein_deltas':13,'core_simulation_rules_changed':False,'map_format_changed':False,'session_lib_change':'module declaration only, verified against alpha10','alpha10_package_unchanged':True,'real_windows_verified':False,'physical_gpu_verified':False,'os_dpi_switching_verified':False,'remote_ci_executed':False,'player_qa_performed':False,'unattended_service_installed':False,'source_sha256':{p.relative_to(R).as_posix():sha(p)for p in sorted(sources)}}
(A/'estado.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
parts=['''<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Autofact · alpha.11 · diagnóstico productivo</title><style>*{box-sizing:border-box}body{margin:0;background:#0c151f;color:#e0eaf0;font:16px/1.65 system-ui,sans-serif}main{max-width:1040px;margin:auto;padding:38px 22px}h1{font-size:44px;line-height:1.1}h2{color:#ffc17d}section,figure{background:#14232e;border:1px solid #304758;border-radius:12px;padding:22px;margin:22px 0}figure{padding:12px}img{display:block;width:100%;border-radius:6px}figcaption{padding:12px;color:#f3c698}b,.tag{color:#7ee3d2}code{overflow-wrap:anywhere}small{color:#a4becc}li{margin:7px 0}</style><main><p class="tag">AUTOFACT · NATIVE DESKTOP · ALPHA.11</p><h1>Por qué se detuvo.<br>Qué falta para continuar.</h1><p>Diagnóstico concreto de materiales, energía y salidas, con prioridad y requisitos secundarios separados. Capturas de ventanas reales de la aplicación nativa; no son maquetas web.</p><section><b>204 / 207</b> pruebas Rust · Linux / Windows-target bajo Wine<br><b>25 checks × 3 configuraciones</b> del piloto de diagnóstico<br><b>9 procesos · 27 capturas</b> del piloto específico<br><b>186 estados · 8 trazas</b> iguales entre plataformas</section><h2>Del indicador al inspector</h2><p>Los avisos laterales siguen recorriendo las máquinas de cada causa. Ahora los indicadores del mundo también abren directamente el diagnóstico. Se consulta el estado actual antes de abrir: no se mueve al ingeniero ni se modifica la fábrica.</p><p>Máximo 16 indicadores separados. IN: insumos; OUT: salida; E!: energía; V0: mineral; T?: proyecto; C0: chips científicos. II y OK solo al señalar la máquina, evitando llenar la fábrica de marcadores verdes. OK significa lista según requisitos, no caudal garantizado.</p>''']
def figure(folder,file,title):
 im=Image.open(A/folder/file).convert('RGB');im.thumbnail((980,760));b=io.BytesIO();im.save(b,format='JPEG',quality=83)
 parts.append('<figure><img alt="'+html.escape(title)+'" src="data:image/jpeg;base64,'+base64.b64encode(b.getvalue()).decode()+'"><figcaption>'+html.escape(title)+' · captura nativa reducida.</figcaption></figure>')
gpu='diagnostico-wine-final-03';cpu='diagnostico-wine-cpu-final-02'
figure(gpu,'02-indicadores-en-mundo.png','Indicadores distintos por causa, diagnóstico al señalar y acceso directo · Wine/OpenGL Mesa · 150 %')
parts.append('''<h2>Cantidades reales para el siguiente ciclo</h2><p>La receta se consulta directamente: qué ingrediente falta, cuánto hay dentro y cuánto requiere un ciclo. La salida muestra inventario, capacidad, lote siguiente y hueco libre. Un buffer con un hueco no puede alojar un lote de dos.</p><p>Horno Auto vacío: hierro O cobre, no ambos. Si existe un lote activo, se respetan las restricciones de metal. La inspección de S1/S2/… distingue ausencia de receptor, cinta ocupada y reglas de entrada que revisar. Los receptores no cubiertos siguen siendo desconocidos: no se promete caudal.</p>''')
figure(gpu,'03-cantidades-por-receta.png','Falta 1 Engranaje y 2 Cable; las cantidades son de la máquina, no de la mochila')
parts.append('''<h2>Una causa prioritaria no oculta las demás</h2><p>Una ensambladora puede estar fuera de red, tener la salida llena y carecer de ingredientes al mismo tiempo. El inspector indica prioridad y conserva esos requisitos. Resolver uno no significa que la máquina ya pueda producir.</p><p>Si se conoce la red, se informa la de ESTA entidad, no la principal genérica. Se diferencian fuera de red, cero generación y disyuntor saltado. En laboratorio se separan proyecto y Chip; en extractor, reserva y entrega pendiente. La pausa global detiene todo aunque haya requisitos satisfechos; la velocidad se identifica como nominal.</p>''')
figure(gpu,'09-energia-y-bloqueos.png','Fuera de red, 10/10 Chips y Cable parcial 1/2: tres requisitos simultáneos sin mutación')
parts.append('''<h2>Legible y cerrable también al desplazar</h2><p>Párrafos separados y medidos con el mismo algoritmo que los dibuja. La X de la ensambladora permanece accesible al desplazar el cuerpo. En 800×600 se conserva la escala efectiva y el acceso a controles mediante rueda.</p>''')
figure(gpu,'04-controles-tras-desplazar.png','Controles de receta, pausa y dirección accesibles; X fija tras desplazar')
figure(cpu,'07-diagnostico-800.png','Horno a 800×600 · Wine/CPU · escala efectiva 100 %')
parts.append('''<h2>La prueba termina produciendo</h2><p>El piloto no se limita al texto. Coloca una cinta real en la salida de un horno lleno, activa la simulación y espera a que las ocho placas lleguen al silo. Guarda y abre otro proceso para comprobar la fábrica reparada. Antes de reparar, el recorrido de inspección y un ciclo pausa/reanuda dejan el mapa byte a byte idéntico.</p>''')
figure(gpu,'08-cadena-reparada.png','Ocho placas entregadas al silo tras reparar la salida; posterior reapertura verificada')
parts.append('''<h2>Regresión encontrada y corregida</h2><p>El indicador del horno podía tapar la celda de la cinta vecina: al intentar girarla, el juego recibía una orden de orientación general. El badge ahora busca alturas alternativas y comprueba que no tape otra entidad en la proyección de terreno. Se añadió un test en tres tamaños/escalas y el recorrido nativo de alpha.10 vuelve a girar y desmontar la cinta.</p><p>También se robusteció el piloto para Wine lento: mantiene teclas hasta observar frames, como ya hacía con el ratón. El test de una confirmación temporal ya no consume su vida en esperas artificiales; sigue negándose a pulsar un objetivo obsoleto y comprueba la captura del gesto hasta la expiración. No se amplió el temporizador del producto para aprobar QA.</p><h2>Evidencia final aceptada</h2><ul><li>Diagnóstico: Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU; 25 checks por configuración.</li><li>Guía/construcción/confirmaciones: 24 checks en Wine/OpenGL.</li><li>Escala: 36 checks en Wine/CPU; puertos productivos: 16 en Linux; accesibilidad: 16 en Linux.</li><li>Ciclo de vida: seis procesos Wine, cinco ventanas OpenGL y una CPU.</li><li>Replay: 186 estados/observaciones y ocho trazas iguales; se conservan trece deltas históricos GENERATED/VEIN.</li></ul><h2>Límites explícitos</h2><section><b>No certifica Windows real, GPU física, DPI ni rendimiento.</b><p>No se ejecutó CI remoto ni QA del jugador. No se repitió todo el atlas ni el piloto HUD antiguo de alpha.10. El diagnóstico no resuelve recursivamente una cadena logística ni reserva capacidad. Los avisos laterales agrupan por causa prioritaria y se refrescan cada 15 frames. Sin servicio permanente, acceso a tu PC ni sincronización automática de partidas con Drive. Core y formato de partidas intactos; alpha.10 se conserva como alternativa.</p></section><small>Windows EXE SHA256: <code>'''+sha(win)+'''</code><br>Fuentes y manifiestos: ESTADO.json · Reproducción y límites: QA_AUTONOMO.md.</small></main></html>''')
(A/'INFORME_QA_ALPHA11.html').write_text(''.join(parts))
raw=win.read_bytes();pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[:2]==b'MZ'and raw[pe:pe+4]==b'PE\0\0'and struct.unpack_from('<H',raw,pe+4)[0]==0x8664 and struct.unpack_from('<H',raw,pe+24+68)[0]==2
name='autofact-native-alpha.11-windows-x86_64';members={'Autofact.exe':raw,'LEEME.md':(R/'LEEME_DIAGNOSTICO_ALPHA11.md').read_bytes(),'LEEME_GUIA_ALPHA10.md':(R/'LEEME_GUIA_ALPHA10.md').read_bytes(),'LEEME_ESCALA_ALPHA9.md':(R/'LEEME_ESCALA_ALPHA9.md').read_bytes(),'QA_AUTONOMO.md':(R/'QA_AUTONOMO.md').read_bytes(),'ESTADO.json':(A/'estado.json').read_bytes(),'INFORME_QA.html':(A/'INFORME_QA_ALPHA11.html').read_bytes(),'Iniciar-CPU.cmd':b'@echo off\r\nstart "" "%~dp0Autofact.exe" --cpu\r\n','pruebas/replay-comparado.json':(A/'replay-comparado.json').read_bytes()}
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
