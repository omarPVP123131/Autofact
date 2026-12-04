#!/usr/bin/env python3
"""Independent local payload/media validation before remote upload."""
from pathlib import Path
from html.parser import HTMLParser
from PIL import Image
import hashlib,base64,io,json,re,subprocess as sp,sys,zipfile
O=Path(sys.argv[1]).resolve();m=json.loads((O/'PAQUETES_R8.json').read_text());state=json.loads((O/'ESTADO_R8.json').read_text());assert state['active_optimization']is False and state['new_candidate_released']is False
for r in m['upload_files']:
 raw=(O/r['name']).read_bytes();assert len(raw)==r['bytes']and hashlib.sha256(raw).hexdigest()==r['sha256']and hashlib.md5(raw).hexdigest()==r['md5']and len(raw)<100_000_000
class Parser(HTMLParser):
 def __init__(self):super().__init__();self.images=[]
 def handle_starttag(self,tag,attrs):
  assert tag!='pre'
  a=dict(attrs)
  if tag!='img'or'src'not in a:return
  header,data=a['src'].split(',',1);assert header.startswith('data:image/');raw=base64.b64decode(data);im=Image.open(io.BytesIO(raw));gif='gif'in header;assert im.size==((1280,720)if gif else(1920,1080));assert not gif or im.n_frames>1;self.images.append(dict(sha256=hashlib.sha256(raw).hexdigest(),mime='image/gif'if gif else'image/jpeg',size=list(im.size)))
W=Path(sys.argv[2]).resolve()
for r in state['embedded_media']:
 if r['mime']=='image/gif':assert hashlib.sha256((W/r['source']).read_bytes()).hexdigest()==r['sha256']
text=(O/'Reporte_Autofact_R8.html').read_text();assert '```'not in text;p=Parser();p.feed(text);expected=[{k:r[k]for k in ['sha256','mime','size']}for r in state['embedded_media']];assert p.images==expected;assert sum(r['mime']=='image/gif'for r in p.images)==6 and len(p.images)==26
sp.run(['node','--check','-'],input='\n'.join(re.findall(r'<script>(.*?)</script>',text,re.S)),text=True,check=True,capture_output=True)
h=hashlib.sha256();parts=[r for r in m['upload_files']if'.part'in r['name']]
for r in parts:h.update((O/r['name']).read_bytes())
assert not parts or h.hexdigest()==m['evidence_reconstructed']['sha256']
with zipfile.ZipFile(O/'autofact-flujo4-r8-evidencia.zip')as z:
 index=json.loads(z.read('INDICE_RUTAS.json'));unique={r['object']:r['sha256']for r in index};assert len(index)==m['evidence_dedup']['original_paths']
 for obj,h in unique.items():assert hashlib.sha256(z.read(obj)).hexdigest()==h
 assert all(not Path(r['path']).is_absolute()and'..'not in Path(r['path']).parts for r in index)
print(json.dumps(dict(passed=True,payloads=len(m['upload_files']),images=len(p.images),native_gifs=6,native_stills=20,source_paths_losslessly_mapped=len(index),object_hashes_verified=len(unique),evidence_parts=len(parts),javascript_valid=True,no_new_candidate=True),indent=2))
