#!/usr/bin/env python3
"""Evidence gate for this GNU/Wine Windows preview. Never certifies real Windows."""
from pathlib import Path
import json,re,struct,hashlib,subprocess
R=Path(__file__).resolve().parents[1];A=R/'pruebas-windows';binary=R/'target/x86_64-pc-windows-gnu/release/autofact.exe'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def load(p):return json.loads(p.read_text(encoding='utf-8-sig'))
def counts(name,expected):
 text=(A/name).read_text(encoding='utf-8');n=[int(x)for x in re.findall(r'test result: ok\. (\d+) passed; 0 failed;',text)]
 assert n and sum(n)==expected and 'test result: FAILED'not in text,(name,n)
counts('pruebas-wine.txt',112);counts('regresion-linux.txt',109)
window=load(A/'ventana-wine/ventana-resultados.json');replay=load(A/'paridad-replay.json')
linux_window=load(A/'ventana-linux-regresion/ventana-resultados.json');assert linux_window['passed'] and not linux_window['compatibility_layer'] and linux_window['process_launches']==6 and linux_window['opengl_windows_verified']==5 and linux_window['cpu_windows_verified']==1
assert window['passed']and window['compatibility_layer']and 'alpha.3'in window['version']and window['process_launches']==6
assert window['opengl_windows_verified']==5 and window['cpu_windows_verified']==1 and window['unicode_data_path_used']
assert len(window['cases'])==6 and all(x['passed']for x in window['cases'])
log=(A/'ventana-wine/ventana.log').read_text(encoding='utf-8');assert log.count('Renderer: OpenGL 3.3;')==5 and log.count('Renderer: CPU diagnóstico 2D')==1
assert replay['passed']and replay['checkpoints']==186 and replay['actions_exercised']==180 and replay['not_exercised']==6 and replay['trace_matches']==8 and not replay['browser_rerun']
assert 'WIN32_HANDLE_PROBE PASS:'in (A/'sonda-hwnd.txt').read_text(encoding='utf-8')
assert (A/'formato.txt').read_text(encoding='utf-8')==''
data=binary.read_bytes();assert data[:2]==b'MZ';pe=struct.unpack_from('<I',data,0x3c)[0];assert data[pe:pe+4]==b'PE\0\0'
assert struct.unpack_from('<H',data,pe+4)[0]==0x8664
optional=pe+24;assert struct.unpack_from('<H',data,optional)[0]==0x20b and struct.unpack_from('<H',data,optional+68)[0]==2
assert struct.unpack_from('<I',data,optional+112+4*8)[0]==0 # No Authenticode certificate
imports=subprocess.check_output(['x86_64-w64-mingw32-objdump','-p',str(binary)],text=True)
dlls=sorted(set(re.findall(r'DLL Name:\s+(\S+)',imports)),key=str.casefold)
allowed={'gdi32.dll','kernel32.dll','opengl32.dll','user32.dll','api-ms-win-core-synch-l1-2-0.dll','ntdll.dll','userenv.dll','ws2_32.dll','bcryptprimitives.dll','msvcrt.dll'}
assert set(x.lower()for x in dlls)<=allowed,dlls
(A/'dependencias-pe.txt').write_text('Subsystem: Windows GUI (PE32+ x64)\n'+'\n'.join(dlls)+'\n',encoding='utf-8')
sources=[]
for folder in ['crates','vendor']:sources +=[p for p in(R/folder).rglob('*')if p.is_file()]
sources +=[R/p for p in ['Cargo.toml','Cargo.lock','scripts/test_native_desktop.py','scripts/test_windows_native.ps1','scripts/prepare_windows_replay.py','scripts/compare_windows_replays.py','scripts/build_windows_status.py','scripts/package_windows_alpha.py','.github/workflows/native.yml','LEEME_WINDOWS.md']]
status={'version':'0.9-native-alpha.3','delivery':'Windows x64 portable preview','build_target':'x86_64-pc-windows-gnu','binary_format':'PE32+ AMD64 GUI','binary_sha256':sha(binary),'authenticode_signed':False,'rust_windows_tests_under_wine':112,'rust_windows_library_tests_under_wine':110,'rust_windows_cli_tests_under_wine':2,'rust_linux_regression_tests':109,'linux_regression_gui_processes':6,'windows_specific_path_tests':6,'win32_hwnd_hinstance_and_close_probe_under_wine':True,'windows_pe_gui_processes_under_wine':6,'opengl_3_3_processes_under_wine':5,'cpu_processes_under_wine':1,'unicode_data_path_io_under_wine':True,'replay_scenarios':24,'replay_checkpoints_equal_linux':186,'replay_actions_exercised':180,'replay_not_exercised':6,'core_trace_matches':8,'historical_web_replay_matches':186,'browser_rerun':False,'real_windows_os_verified':False,'msvc_host_job_prepared':True,'remote_ci_executed':False,'physical_gpu_verified':False,'full_parity_certified':False,'system_dll_imports':dlls,'source_sha256':{str(p.relative_to(R)):sha(p)for p in sorted(sources)}}
(A/'estado.json').write_text(json.dumps(status,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
matrix=[
 {'area':'Ejecutable Windows x64 GUI','status':'verificado_cross_build_y_Wine','evidence':'compilacion-gnu.txt, estado.json'},
 {'area':'HWND/HINSTANCE, X y Alt+F4 sin destruir antes de confirmar','status':'verificado_bajo_Wine','evidence':'sonda-hwnd.txt'},
 {'area':'Lógica core, guardado y rutas de Windows','status':'verificado_bajo_Wine','evidence':'112 pruebas Rust; no es Windows real'},
 {'area':'Inicio, error de carga, cancelar, guardar y descartar','status':'verificado_bajo_Wine','evidence':'6 procesos: 5 OpenGL y 1 CPU; ventana-wine/'},
 {'area':'Mismos estados y controles que Linux en batería acotada','status':'verificado_harness','evidence':'24/186; 180 acciones ejercitadas, 6 ausentes; paridad-replay.json'},
 {'area':'Referencia web','status':'coincide_evidencia_historica','evidence':'186/186 estados; HTML sin modificar; navegador no reejecutado'},
 {'area':'Windows/MSVC en CI','status':'preparado_no_ejecutado','evidence':'.github/workflows/native.yml, test_windows_native.ps1'},
 {'area':'Windows 10/11 y GPU/driver reales','status':'pendiente','evidence':'Wine/Mesa no certifica Windows ni hardware'},
 {'area':'Recorrido completo con controles OS de inventario/construcción/investigación','status':'pendiente','evidence':'El harness y el inicio/cierre no lo sustituyen'},
 {'area':'Visual, resoluciones, DPI, foco, teclado ES y varios monitores','status':'pendiente','evidence':'Solo cliente inicial 1100x820 en X11 virtual'},
 {'area':'Partidas largas, rendimiento, audio y recuperación','status':'pendiente','evidence':'Sin certificación; sin autosave/copia rotatoria'},
 {'area':'Firma, instalador y distribución estable','status':'pendiente','evidence':'ZIP portable sin firma; alfa de desarrollo'},
]
(A/'matriz-paridad.json').write_text(json.dumps({'full_parity_certified':False,'items':matrix},ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print('Windows preview evidence gate PASS. 112 Wine tests, 6 PE GUI processes, 186 replay matches, 8 trace matches. Real Windows/full parity NOT certified.')
