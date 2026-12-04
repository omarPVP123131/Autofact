"""Semantic, self-contained HTML report. Takes data, not a Markdown document."""
from html import escape

def document_start(before, after, delta, checks):
    rows = ''.join(
        '<tr><th scope="row">'+escape(label)+'</th><td>'+str(checks[linux][field])+'</td><td>'+str(checks[wine][field])+'</td></tr>'
        for label,linux,wine,field in [
            ('Pruebas Rust','rust-linux','rust-wine','passed'),
            ('Matriz de estados','estados-linux','estados-wine','checks'),
            ('Partida nueva y ampliación','partida-linux','partida-wine','checks')])
    return f'''<!doctype html>
<html lang="es"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Autofact · revisión flujo4-r1</title>
<style>
:root{{color-scheme:dark;--bg:#171c21;--panel:#222a32;--line:#45515c;--text:#e8ebee;--muted:#b5c1ca;--accent:#edb34e}}
*{{box-sizing:border-box}}body{{margin:0;background:var(--bg);color:var(--text);font:17px/1.65 system-ui,sans-serif}}
main{{max-width:1060px;margin:auto;padding:36px 24px 60px}}header{{border-top:6px solid var(--accent);padding-top:22px;border-bottom:1px solid var(--line);margin-bottom:28px}}
.eyebrow{{text-transform:uppercase;letter-spacing:.12em;font-size:13px;color:var(--accent)}}h1{{font-size:clamp(30px,5vw,46px);line-height:1.15;margin:12px 0}}h2{{font-size:25px;color:var(--accent);margin-top:38px}}p{{max-width:85ch}}.muted,figcaption{{color:var(--muted)}}
.notice{{border-left:4px solid var(--accent);background:var(--panel);padding:18px 22px;margin:24px 0}}.notice p{{margin:6px 0}}
.metrics{{display:grid;grid-template-columns:repeat(auto-fit,minmax(210px,1fr));gap:14px;margin:24px 0}}.metric{{background:var(--panel);border:1px solid var(--line);padding:18px}}.metric strong{{display:block;color:var(--accent);font-size:27px}}.metric span{{color:var(--muted);font-size:14px}}
.table-wrap{{overflow-x:auto}}table{{border-collapse:collapse;width:100%;background:var(--panel)}}caption{{text-align:left;color:var(--muted);padding:10px 0}}th,td{{text-align:left;border-bottom:1px solid var(--line);padding:12px 16px}}thead th{{color:var(--accent)}}
li{{margin:8px 0}}code{{background:#303942;padding:2px 5px;border-radius:3px}}pre{{white-space:pre-wrap;overflow-wrap:anywhere;background:#11171c;padding:20px;font:13px/1.7 ui-monospace,monospace}}figure{{margin:28px 0}}img{{display:block;max-width:100%;height:auto;border:1px solid var(--line)}}figcaption{{font-size:14px;margin-top:10px}}details{{border:1px solid var(--line);padding:14px;margin:20px 0}}summary{{cursor:pointer;color:var(--accent)}}footer{{margin-top:40px;border-top:1px solid var(--line);padding-top:18px;font-size:14px;color:var(--muted)}}
</style></head><body><main>
<header><div class="eyebrow">Autofact · informe técnico</div><h1>Revisión de flujo · r1</h1><p class="muted">Candidata experimental. No es alpha14 ni sustituye la versión estable.</p></header>
<aside class="notice" aria-label="Estado de la candidata"><strong>Rendimiento general pendiente</strong><p>La caída histórica de aproximadamente 6,5 % sigue abierta. Esta revisión reduce trabajo de CPU en el historial de cintas, pero no demuestra que el problema global esté resuelto.</p></aside>
<section aria-labelledby="cambio"><h2 id="cambio">Qué cambió</h2>
<p>El historial de presentación deja de consultar vecinos en cintas previamente vacías y de calcular una entrada que ya conoce. Conserva la muestra vacía para no duplicar una llegada.</p>
<p>Dos pruebas diferenciales comprueban que las muestras visibles coinciden con el algoritmo anterior en mezclas, bloqueos, rotaciones, pausas y llegadas. No cambian la simulación, las recetas, la economía ni los edificios.</p></section>
<section aria-labelledby="validacion"><h2 id="validacion">Validación de los ejecutables finales</h2>
<div class="table-wrap"><table><caption>Resultados sobre los binarios exactos de esta entrega</caption><thead><tr><th scope="col">Comprobación</th><th scope="col">Linux</th><th scope="col">Windows bajo Wine</th></tr></thead><tbody>{rows}</tbody></table></div>
<p>La partida nueva llega a la primera cadena y su ampliación con costes reales, sin importar escenarios preparados ni regalar materiales. Incluye guardado y reapertura. La matriz de estados sí utiliza escenarios de prueba aislados. El microperfil es opcional y se ejecuta aparte de las pruebas normales.</p></section>
<section aria-labelledby="rendimiento"><h2 id="rendimiento">Rendimiento: qué se midió y qué no</h2>
<div class="metrics"><div class="metric"><strong>260,5 → ~79,4 µs</strong><span>CPU por tick del historial de 2.000 cintas vacías</span></div><div class="metric"><strong>{before:.4f} → {after:.4f} FPS</strong><span>Medianas de ventana real: flujo4 anterior frente a r1</span></div><div class="metric"><strong>{delta:+.2f} %</strong><span>Diferencia de medianas; no prueba significación estadística</span></div></div>
<p>El microperfil tiene una observación anterior y tres posteriores. No se traduce directamente a un porcentaje de fotogramas por segundo.</p>
<p>La comparación de ventana real en marcha usa seis muestras alternadas de 30 segundos, con el mismo demo, cámara, tamaño de ventana y observación básica. Hay variabilidad y descenso entre muestras. La referencia es la candidata flujo4 anterior, no la referencia previa a flujo4.</p>
<p><strong>No se declara cerrada la caída histórica del 6,5 %.</strong> Estas mediciones en Mesa software y Wine no certifican GPU física, Windows físico ni latencia. Los registros originales se conservan.</p></section>
<section aria-labelledby="probar"><h2 id="probar">Cómo probar sin tocar las partidas estables</h2><ol>
<li>Extraer el ZIP de la candidata en una carpeta nueva.</li><li>Abrir <code>Iniciar-candidata.cmd</code>. El lanzador usa <code>partidas-candidata</code> junto al ejecutable.</li><li>No abrir directamente el EXE para esta prueba ni copiar la única partida original del jugador.</li></ol>
<p>El modo CPU es un diagnóstico 2D, no el acabado 3D.</p></section>
<section aria-labelledby="pendiente"><h2 id="pendiente">Qué sigue</h2><ol>
<li><strong>Perfilar las etapas gráficas en marcha:</strong> distinguir preparación de escena, sombras, dibujo, interfaz y presentación/espera antes de atribuir el coste a una etapa.</li>
<li><strong>Optimizar el coste medido</strong> y repetir una comparación controlada, sin rebajar el estilo industrial.</li>
<li><strong>Completar los traspasos continuos entre máquinas y cintas.</strong> No se implementaron en esta revisión.</li>
<li><strong>Revalidar la candidata final</strong> antes de decidir si puede pasar a estable.</li></ol></section>
<section aria-labelledby="espacio"><h2 id="espacio">Espacio de trabajo</h2><p>Las fuentes, los recursos de compilación y la documentación de desarrollo permanecen localmente. Informes, capturas, resultados, binarios y paquetes se conservan en Drive: generar, subir, verificar y borrar la copia local. La versión estable alpha13 no se modificó.</p></section>
<section aria-labelledby="capturas"><h2 id="capturas">Capturas de las pruebas</h2>
'''

def document_end():
    return '</section><footer>Corrección de presentación del informe: HTML semántico, sin Markdown literal. Resultados y capturas de flujo4-r1 sin cambios. No se ha generado una nueva compilación del juego.</footer></main></body></html>'
