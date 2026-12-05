#!/usr/bin/env python3
"""Native runtime packages: no saves, credentials, caches or evidence directories."""
from pathlib import Path
import argparse, hashlib, json, plistlib, re, shutil, subprocess, tarfile, tempfile, zipfile
ROOT=Path(__file__).resolve().parents[2]
PLATFORMS=('linux-x86_64','windows-x86_64','macos-arm64','macos-x86_64')
LEGAL=['LICENSE-MIT','LICENSE-APACHE','docs/legal/THIRD_PARTY_NOTICES.md','crates/autofact-render/ui-assets/FONT-LICENSE.txt','vendor/minifb/LICENSE-MIT','vendor/minifb/LICENSE-APACHE']
def package(binary,platform,sha,output):
    if platform not in PLATFORMS or not re.fullmatch(r'[0-9a-f]{40}',sha):raise ValueError('Invalid platform/SHA')
    binary=Path(binary).resolve();output=Path(output).resolve();output.mkdir(parents=True,exist_ok=True)
    if not binary.is_file():raise FileNotFoundError(binary)
    with tempfile.TemporaryDirectory(prefix='autofact-package-') as tmp:
        root=Path(tmp)/'Autofact';root.mkdir()
        if platform.startswith('macos'):
            app=root/'Autofact.app'/'Contents';(app/'MacOS').mkdir(parents=True)
            executable=app/'MacOS'/'autofact';shutil.copy2(binary,executable);executable.chmod(0o755)
            (app/'Info.plist').write_bytes(plistlib.dumps(dict(CFBundleExecutable='autofact',CFBundleIdentifier='com.omarpvp.autofact',CFBundleName='Autofact',CFBundlePackageType='APPL',CFBundleShortVersionString='0.1.0',CFBundleVersion='1',LSMinimumSystemVersion='11.0',NSHighResolutionCapable=True,AutofactCommit=sha)))
            # Ad-hoc signature is structural, not Developer ID signing/notarization.
            subprocess.run(['codesign','--force','--deep','--sign','-',str(app.parent)],check=True)
            subprocess.run(['codesign','--verify','--deep','--strict',str(app.parent)],check=True)
        else:
            executable=root/('autofact.exe' if platform.startswith('windows') else 'autofact')
            shutil.copy2(binary,executable);executable.chmod(0o755)
        for name in LEGAL:
            p=ROOT/name
            if not p.is_file():raise FileNotFoundError('Required legal notice: '+str(p))
            dest=root/'licenses'/name;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(p,dest)
        for name in ['docs/guides/LAN_COOP.md','docs/guides/AUTOMATIC_RELEASES.md']:
            shutil.copy2(ROOT/name,root/Path(name).name)
        metadata=dict(commit=sha,platform=platform,binary_sha256=hashlib.sha256(executable.read_bytes()).hexdigest(),channel='development',signed_by_developer=False,notarized=False)
        (root/'BUILD.json').write_text(json.dumps(metadata,indent=2)+'\n')
        (root/'LEEME.txt').write_text('Autofact · compilación de desarrollo\nCommit: '+sha+'\nConsulta AUTOMATIC_RELEASES.md para ejecución y advertencias.\nNo certificado para hardware físico; sin firma de editor/Developer ID ni notarización.\nLAN v3: usar el mismo commit en los dos jugadores. No abrir puertos a Internet.\nGuardados no incluidos. No modifica el firewall.\n',encoding='utf-8')
        name=f'Autofact-{platform}-{sha}'
        if platform.startswith('linux'):
            dest=output/(name+'.tar.gz')
            with tarfile.open(dest,'w:gz') as z:z.add(root,arcname='Autofact')
        else:
            dest=output/(name+'.zip')
            with zipfile.ZipFile(dest,'w',zipfile.ZIP_DEFLATED) as z:
                for p in sorted(root.rglob('*')):
                    if p.is_file():z.write(p,p.relative_to(root.parent))
        print(dest);return dest
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True);p.add_argument('--platform',choices=PLATFORMS,required=True);p.add_argument('--sha',required=True);p.add_argument('--output',default='.cache/packages');a=p.parse_args();package(a.binary,a.platform,a.sha,a.output)
