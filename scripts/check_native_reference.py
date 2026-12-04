#!/usr/bin/env python3
"""Asset provenance gate. Pixel parity is a SEPARATE gate, never inferred here."""
import hashlib,json,pathlib,sys
root=pathlib.Path(__file__).resolve().parents[1]
manifest=json.loads((root/'crates/autofact-render/ui-assets/reference.json').read_text())
actual=hashlib.sha256((root/manifest['source']).read_bytes()).hexdigest()
if actual!=manifest['sha256']:
    sys.exit('Native assets out of date: regenerate with scripts/export_native_assets.cjs. Web reference changed.')
assert (root/'crates/autofact-render/ui-assets/icons.rgba').stat().st_size==manifest['icons']*46*46*4
print('Reference source/asset provenance OK. This does not certify pixel-perfect UI parity.')

type_manifest=json.loads((root/'crates/autofact-render/ui-assets/type-reference.json').read_text())
assert hashlib.sha256((root/type_manifest['source']).read_bytes()).hexdigest()==type_manifest['sha256'], 'Research typography assets need regeneration'
assert (root/'crates/autofact-render/ui-assets/type.alpha').stat().st_size==type_manifest['alpha_bytes']
assert type_manifest['x_phases']==4
print('Research font source, sizes and subpixel phase provenance OK (not pixel parity).')
