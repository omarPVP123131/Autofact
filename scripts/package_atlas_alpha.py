#!/usr/bin/env python3
"""Fail-closed alpha.6 package + compact, offline visual QA report. Never repack alpha.5."""
from pathlib import Path
import json,re,hashlib,zipfile,struct,io,base64,html
from PIL import Image
R=Path(__file__).resolve().parents[1];A=R/'pruebas-alpha6';sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
load=lambda p:json.loads(p.read_text())
win=R/'target/x86_64-pc-windows-gnu/release/autofact.exe';linux=R/'target/release/autofact'
for name,n in [('pruebas-linux.txt',158),('pruebas-wine.txt',161)]:
 s=(A/name).read_text();assert sum(map(int,re.findall(r'test result: ok\. (\d+) passed; 0 failed;',s)))==n and 'test result: FAILED'not in s
assert (A/'formato.txt').read_text()==''
for name in ['check-sin-ventana.txt','check-cpu-windows.txt','compilacion-linux.txt','compilacion-windows.txt']:
 text=(A/name).read_text();assert 'Finished'in text and 'error:'not in text
assert 'WIN32_HANDLE_PROBE PASS:'in (A/'sonda-win32.txt').read_text()
platforms=[('atlas-linux-canonico',linux,'OpenGL / Mesa software'),('atlas-wine-02',win,'OpenGL / Mesa software'),('atlas-wine-cpu-02',win,'CPU')]
reports=[]
for folder,binary,backend in platforms:
 report=load(A/folder/'resultados.json');assert report['passed']and len(report['checks'])==16 and len(report['screenshots'])==9 and report['process_launches']==2
 assert report['binary_sha256']==sha(binary)and report['backend']==backend,(folder,'stale executable')
 assert not (A/folder/'FALLO.txt').exists();reports.append(report)
for folder,binary in [('hud-linux',linux),('hud-wine',win),('hud-wine-cpu',win)]:
 report=load(A/folder/'resultados.json');assert report['passed']and report['binary_sha256']==sha(binary)and report['screenshots']==7
 assert all(report['continuity'][key]for key in ['restart_restores_goal_and_destination','changed_save_copies_previous_bytes_to_bak','unchanged_save_preserves_backup'])
for folder in ['ciclo-linux','ciclo-wine']:
 report=load(A/folder/'ventana-resultados.json');assert report['passed']and report['process_launches']==6 and 'alpha.6'in report['version'];assert report['opengl_windows_verified']==5 and report['cpu_windows_verified']==1
replay=load(A/'replay-comparado.json');assert replay['passed']and replay['current_platform_map_matches']==186 and replay['historical_observation_matches']==186 and len(replay['intentional_generation_delta'])==13 and replay['trace_matches']==8
raw=win.read_bytes();pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[:2]==b'MZ'and raw[pe:pe+4]==b'PE\0\0'and struct.unpack_from('<H',raw,pe+4)[0]==0x8664 and struct.unpack_from('<H',raw,pe+24+68)[0]==2
sources=[]
for d in ['crates','vendor','scripts','.github']:sources.extend(p for p in (R/d).rglob('*')if p.is_file()and '__pycache__'not in p.parts)
sources.extend(R/p for p in ['Cargo.toml','Cargo.lock','LEEME_MAPA_ALPHA6.md','QA_AUTONOMO.md'])
status={'version':'0.9-native-alpha.6','windows_executable_sha256':sha(win),'linux_executable_sha256':sha(linux),'rust_linux_tests':158,'rust_windows_tests_under_wine':161,'new_rust_tests_since_alpha5':15,'atlas_checks_per_backend':16,'atlas_backends':[r['backend']+' / '+r['platform']for r in reports],'atlas_process_launches':6,'atlas_screenshots':27,'lifecycle_process_launches':12,'hud_continuity_process_launches':6,'replay_current_platform_matches':186,'replay_historical_observation_matches':186,'replay_historical_map_delta':13,'delta_record_types':['GENERATED','VEIN'],'trace_matches':8,'native_renderer':'Rust/OpenGL 3.3; no browser runtime','map_format_changed':False,'real_windows_verified':False,'physical_gpu_verified':False,'remote_ci_executed':False,'player_qa_performed':False,'unattended_service_installed':False,'general_hud_scaling_implemented':False,'alert_filters_implemented':False,'marker_name_entry':'physical A-Z/0-9/space/hyphen; shift capitals, Unicode storage; no IME/paste','source_sha256':{p.relative_to(R).as_posix():sha(p)for p in sorted(sources)}}
(A/'estado.json').write_text(json.dumps(status,ensure_ascii=False,indent=2)+'\n')
# Offline report embeds real screenshots as resized JPEG previews, never generated imagery.
shotnames=[('01-mapa-marcador.png','Mapa y marcador personal'),('04-construccion-valida.png','Colocación válida'),('05-construccion-bloqueada.png','Colocación bloqueada'),('06-entrada-salida.png','Orientación de transporte'),('07-confirmacion.png','Confirmación antes de reemplazar'),('08-error-guardar.png','Fallo real de guardado: sesión conservada')]
parts=['<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Autofact · QA alpha.6</title><style>body{margin:0;background:#0c141e;color:#dbe7ed;font:16px/1.6 system-ui,sans-serif}main{max-width:1080px;margin:auto;padding:36px 22px}h1{font-size:36px;line-height:1.1}h2{color:#eeb574}small{color:#9eb4c2}.tag{color:#65ddc6;font-weight:bold;letter-spacing:.12em}section,figure{background:#14212c;border:1px solid #2a4355;border-radius:12px;padding:22px;margin:20px 0}figure{padding:12px}img{width:100%;border-radius:6px}figcaption{padding:10px;color:#efbc86}.stats{display:flex;gap:20px;flex-wrap:wrap}.stats b{font-size:30px;color:#70e3cd}.stats div{flex:1;min-width:180px}li{margin:6px 0}code{overflow-wrap:anywhere}a{color:#6cdccd}</style><main><p class="tag">AUTOFACT / NATIVE DESKTOP / ALPHA.6</p><h1>Ver, jugar, comprobar.<br>Sin esperar tus capturas.</h1><p>Entrega de desarrollo con evidencia de la ventana real. No certificación Windows/GPU ni aprobación del jugador.</p><section class="stats"><div><b>158 / 161</b><br>pruebas Rust Linux / Windows-Wine</div><div><b>3</b><br>backends/plataformas del piloto</div><div><b>186</b><br>estados de replay iguales entre plataformas</div></section><h2>Lo implementado</h2><ul><li>Mapa F4, zoom/paneo y hasta 12 marcadores con nombre y persistencia asociada a la partida.</li><li>Huella de construcción, estado válido/bloqueado y orientación de transporte.</li><li>Confirmación para Nueva/Demo con guardar, descartar o cancelar; errores conservan el mundo.</li><li>Piloto que observa controles y usa teclado/ratón reales, con estados, capturas y validaciones independientes.</li></ul><h2>Prueba visual · Windows PE / Wine / OpenGL Mesa</h2>']
for filename,title in shotnames:
 im=Image.open(A/'atlas-wine-02'/filename).convert('RGB');im.thumbnail((880,656));buf=io.BytesIO();im.save(buf,format='JPEG',quality=80);uri=base64.b64encode(buf.getvalue()).decode();parts.append(f'<figure><img alt="{html.escape(title)}" src="data:image/jpeg;base64,{uri}"><figcaption>{html.escape(title)} · captura real, reducida para este informe</figcaption></figure>')
parts.append('<h2>Qué recorrió el piloto</h2><section><ol>'+''.join('<li>'+html.escape(x)+'</li>'for x in reports[1]['checks'])+'</ol></section><h2>Defectos encontrados y corregidos</h2><ul><li>La cámara generaba terreno persistente en pausa: el render ahora no altera los datos guardables.</li><li>Un clic mantenido podía atravesar la confirmación: se bloquea hasta liberar el ratón.</li></ul><h2>Regresión, no promesa de paridad universal</h2><p>12 procesos de ciclo de vida, 6 de continuidad HUD y 6 del nuevo piloto. Replay: 24 escenarios / 186 estados Linux-Wine iguales y 186 observaciones iguales al histórico; 180 acciones ejercidas, 6 controles ausentes. Trece mapas históricos difieren solo en GENERATED/VEIN por el cambio de materialización. Ocho checkpoints de traza iguales.</p><section><b>Límites explícitos</b><p>Wine/Mesa no es Windows real ni GPU física. Muestras de píxeles y revisión de capturas, no OCR ni revisión exhaustiva. Sin ejecución remota de CI ni servicio 24/7. Escalado general de HUD/DPI, filtros de avisos y editor IME completo siguen pendientes.</p><p>La autonomía opera dentro de una sesión activa del asistente: no observa tu escritorio ni sigue trabajando cuando termina la sesión.</p></section><small>EXE SHA256: <code>'+sha(win)+'</code><br>Detalle reproducible: QA_AUTONOMO.md · manifiesto: ESTADO.json del ZIP.</small></main></html>')
(A/'INFORME_QA_ALPHA6.html').write_text(''.join(parts))
name='autofact-native-alpha.6-windows-x86_64';members={'Autofact.exe':raw,'LEEME.md':(R/'LEEME_MAPA_ALPHA6.md').read_bytes(),'LEEME_CONTINUIDAD_ALPHA5.md':(R/'LEEME_CONTINUIDAD_ALPHA5.md').read_bytes(),'LEEME_HUD_ALPHA4.md':(R/'LEEME_HUD_ALPHA4.md').read_bytes(),'QA_AUTONOMO.md':(R/'QA_AUTONOMO.md').read_bytes(),'ESTADO.json':(A/'estado.json').read_bytes(),'INFORME_QA.html':(A/'INFORME_QA_ALPHA6.html').read_bytes(),'Iniciar-CPU.cmd':b'@echo off\r\nstart "" "%~dp0Autofact.exe" --cpu\r\n'}
for folder,_,_ in platforms:members['pruebas/'+folder+'/resultados.json']=(A/folder/'resultados.json').read_bytes()
for p in ['replay-comparado.json','sonda-win32.txt','ciclo-wine/ventana-resultados.json','hud-wine/resultados.json','hud-wine-cpu/resultados.json']:members['pruebas/'+p]=(A/p).read_bytes()
with zipfile.ZipFile(R/'releases/autofact-native-alpha.5-windows-x86_64.zip')as old:
 for p in old.namelist():
  if '/licencias/'in p and not p.endswith('/'):members['licencias/'+p.split('/licencias/',1)[1]]=old.read(p)
members['SHA256SUMS.txt']=''.join(hashlib.sha256(b).hexdigest()+'  '+p+'\n'for p,b in sorted(members.items())).encode()
release=R/'releases'/(name+'.zip')
with zipfile.ZipFile(release,'w',zipfile.ZIP_DEFLATED,compresslevel=9)as z:
 for p,b in sorted(members.items()):z.writestr(name+'/'+p,b)
with zipfile.ZipFile(release)as z:
 assert z.testzip()is None
 for line in z.read(name+'/SHA256SUMS.txt').decode().splitlines():
  h,p=line.split('  ',1);assert hashlib.sha256(z.read(name+'/'+p)).hexdigest()==h
archives=sorted(list((R/'releases').glob('*.zip'))+list((R/'releases').glob('*.tar.gz')))
(R/'releases/SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+p.name+'\n'for p in archives))
print('alpha.6 evidence gate + ZIP CRC/per-member SHA256 PASS:',release,'bytes:',release.stat().st_size,'MD5:',hashlib.md5(release.read_bytes()).hexdigest(),'SHA256:',sha(release))
