#!/usr/bin/env python3
"""Draft -> download/hash verification -> publish. No replacement of a published build."""
from pathlib import Path
import argparse,hashlib,json,os,re,subprocess,tempfile,tarfile,zipfile
from package_native import PLATFORMS

def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def gh(*args):return subprocess.check_output(['gh',*args],text=True)
def verify_package(path,platform,sha):
    executable=('Autofact/Autofact.app/Contents/MacOS/autofact' if platform.startswith('macos') else 'Autofact/'+('autofact.exe' if platform.startswith('windows') else 'autofact'))
    if platform.startswith('linux'):
        with tarfile.open(path) as archive:
            metadata=json.load(archive.extractfile('Autofact/BUILD.json'))
            binary=archive.extractfile(executable).read()
    else:
        with zipfile.ZipFile(path) as archive:
            metadata=json.loads(archive.read('Autofact/BUILD.json'))
            binary=archive.read(executable)
    if metadata['commit']!=sha or metadata['platform']!=platform or metadata['binary_sha256']!=hashlib.sha256(binary).hexdigest():
        raise ValueError('Package identity/hash mismatch: '+path.name)

def prepare(directory,sha):
    if not re.fullmatch('[0-9a-f]{40}',sha):raise ValueError('Invalid SHA')
    directory=Path(directory);files=[]
    for platform in PLATFORMS:
        p=directory/f'Autofact-{platform}-{sha}.{ "tar.gz" if platform.startswith("linux") else "zip" }'
        if not p.is_file() or p.stat().st_size==0:raise ValueError('Missing/empty package: '+p.name)
        verify_package(p,platform,sha)
        files.append(p)
    manifest=dict(commit=sha,channel='development',packages=[dict(name=p.name,bytes=p.stat().st_size,sha256=digest(p))for p in files])
    (directory/'RELEASE.json').write_text(json.dumps(manifest,indent=2)+'\n');files.append(directory/'RELEASE.json')
    (directory/'SHA256SUMS').write_text(''.join(f'{digest(p)}  {p.name}\n'for p in files));files.append(directory/'SHA256SUMS')
    return files

def publish(directory,sha):
    files=prepare(directory,sha);tag='dev-'+sha
    # Only the protected workflow's push-to-main job is allowed to call this publisher.
    if os.environ.get('GITHUB_EVENT_NAME')!='push' or os.environ.get('GITHUB_REF')!='refs/heads/main' or os.environ.get('GITHUB_SHA')!=sha:raise RuntimeError('Publication is restricted to the exact main push')
    ref_path='repos/'+os.environ['GITHUB_REPOSITORY']+'/git/ref/tags/'+tag
    ref_check=subprocess.run(['gh','api',ref_path],capture_output=True,text=True)
    if ref_check.returncode:
        gh('api','repos/'+os.environ['GITHUB_REPOSITORY']+'/git/refs','-f','ref=refs/tags/'+tag,'-f','sha='+sha)
    ref=json.loads(gh('api',ref_path))
    if ref['object']['type']!='commit' or ref['object']['sha']!=sha:raise RuntimeError('Tag commit mismatch')
    exists=subprocess.run(['gh','release','view',tag,'--json','isDraft,targetCommitish,assets'],capture_output=True,text=True)
    if exists.returncode:
        # A non-404/auth/network problem must fail creation, never report a successful publication.
        notes=Path(directory)/'release-notes.md'
        notes.write_text(f'Compilación automática de desarrollo del commit `{sha}`.\n\nWindows x86_64, Linux x86_64, macOS Intel y Apple Silicon. Sin firma de editor/Developer ID ni notarización. Consulte AUTOMATIC_RELEASES.md dentro del paquete.\n\nCI: '+os.environ['GITHUB_SERVER_URL']+'/'+os.environ['GITHUB_REPOSITORY']+'/actions/runs/'+os.environ['GITHUB_RUN_ID']+'\n\nNo certifica dos PC físicos, Wi-Fi, audio escuchado ni GPU/DPI. LAN v3 requiere la misma compilación. No promociona r9.\n')
        gh('release','create',tag,'--target',sha,'--draft','--prerelease','--title','Autofact · desarrollo '+sha[:7],'--notes-file',str(notes),*[str(p)for p in files])
    info=json.loads(gh('release','view',tag,'--json','isDraft,targetCommitish,assets'))
    if info['targetCommitish']!=sha:raise RuntimeError('Release commit mismatch')
    if info['isDraft']:
        # Repair an interrupted draft only, never overwrite published assets.
        gh('release','upload',tag,*[str(p)for p in files],'--clobber')
    expected={p.name for p in files}
    info=json.loads(gh('release','view',tag,'--json','assets,isDraft'))
    if {a['name']for a in info['assets']}!=expected:raise RuntimeError('Unexpected/missing release assets')
    with tempfile.TemporaryDirectory(prefix='autofact-release-verify-') as tmp:
        gh('release','download',tag,'--dir',tmp)
        for p in files:
            q=Path(tmp)/p.name
            if not q.is_file() or digest(q)!=digest(p):raise RuntimeError('Remote asset hash mismatch: '+p.name)
    if info['isDraft']:gh('release','edit',tag,'--draft=false')
    print(gh('release','view',tag,'--json','url'))
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--directory',required=True);p.add_argument('--sha',required=True);a=p.parse_args();publish(a.directory,a.sha)
