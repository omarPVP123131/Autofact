#!/usr/bin/env python3
"""Strict, failing-by-default visual acceptance gate. No threshold fudging.
Usage: compare_ui_pixels.py reference.png native.png report.json
Inputs MUST have identical state, viewport, scale and crop. No resize/blur/registration.
Pillow is a development tool only, not part of the native runtime.
"""
import sys,json,pathlib
from PIL import Image,ImageChops,ImageStat
ref=Image.open(sys.argv[1]).convert('RGB');native=Image.open(sys.argv[2]).convert('RGB')
result={'reference':sys.argv[1],'native':sys.argv[2],'same_dimensions':ref.size==native.size,'pixel_exact':False}
dest=pathlib.Path(sys.argv[3]);dest.parent.mkdir(parents=True,exist_ok=True)
if ref.size==native.size:
    diff=ImageChops.difference(ref,native)
    pixels=list(diff.get_flattened_data() if hasattr(diff,'get_flattened_data') else diff.getdata());different=sum(p!=(0,0,0) for p in pixels)
    result.update(size=list(ref.size),different_pixels=different,total_pixels=ref.width*ref.height,different_fraction=different/(ref.width*ref.height),mean_absolute_channel_error=sum(ImageStat.Stat(diff).mean)/3,pixel_exact=different==0)
    diff.save(dest.with_suffix('.diff.png'))
dest.write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result,indent=2));sys.exit(0 if result['pixel_exact'] else 1)
