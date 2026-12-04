#!/usr/bin/env python3
"""Freeze and package alpha.5 against current native test evidence (Wine != Windows)."""
from pathlib import Path
import json,re,hashlib,zipfile,struct,tempfile,shutil
R=Path(__file__).resolve().parents[1];A=R/'pruebas-continuidad'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def load(p):return json.loads(p.read_text(encoding='utf-8'))
def tests(name,expected):
 text=(A/name).read_text(encoding='utf-8');counts=[int(x)for x in re.findall(r'test result: ok\. (\d+) passed; 0 failed;',text)]
 assert sum(counts)==expected and 'test result: FAILED'not in text,(name,counts)
tests('pruebas-linux.txt',143);tests('pruebas-windows-wine.txt',146)
linux=R/'target/release/autofact';win=R/'target/x86_64-pc-windows-gnu/release/autofact.exe'
assert (A/'formato.txt').read_text()==''
for name in ['compilacion-linux.txt','compilacion-windows.txt','check-sin-ventana.txt','check-cpu-windows.txt']:
 assert 'Finished'in (A/name).read_text(encoding='utf-8') and 'error:'not in(A/name).read_text(encoding='utf-8')
assert 'WIN32_HANDLE_PROBE PASS:'in(A/'sonda-win32.txt').read_text(encoding='utf-8')
for path,binary,cpu in [('hud-linux',linux,False),('hud-wine',win,False),('hud-wine-cpu',win,True)]:
 report=load(A/path/'resultados.json');assert report['passed']and len(report['cases'])==5 and report['screenshots']==7
 assert report['continuity']['restart_restores_goal_and_destination'] and report['continuity']['changed_save_copies_previous_bytes_to_bak'] and report['continuity']['unchanged_save_preserves_backup'] and report['continuity']['process_launches']==2
 assert report['binary_sha256']==sha(binary),(path,'stale GUI executable')
 assert report['backend']==('CPU diagnostic'if cpu else'OpenGL 3.3 software')
 assert ('Windows PE under Wine'in report['platform'])==('wine'in path)
for folder in ['ciclo-linux','ciclo-wine']:
 report=load(A/folder/'ventana-resultados.json');assert report['passed']and 'alpha.5'in report['version']and report['process_launches']==6
 assert report['opengl_windows_verified']==5 and report['cpu_windows_verified']==1 and all(c['passed']for c in report['cases'])
raw=win.read_bytes();assert raw[:2]==b'MZ';pe=struct.unpack_from('<I',raw,0x3c)[0];assert raw[pe:pe+4]==b'PE\0\0' and struct.unpack_from('<H',raw,pe+4)[0]==0x8664
assert struct.unpack_from('<H',raw,pe+24+68)[0]==2
sources=[]
for folder in ['crates','vendor','scripts']:sources += [p for p in(R/folder).rglob('*')if p.is_file()and '__pycache__'not in p.parts]
sources +=[R/p for p in ['Cargo.toml','Cargo.lock','LEEME_CONTINUIDAD_ALPHA5.md','.github/workflows/native.yml']]
status={'version':'0.9-native-alpha.5','build_target':'x86_64-pc-windows-gnu','windows_executable_sha256':sha(win),'linux_executable_sha256':sha(linux),'rust_linux_tests':143,'rust_windows_tests_under_wine':146,'new_rust_tests_since_alpha4':16,'linux_lifecycle_processes':6,'windows_pe_lifecycle_processes_under_wine':6,'hud_specific_processes':6,'hud_specific_platforms':['Linux ELF OpenGL/Mesa','Windows PE Wine OpenGL/Mesa','Windows PE Wine CPU'],'hud_scenarios_per_process':5,'hwnd_hinstance_close_probe_under_wine':True,'production_renderer':'Rust/OpenGL 3.3; no browser runtime','real_windows_verified':False,'physical_gpu_verified':False,'remote_ci_executed':False,'full_parity_certified':False,'new_full_186_replay_executed':False,'map_format_changed':False,'waypoints_and_goal_persisted':True,'map_bound_hud_extension':'HUD_NAV 1; stable non-authenticating FNV signature','previous_valid_map_backup':True,'unchanged_saves_rotate_backup':False,'actual_window_size':[1100,820],'layout_unit_test_sizes':[[1100,820],[1280,720],[1920,1080]],'limitations':['Wine/X11/Mesa software is not real Windows or physical GPU certification','HUD smoke checks pixel regions and saved-world invariance, not OCR/pixel-perfect appearance','Editable markers, full map, DPI and animation roadmap remain unfinished'],'source_sha256':{str(p.relative_to(R)):sha(p)for p in sorted(sources)}}
(A/'estado.json').write_text(json.dumps(status,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
name='autofact-native-alpha.5-windows-x86_64';release=R/'releases'/(name+'.zip')
with tempfile.TemporaryDirectory(prefix='autofact-hud-package-')as tmp:
 folder=Path(tmp)/name;folder.mkdir();shutil.copy2(win,folder/'Autofact.exe');shutil.copy2(R/'LEEME_CONTINUIDAD_ALPHA5.md',folder/'LEEME.md');shutil.copy2(A/'estado.json',folder/'ESTADO.json');shutil.copy2(R/'LEEME_HUD_ALPHA4.md',folder/'LEEME_HUD_ALPHA4.md')
 (folder/'Iniciar-CPU.cmd').write_bytes(b'@echo off\r\nstart "" "%~dp0Autofact.exe" --cpu\r\n')
 # Reuse the exact license texts already shipped with the preserved alpha.3.
 with zipfile.ZipFile(R/'releases/autofact-native-alpha.3-windows-x86_64.zip')as old:
  for member in old.namelist():
   if '/licencias/'in member and not member.endswith('/'):
    target=folder/'licencias'/member.split('/licencias/',1)[1];target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(old.read(member))
 proof=folder/'pruebas';proof.mkdir()
 for p in ['hud-wine/resultados.json','hud-wine-cpu/resultados.json','ciclo-wine/ventana-resultados.json','sonda-win32.txt']:
  target=proof/p;target.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(A/p,target)
 shots=folder/'capturas';shots.mkdir()
 for p in ['05-objetivo.png','06-causa-maquina.png','07-hud-restaurado.png']:shutil.copy2(A/'hud-wine'/p,shots/p)
 (folder/'SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+p.relative_to(folder).as_posix()+'\n'for p in sorted(folder.rglob('*'))if p.is_file()),encoding='utf-8')
 with zipfile.ZipFile(release,'w',zipfile.ZIP_DEFLATED,compresslevel=9)as z:
  for p in sorted(folder.rglob('*')):
   if p.is_file():z.write(p,name+'/'+p.relative_to(folder).as_posix())
with zipfile.ZipFile(release)as z:
 assert z.testzip()is None
 for line in z.read(name+'/SHA256SUMS.txt').decode().splitlines():
  h,p=line.split('  ',1);assert hashlib.sha256(z.read(name+'/'+p)).hexdigest()==h,p
 assert hashlib.sha256(z.read(name+'/Autofact.exe')).hexdigest()==status['windows_executable_sha256']
archives=sorted(list(release.parent.glob('*.zip'))+list(release.parent.glob('*.tar.gz')))
(release.parent/'SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+p.name+'\n'for p in archives),encoding='utf-8')
print('Alpha.5 evidence gate and ZIP verification PASS:',release,'bytes:',release.stat().st_size,'sha256:',sha(release))
