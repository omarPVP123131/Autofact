#!/usr/bin/env python3
"""Derive reproducible damages from an actual production-adapter disk save."""
from pathlib import Path
import json,zlib
R=Path(__file__).resolve().parents[1];A=R/'auditoria-integridad';F=A/'fixtures';F.mkdir(exist_ok=True,parents=True)
raw=(A/'protected.map').read_text();plain=(A/'canonical.map').read_text()
header,rest=raw.split('\n',1);parts=header.split();assert parts[:3]==['#','AUTOFACT_NATIVE_INTEGRITY','1']
assert int(parts[3])==len(plain.encode())and int(parts[4],16)==zlib.crc32(plain.encode())
assert rest==plain+'\n# AUTOFACT_NATIVE_END\n'
rows=[]
def case(id,text,native,web,note):
 (F/(id+'.map')).write_text(text)
 rows.append({'id':id,'native_accept':native,'web_accept':web,'note':note})
case('intacto',raw,True,True,'Guardado nativo protegido, comentarios compatibles con web.')
case('legado_completo',plain,True,True,'Mapa sin marca: compatibilidad histórica.')
case('legado_prefijo','BACKPACK 0 99 0 0 0 0 0 0 0\n',True,True,'Límite: prefijo válido sin marca es indistinguible de mapa parcial intencionado.')
case('truncado_entre_registros',header+'\n'+plain.split('HAND_CRAFT')[0],False,True,'Antes era un prefijo sintácticamente válido; ahora falta cierre/longitud.')
case('edicion_valida',raw.replace('BACKPACK 0 12','BACKPACK 0 13',1),False,True,'Edición con sintaxis válida: CRC no coincide. Web no valida integridad.')
case('sin_cierre',header+'\n'+plain,False,True,'Falta cierre nativo; web ignora la cabecera de integridad.')
case('sin_cabecera',rest,False,True,'Cierre reservado sin cabecera: no se interpreta como legado.')
case('vacio','',False,True,'Diferencia protectora intencionada: vacío se rechaza solo en adaptador nativo.')
case('solo_comentarios','# Autofact save v11\n',False,True,'Sin registros: rechazo nativo.')
case('version_desconocida',raw.replace('INTEGRITY 1','INTEGRITY 99',1),False,True,'No degradar metadatos desconocidos a legado.')
case('basura_comentada',raw+'# comentario agregado\n',False,True,'Datos después del cierre: rechazo estricto nativo.')
(A/'casos.json').write_text(json.dumps(rows,ensure_ascii=False,indent=2)+'\n');(A/'casos.tsv').write_text('\n'.join(r['id'] for r in rows)+'\n')
print(len(rows),'integrity cases; native CRC matches independent Python zlib.')
