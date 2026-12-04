#!/usr/bin/env python3
"""Compare two deterministic portal GL sweeps; does not certify arbitrary geometry."""
from pathlib import Path
from PIL import Image,ImageChops,ImageStat
import argparse,json
p=argparse.ArgumentParser(description=__doc__);p.add_argument('reference',type=Path);p.add_argument('candidate',type=Path);p.add_argument('output',type=Path);a=p.parse_args();rows=[]
for f in sorted(a.candidate.glob('*.png')):
 ref=a.reference/f.name;assert ref.is_file();im=Image.open(f).convert('RGB');old=Image.open(ref).convert('RGB');assert im.size==old.size;diff=ImageChops.difference(im,old);hist=diff.convert('L').histogram()
 rows.append(dict(image=f.name,mean_abs_rgb=ImageStat.Stat(diff).mean,bbox=diff.getbbox(),nonzero_luminance_pixels=sum(hist[1:])))
assert len(rows)==10
result=dict(method='RGB difference on native deterministic fixture PNG; no resizing or new image synthesis',frames=rows,limits=['Fixtures only; one camera/orientation pair. Unit tests cover other rotations, not pixel equivalence in all views.','No claim of universal carcass-intersection freedom.'])
a.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result,indent=2))
