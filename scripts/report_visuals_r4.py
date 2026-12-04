#!/usr/bin/env python3
"""Embed authentic r4 stills/GIFs. No invented frames or interpolation.
Run: report_visuals_r4.py EVIDENCE BASE_HTML OUTPUT_HTML
EGL GIFs are labeled five-phase fixture sweeps, NOT continuous live recordings.
Native GIF preserves every original captured frame and its original duration.
"""
from pathlib import Path
from PIL import Image
import base64,html,io,sys

def gallery(w):
    w=Path(w)
    def embed(raw,mime,caption):
        return '<figure><img loading="eager" alt="'+html.escape(caption,quote=True)+'" src="data:'+mime+';base64,'+base64.b64encode(raw).decode()+'"><figcaption>'+html.escape(caption)+'</figcaption></figure>'
    out='<section id="evidencia-visual"><h2>Lo nuevo, en capturas y GIFs</h2><p>r4 identifica quién entregó realmente a una cinta compartida. Mira la boca por la que aparece la placa: cambia según la máquina que consigue entregar, no por una conjetura del render.</p><p><strong>Los dos primeros GIFs recorren cinco fases rasterizadas de una prueba controlada.</strong> Están ampliados por recorte; no son vídeo continuo ni representan velocidad real. No se interpolaron ni inventaron frames. El tercero sí procede de una captura de partida en marcha.</p>'
    box=(490,50,960,505)
    for prefix,title in [('competencia-este','Ganador este: entrega el horno situado a la izquierda'),('competencia-sur','Ganador sur: primer horno deshabilitado; entrega el horno de arriba')]:
        frames=[Image.open(w/'portales-gl'/f'{prefix}-{i}.ppm').convert('RGB').crop(box)for i in range(5)]
        buf=io.BytesIO();frames[0].save(buf,format='GIF',save_all=True,append_images=frames[1:],duration=[350,350,350,350,1200],loop=0,disposal=2)
        out+='<h3>'+title+'</h3>'+embed(buf.getvalue(),'image/gif','GIF de fixture GL: fases 0, 0.25, 0.5, 0.75 y 1.0. La repetición vuelve al inicio de la misma entrega; no representa entregas adicionales.')
        still=io.BytesIO();frames[-1].save(still,format='PNG');out+=embed(still.getvalue(),'image/png','Captura de detalle, fase 1.0: '+title+'. Misma imagen de evidencia, sólo recortada para ver el puerto.')
    native=Image.open(w/'partida-wine/05-flujo-real.gif');frames=[];durations=[]
    for i in range(native.n_frames):
        native.seek(i);durations.append(native.info.get('duration',200));frames.append(native.convert('RGB').crop((215,310,450,435)).resize((705,375),Image.Resampling.NEAREST))
    buf=io.BytesIO();frames[0].save(buf,format='GIF',save_all=True,append_images=frames[1:],duration=durations,loop=0,disposal=2)
    out+='<h3>La fábrica en marcha</h3>'+embed(buf.getvalue(),'image/gif',f'Captura nativa r4 bajo Wine/Mesa: {native.n_frames} frames originales, {sum(durations)/1000:.2f} s de reproducción. Recorte ampliado de la cadena construida con costes reales, con las duraciones del GIF original. Muestra funcionamiento general; no sustituye la prueba controlada de dos hornos competidores.')
    out+='<p>Las capturas completas y los resultados técnicos siguen debajo. El cambio mostrado es la atribución de origen; entradas físicas de otras máquinas, carcasas y certificación Windows/GPU siguen pendientes.</p></section>'
    assert out.count('data:image/gif;')==3 and out.count('data:image/png;')==2
    return out

if __name__=='__main__':
    evidence,base,dest=map(Path,sys.argv[1:4]);doc=base.read_text()
    if 'id="evidencia-visual"'in doc:raise SystemExit('Gallery already present; start from original report')
    marker='</header>';assert doc.count(marker)==1
    doc=doc.replace(marker,marker+gallery(evidence),1)
    doc=doc.replace('AUTOFACT / REVISIÓN R4 / CANDIDATA AISLADA','AUTOFACT / REVISIÓN R4 / REPORTE VISUAL CORREGIDO')
    dest.write_text(doc);print(dest,len(doc.encode()),'3 GIFs + 6 capturas (4 originales, 2 detalles)')
