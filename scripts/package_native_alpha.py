#!/usr/bin/env python3
"""Package native alpha.2 only; historical parity evidence stays immutable."""
from pathlib import Path
import hashlib,json,tarfile,tempfile,shutil,re
R=Path(__file__).resolve().parents[1];P=R/'pruebas-nativas';state=json.loads((P/'estado.json').read_text())
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
assert state['version']=='0.9-native-alpha.2'
assert state['native_window_e2e_passed']and state['rust_library_tests_passed']==107 and state['rust_cli_tests_passed']==2
window=json.loads((P/'ventana-resultados.json').read_text());assert window['passed']and window['process_launches']==6 and len(window['cases'])==6 and all(x['passed']for x in window['cases'])
log=(P/'pruebas-rust.txt').read_text();counts=[int(x)for x in re.findall(r'test result: ok\. (\d+) passed; 0 failed;',log)];assert sum(counts)==109 and 75 in counts and 32 in counts and 2 in counts and 'test result: FAILED'not in log
for p,h in state['source_sha256'].items():assert sha(R/p)==h,p
binary=R/'target/release/autofact';assert sha(binary)==state['binary_sha256']
name='autofact-native-alpha.2-linux-x86_64';release=R/'releases'/(name+'.tar.gz');release.parent.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(prefix='autofact-package-')as tmp:
 folder=Path(tmp)/name;folder.mkdir();shutil.copy2(binary,folder/'autofact');shutil.copy2(R/'LEEME_NATIVO.md',folder/'LEEME.md');shutil.copy2(P/'estado.json',folder/'PRUEBAS.json');shutil.copy2(P/'ventana-resultados.json',folder/'VENTANA.json')
 licenses=folder/'licencias';licenses.mkdir()
 old=R.parent/'archivo-historico/autofact-linux-x86_64-native-dev.tar.gz'
 with tarfile.open(old)as t:(licenses/'FONT-LICENSE.txt').write_bytes(t.extractfile('autofact-linux-x86_64-native-dev/FONT-LICENSE.txt').read())
 for file in ['LICENSE-MIT','LICENSE-APACHE','AUTOFACT-PATCH.md']:shutil.copy2(R/'vendor/minifb'/file,licenses/('minifb-'+file))
 (folder/'SHA256SUMS.txt').write_text(''.join(sha(p)+'  '+str(p.relative_to(folder))+'\n'for p in sorted(folder.rglob('*'))if p.is_file()))
 with tarfile.open(release,'w:gz')as t:t.add(folder,arcname=name)
with tarfile.open(release)as t:
 assert hashlib.sha256(t.extractfile(name+'/autofact').read()).hexdigest()==state['binary_sha256']
 for line in t.extractfile(name+'/SHA256SUMS.txt').read().decode().splitlines():
  h,n=line.split('  ',1);assert hashlib.sha256(t.extractfile(name+'/'+n).read()).hexdigest()==h,n
(release.parent/'SHA256SUMS.txt').write_text(sha(release)+'  '+release.name+'\n')
print('Native alpha.2 verified and packaged:',release,'size:',release.stat().st_size)
