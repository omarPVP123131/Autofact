#!/usr/bin/env python3
"""Independent local integrity/media inspection before uploading; no network."""
from pathlib import Path
from PIL import Image
from html.parser import HTMLParser
import sys,json,hashlib,base64,io,re,subprocess as sp,zipfile
O=Path(sys.argv[1]);m=json.loads((O/'PAQUETES_R7.json').read_text());state=json.loads((O/'ESTADO_R7.json').read_text());allgifs=set();results={}
for rec in m['upload_files']:
 p=O/rec['name'];raw=p.read_bytes();assert len(raw)==rec['bytes']and hashlib.md5(raw).hexdigest()==rec['md5']and hashlib.sha256(raw).hexdigest()==rec['sha256'];assert len(raw)<100_000_000
class Inspector(HTMLParser):
 def __init__(self):super().__init__();self.gifs=0;self.stills=0;self.gsha=set()
 def handle_starttag(self,tag,attrs):
  assert tag!='pre','Markdown/preformatted report not permitted'
  if tag!='img':return
  a=dict(attrs)
  if 'src'not in a:return
  src=a['src'];assert src.startswith('data:image/');header,encoded=src.split(',',1);raw=base64.b64decode(encoded);im=Image.open(io.BytesIO(raw))
  if 'gif'in header:
   assert im.size==(1280,720)and im.n_frames>1;self.gifs+=1;self.gsha.add(hashlib.sha256(raw).hexdigest())
  else:assert im.size==(1920,1080);self.stills+=1
for name,counts in m['report_media'].items():
 text=(O/name).read_text();assert '```'not in text;parser=Inspector();parser.feed(text);assert parser.gifs==counts['gifs']and parser.stills==counts['stills'];results[name]=dict(gifs=parser.gifs,stills=parser.stills)
 if name!='Reporte_Autofact_R7.html':allgifs|=parser.gsha
 js='\n'.join(re.findall(r'<script>(.*?)</script>',text,re.S));sp.run(['node','--check','-'],input=js,text=True,check=True,capture_output=True)
assert allgifs=={v['sha256']for v in m['original_media']},'Annexes must embed every original GIF byte-identically'
parts=[O/r['name']for r in m['upload_files']if'.part'in r['name']];h=hashlib.sha256()
if parts:
 for p in parts:h.update(p.read_bytes())
 assert h.hexdigest()==m['evidence_reconstructed']['sha256']
with zipfile.ZipFile(O/'autofact-candidata-flujo4-r7-windows-x86_64.zip')as z:
 assert hashlib.sha256(z.read('Autofact-experimental.exe')).hexdigest()==state['binary_sha256']['wine'];assert b'AUTOFACT_DATA_DIR=%~dp0partidas-candidata'in z.read('Iniciar-candidata.cmd')
print(json.dumps(dict(passed=True,reports=results,all_original_gifs_embedded_byte_identical=len(allgifs),payload_hashes_verified=len(m['upload_files']),evidence_parts=len(parts)),indent=2))
