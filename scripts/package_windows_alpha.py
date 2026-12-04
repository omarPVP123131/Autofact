#!/usr/bin/env python3
"""Package the Windows preview against frozen evidence and verify every ZIP member."""
from pathlib import Path
import hashlib,json,zipfile,tarfile,tempfile,shutil
R=Path(__file__).resolve().parents[1];A=R/'pruebas-windows';state=json.loads((A/'estado.json').read_text(encoding='utf-8'))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert state['version']=='0.9-native-alpha.3' and not state['full_parity_certified'] and not state['real_windows_os_verified']
assert state['rust_windows_tests_under_wine']==112 and state['windows_pe_gui_processes_under_wine']==6
for p,h in state['source_sha256'].items():assert sha(R/p)==h,p
binary=R/'target/x86_64-pc-windows-gnu/release/autofact.exe';assert sha(binary)==state['binary_sha256']
name='autofact-native-alpha.3-windows-x86_64';release=R/'releases'/(name+'.zip');release.parent.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(prefix='autofact-win-package-')as tmp:
 folder=Path(tmp)/name;folder.mkdir();shutil.copy2(binary,folder/'Autofact.exe');shutil.copy2(R/'LEEME_WINDOWS.md',folder/'LEEME.md')
 for source,dest in [('estado.json','ESTADO.json'),('matriz-paridad.json','MATRIZ-PARIDAD.json'),('paridad-replay.json','REPLAY.json'),('ventana-wine/ventana-resultados.json','VENTANA-WINE.json')]:shutil.copy2(A/source,folder/dest)
 (folder/'Iniciar-CPU.cmd').write_bytes(b'@echo off\r\nstart "" "%~dp0Autofact.exe" --cpu\r\n')
 licenses=folder/'licencias';licenses.mkdir()
 with tarfile.open(R.parent/'archivo-historico/autofact-linux-x86_64-native-dev.tar.gz')as t:(licenses/'FONT-LICENSE.txt').write_bytes(t.extractfile('autofact-linux-x86_64-native-dev/FONT-LICENSE.txt').read())
 for file in ['LICENSE-MIT','LICENSE-APACHE','AUTOFACT-PATCH.md']:shutil.copy2(R/'vendor/minifb'/file,licenses/('minifb-'+file))
 (folder/'SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+p.relative_to(folder).as_posix()+'\n'for p in sorted(folder.rglob('*'))if p.is_file()),encoding='utf-8')
 with zipfile.ZipFile(release,'w',zipfile.ZIP_DEFLATED,compresslevel=9)as z:
  for p in sorted(folder.rglob('*')):
   if p.is_file():z.write(p,name+'/'+p.relative_to(folder).as_posix())
with zipfile.ZipFile(release)as z:
 assert z.testzip()is None
 for line in z.read(name+'/SHA256SUMS.txt').decode().splitlines():
  h,n=line.split('  ',1);assert hashlib.sha256(z.read(name+'/'+n)).hexdigest()==h,n
 assert hashlib.sha256(z.read(name+'/Autofact.exe')).hexdigest()==state['binary_sha256']
# Preserve the already delivered Linux archive and record both distributions.
archives=sorted(list(release.parent.glob('*.zip'))+list(release.parent.glob('*.tar.gz')))
(release.parent/'SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+p.name+'\n'for p in archives),encoding='utf-8')
print('Verified Windows preview ZIP:',release,'bytes:',release.stat().st_size,'sha256:',sha(release))
