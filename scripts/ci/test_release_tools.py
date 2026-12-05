#!/usr/bin/env python3
"""Packaging contracts on dummy bytes, not platform execution certification."""
from pathlib import Path
import hashlib,io,json,os,sys,tarfile,tempfile,unittest,zipfile
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts/packaging'))
import package_native as pack
import publish_release as release
SHA='a'*40
class ReleaseTests(unittest.TestCase):
    def test_all_packages_metadata_licenses_and_executable_hash(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp=Path(tmp);binary=tmp/'autofact';binary.write_bytes(b'test bytes, not a native executable')
            for platform in pack.PLATFORMS:
                with patch.object(pack.subprocess,'run') as run:
                    p=pack.package(binary,platform,SHA,tmp/'packages')
                if platform.startswith('macos'):self.assertEqual(run.call_count,2)
                else:self.assertEqual(run.call_count,0)
                if p.name.endswith('.tar.gz'):
                    with tarfile.open(p) as z:
                        data={m.name:z.extractfile(m).read()for m in z.getmembers()if m.isfile()}
                        self.assertTrue(z.getmember('Autofact/autofact').mode&0o111)
                else:
                    with zipfile.ZipFile(p)as z:
                        data={n:z.read(n)for n in z.namelist()}
                        if platform.startswith('macos'):self.assertTrue((z.getinfo('Autofact/Autofact.app/Contents/MacOS/autofact').external_attr>>16)&0o111)
                m=json.loads(data['Autofact/BUILD.json']);self.assertEqual(m['commit'],SHA);self.assertEqual(m['platform'],platform)
                self.assertEqual(m['binary_sha256'],hashlib.sha256(binary.read_bytes()).hexdigest())
                self.assertIn('Autofact/licenses/LICENSE-MIT',data);self.assertIn('Autofact/licenses/LICENSE-APACHE',data)
                self.assertTrue(all('.git/'not in n and 'autofact.map'not in n for n in data))
                self.assertFalse(m['notarized']);self.assertFalse(m['signed_by_developer'])
                first_hash=release.digest(p)
                with patch.object(pack.subprocess,'run'):
                    self.assertEqual(release.digest(pack.package(binary,platform,SHA,tmp/'repeat')),first_hash)
            files=release.prepare(tmp/'packages',SHA)
            self.assertEqual(len(files),6)
            for line in (tmp/'packages'/'SHA256SUMS').read_text().splitlines():
                h,n=line.split('  ');self.assertEqual(h,release.digest(tmp/'packages'/n))
    def test_existing_published_release_is_verified_and_never_overwritten(self):
        self._publication_case(False)
    def test_interrupted_draft_is_repaired_then_verified_before_publish(self):
        self._publication_case(True)
    def _publication_case(self,draft):
        with tempfile.TemporaryDirectory()as tmp:
            tmp=Path(tmp);asset=tmp/'test.zip';asset.write_bytes(b'fixture');calls=[]
            def command(*args):
                calls.append(args)
                if args[:2]==('api','repos/test/autofact/git/ref/tags/dev-'+SHA):return json.dumps({'object':{'type':'commit','sha':SHA}})
                if args[:2]==('release','view'):
                    return json.dumps(dict(isDraft=draft,targetCommitish=SHA,assets=[dict(name=asset.name)],url='https://example.invalid/release'))
                if args[:2]==('release','download'):
                    (Path(args[-1])/asset.name).write_bytes(asset.read_bytes())
                return ''
            env=dict(GITHUB_EVENT_NAME='push',GITHUB_REF='refs/heads/main',GITHUB_SHA=SHA,GITHUB_REPOSITORY='test/autofact')
            with patch.object(release,'prepare',return_value=[asset]),patch.dict(os.environ,env),patch.object(release.subprocess,'run')as run,patch.object(release,'gh',side_effect=command):
                run.return_value.returncode=0
                release.publish(tmp,SHA)
            edits=[i for i,c in enumerate(calls)if c[:2]==('release','edit')]
            uploads=[i for i,c in enumerate(calls)if c[:2]==('release','upload')]
            downloads=[i for i,c in enumerate(calls)if c[:2]==('release','download')]
            self.assertEqual(len(uploads),int(draft));self.assertEqual(len(edits),int(draft))
            if draft:self.assertLess(uploads[0],downloads[0]);self.assertLess(downloads[0],edits[0])
            self.assertFalse(any(c[:2]==('release','create')for c in calls))
    def test_rejects_missing_packages_and_bad_identity(self):
        with tempfile.TemporaryDirectory()as tmp:
            with self.assertRaises(ValueError):release.prepare(tmp,SHA)
            with self.assertRaises(ValueError):release.prepare(tmp,'../bad')
            with self.assertRaises(ValueError):pack.package('missing','public',SHA,tmp)
    def test_publication_requires_exact_main_push(self):
        with patch.object(release,'prepare',return_value=[]),patch.dict(os.environ,{'GITHUB_EVENT_NAME':'pull_request','GITHUB_REF':'refs/heads/main','GITHUB_SHA':SHA}),patch.object(release,'gh')as gh:
            with self.assertRaises(RuntimeError):release.publish('.',SHA)
            gh.assert_not_called()
    def test_workflow_gates_and_native_architectures(self):
        text=(ROOT/'.github/workflows/native.yml').read_text()
        for x in ['macos-15-intel','runner: macos-15','needs: [linux-native, windows-native, macos-native, cross-platform-parity]',"github.event_name == 'push' && github.ref == 'refs/heads/main'",'contents: write','merge-multiple: true']:
            self.assertIn(x,text)
        self.assertEqual(text.count('contents: write'),1)
if __name__=='__main__':unittest.main()
