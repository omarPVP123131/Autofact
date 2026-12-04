#!/usr/bin/env python3
"""Fail-closed alpha.7 evidence gate; preserve previous releases unchanged."""
from pathlib import Path
import json,re,hashlib,zipfile,struct,base64,io,html
from PIL import Image
R=Path(__file__).resolve().parents[1];A=R/'pruebas-alpha7'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
load=lambda p:json.loads(p.read_text())
win=R/'target/x86_64-pc-windows-gnu/release/autofact.exe';linux=R/'target/release/autofact'
for name,n in [('pruebas-linux.txt',169),('pruebas-wine.txt',172)]:
 s=(A/name).read_text();assert sum(map(int,re.findall(r'test result: ok\. (\d+) passed; 0 failed;',s)))==n and 'test result: FAILED'not in s
assert not (A/'formato.txt').read_text().strip()
for name in ['check-sin-ventana.txt','check-cpu-windows.txt','compilacion-linux.txt','compilacion-windows.txt','compilacion-inyector-win32.txt']:
 s=(A/name).read_text();assert 'Finished'in s and 'error:'not in s
assert 'WIN32_HANDLE_PROBE PASS:'in (A/'sonda-win32.txt').read_text()
ux=[('ux-linux-final',linux,'OpenGL / Mesa software'),('ux-wine-03',win,'OpenGL / Mesa software'),('ux-wine-cpu',win,'CPU')]
atlas=[('atlas-linux',linux),('atlas-wine',win),('atlas-wine-cpu',win)]
hud=[('hud-linux',linux),('hud-wine',win),('hud-wine-cpu-02',win)]
accepted={}
for folder,binary,backend in ux:
 d=load(A/folder/'resultados.json');assert d['passed'] and len(d['checks'])==16 and d['process_launches']==3 and len(d['screenshots'])==5
 assert d['binary_sha256']==sha(binary)and d['backend']==backend and d['unicode_entered']=='Minería José ñ'
 assert not(A/folder/'FALLO.txt').exists()
 for name in d['screenshots']:assert (A/folder/name).is_file()
 accepted[folder]=d
for folder,binary in atlas:
 d=load(A/folder/'resultados.json');assert d['passed'] and d['binary_sha256']==sha(binary)and len(d['checks'])==16 and d['process_launches']==2 and len(d['screenshots'])==9
 assert not(A/folder/'FALLO.txt').exists();accepted[folder]=d
for folder,binary in hud:
 d=load(A/folder/'resultados.json');assert d['passed']and d['binary_sha256']==sha(binary)and d['screenshots']==7
 assert all(d['continuity'][k] for k in ['restart_restores_goal_and_destination','changed_save_copies_previous_bytes_to_bak','unchanged_save_preserves_backup']);accepted[folder]=d
for folder in ['ciclo-linux','ciclo-wine']:
 d=load(A/folder/'ventana-resultados.json');assert d['passed']and d['process_launches']==6 and 'alpha.7'in d['version'] and d['opengl_windows_verified']==5 and d['cpu_windows_verified']==1;accepted[folder]=d
replay=load(A/'replay-comparado.json');assert replay['passed']and replay['current_platform_map_matches']==186 and replay['historical_observation_matches']==186 and len(replay['intentional_generation_delta'])==13 and replay['trace_matches']==8
raw=win.read_bytes();pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[:2]==b'MZ'and raw[pe:pe+4]==b'PE\0\0'and struct.unpack_from('<H',raw,pe+4)[0]==0x8664 and struct.unpack_from('<H',raw,pe+24+68)[0]==2
sources=[]
for root in ['crates','vendor','scripts','.github']:
 sources.extend(p for p in (R/root).rglob('*')if p.is_file()and '__pycache__'not in p.parts)
sources.extend(R/p for p in ['Cargo.toml','Cargo.lock','LEEME_INTERFAZ_ALPHA7.md','QA_AUTONOMO.md'])
state={'version':'0.9-native-alpha.7','windows_executable_sha256':sha(win),'linux_executable_sha256':sha(linux),'rust_linux_tests':169,'rust_windows_tests_under_wine':172,'new_unit_tests_since_alpha6':11,'ux_checks_per_backend':16,'ux_process_launches':9,'ux_screenshots':15,'atlas_process_launches':6,'hud_continuity_process_launches':6,'lifecycle_process_launches':12,'accepted_evidence':list(accepted),'replay_current_platform_matches':186,'replay_historical_observation_matches':186,'replay_historical_map_delta':13,'trace_matches':8,'alert_filters_implemented':True,'contextual_large_hud_text_implemented':True,'general_hud_dpi_scaling_implemented':False,'existing_machine_port_polish_implemented':False,'marker_name_entry':'OS text callback; exact Spanish string verified; bounded Unicode scalar names; not full IME/clipboard/grapheme editor','native_renderer':'Rust/OpenGL 3.3; CPU diagnostic fallback; no browser runtime','map_format_changed':False,'real_windows_verified':False,'physical_gpu_verified':False,'remote_ci_executed':False,'player_qa_performed':False,'unattended_service_installed':False,'source_sha256':{p.relative_to(R).as_posix():sha(p)for p in sorted(sources)}}
(A/'estado.json').write_text(json.dumps(state,ensure_ascii=False,indent=2)+'\n')
parts=['''<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Autofact · alpha.7</title><style>body{margin:0;background:#0d161f;color:#dfe9ef;font:16px/1.6 system-ui,sans-serif}main{max-width:1020px;margin:auto;padding:36px 22px}h1{font-size:42px;line-height:1.1}h2{color:#f4ba75}section,figure{background:#15232e;border:1px solid #304655;border-radius:12px;margin:20px 0;padding:22px}figure{padding:12px}img{width:100%;border-radius:5px}figcaption{padding:10px;color:#efbf8c}.tag,b{color:#76dfcd}code{overflow-wrap:anywhere}li{margin:8px 0}small{color:#aac1cf}</style><main><p class="tag">AUTOFACT · NATIVE DESKTOP · ALPHA.7</p><h1>Menos ruido.<br>Más legibilidad.</h1><p>Incremento real sobre alpha.6: seis filtros de avisos, texto contextual más grande y nombres escritos mediante el sistema operativo.</p><section><b>169 / 172</b> pruebas Rust Linux / Windows-target bajo Wine<br><b>3 configuraciones</b> de UX · 16 comprobaciones cada una · 9 procesos · 15 capturas<br><b>186 estados</b> iguales Linux/Wine · 8 checkpoints de traza iguales</section><h2>Implementado y comprobado</h2><ul><li>Filtros visuales de seis categorías: tarjetas e iconos, sin cambiar máquinas ni reglas.</li><li>Recuperación de todos los avisos mediante un botón.</li><li>Texto contextual ampliado sin cambiar cámara ni áreas de clic.</li><li>Nombre exacto “Minería José ñ” confirmado, guardado y restaurado en otro proceso.</li><li>Opciones independientes con checksum; corrupción aislada revierte a valores seguros sin borrar marcadores válidos.</li></ul><h2>Capturas de la ventana real</h2>''']
for folder,name,title in [('ux-wine-03','02-preferencias.png','Seis categorías y texto contextual: no escalado global/DPI'),('ux-wine-03','03-hud-grande-filtrado.png','HUD con filtros y recuperación de avisos'),('ux-wine-03','04-marcador-unicode.png','Nombre Unicode exacto mediante entrada del SO'),('ux-wine-cpu','05-unicode-restaurado.png','Restauración también con respaldo CPU')]:
 im=Image.open(A/folder/name).convert('RGB');im.thumbnail((900,670));buf=io.BytesIO();im.save(buf,format='JPEG',quality=80)
 parts.append('<figure><img alt="'+html.escape(title)+'" src="data:image/jpeg;base64,'+base64.b64encode(buf.getvalue()).decode()+'"><figcaption>'+html.escape(title)+' · Windows PE / Wine, escritorio virtual. Captura reducida.</figcaption></figure>')
parts.append('''<h2>Qué se corrigió al probar</h2><p>X11 consultaba la configuración regional en vez de activar LC_CTYPE del entorno antes de XIM. Se activa ahora y se refrescan cambios de teclado. Se protege además el límite del buffer XIM. El diagnóstico separó las asignaciones efímeras de xdotool de la entrada real: teclas estables en Xvfb y SendInput Unicode del SO en Wine, sin comandos directos al juego.</p><p>Una prueba antigua de HUD perdía clics con esperas fijas: ahora espera frames observados, conservando sus aserciones visuales, del mundo y de los backups. Los intentos fallidos se conservan como diagnóstico, no como evidencia aprobada.</p><h2>Regresión</h2><section>Mapa/juego: 16 checks en cada una de Linux/OpenGL, Windows-Wine/OpenGL y Windows-Wine/CPU; 6 procesos y 27 capturas.<br>Continuidad HUD: 6 procesos. Ciclo de vida: 12 procesos. Nueve procesos adicionales del nuevo UX.<br>Replay: 186 estados actuales y observaciones históricas iguales. Trece mapas históricos difieren solo en GENERATED/VEIN por el cambio de materialización ya documentado en alpha.6. Ocho trazas iguales.</section><h2>Límites y pendientes</h2><p><b>No es certificación Windows real, GPU física, DPI ni rendimiento.</b> Wine/Mesa software y ventanas en Xvfb. No se ejecutó CI remoto ni QA del jugador. Entrada española verificada, no todos los teclados, IME, pegado o grafemas.</p><p>El escalado global/DPI y las señales de puertos sobre máquinas existentes siguen pendientes. La tipografía ampliada de este incremento solo cubre textos contextuales. No hay servicio autónomo fuera de la sesión activa ni observación de la PC del jugador.</p><small>Ejecutable Windows SHA256: <code>'''+sha(win)+'''</code><br>Detalle reproducible y manifiesto: QA_AUTONOMO.md y ESTADO.json.</small></main></html>''')
(A/'INFORME_QA_ALPHA7.html').write_text(''.join(parts))
name='autofact-native-alpha.7-windows-x86_64'
members={'Autofact.exe':raw,'LEEME.md':(R/'LEEME_INTERFAZ_ALPHA7.md').read_bytes(),'LEEME_MAPA_ALPHA6.md':(R/'LEEME_MAPA_ALPHA6.md').read_bytes(),'QA_AUTONOMO.md':(R/'QA_AUTONOMO.md').read_bytes(),'ESTADO.json':(A/'estado.json').read_bytes(),'INFORME_QA.html':(A/'INFORME_QA_ALPHA7.html').read_bytes(),'Iniciar-CPU.cmd':b'@echo off\r\nstart "" "%~dp0Autofact.exe" --cpu\r\n'}
for folder in accepted:
 filename='ventana-resultados.json'if folder.startswith('ciclo-')else'resultados.json';members['pruebas/'+folder+'/'+filename]=(A/folder/filename).read_bytes()
for p in ['replay-comparado.json','sonda-win32.txt']:members['pruebas/'+p]=(A/p).read_bytes()
with zipfile.ZipFile(R/'releases/autofact-native-alpha.6-windows-x86_64.zip')as old:
 for p in old.namelist():
  if '/licencias/'in p and not p.endswith('/'):members['licencias/'+p.split('/licencias/',1)[1]]=old.read(p)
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
