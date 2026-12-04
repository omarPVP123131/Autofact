# Desarrollo render r2 (experimental, no alpha14)

## Instrumentación

`AUTOFACT_RENDER_PROFILE=/ruta/frame.csv` activa 11 etapas explícitas. Desactivado: no crea archivos, no consulta reloj, no cuenta instancias extra y no llama glFinish. `AUTOFACT_RENDER_PROFILE_SYNC=1` fuerza completar GL en cada frontera. Este diagnóstico mide pared CPU + finalización GL, altera el solapamiento y **no es una consulta de timestamps GPU**. En submit, una llamada que bloquea puede contabilizar trabajo previo.

Ejecutar, sin compilación ni otros pilotos concurrentes:

```sh
python3 scripts/profile_render_native.py target/release/autofact /ruta/vacia/perfil
AUTOFACT_BENCH_LIVE=1 AUTOFACT_BENCH_SECONDS=30 python3 scripts/benchmark_factory_flow.py /ruta/referencia target/release/autofact /ruta/vacia/comparacion
```

Referencia r2: binario r1 con instrumentación, no el original pre-flujo4. Primera iteración de shaders y portal: 3.86405 → 3.85526 FPS mediana (−0.23 %), prácticamente empate. No prueba mejora ni cierra la caída histórica −6.54 %. Segunda iteración con recorte fragmentario: 3.72414 → 3.53234 FPS (−5.15 %), no promovida. Para evitar el descarte de fragmentos del shadow pass se prueba recorte geométrico nativo; comparación final y registros crudos se conservan con la entrega remota. En el diagnóstico serializado inicial mundo ~187 ms y sombras ~55 ms dominan, frente a HUD CPU ~4.35 ms y GL ~7.77 ms en llvmpipe. Los ~130 ms de HUD submit no son coste puro del HUD.

Cambios dirigidos: derivada analítica de ruido de materiales en vez de diferencias finitas; no muestrear PCF cuando no hay luz solar difusa; comparar radio de luces al cuadrado antes de raíz. No se reduce geometría, cantidad de luces o resolución para fabricar una mejora.

## Presentación de carga

`BeltMotion` guarda historia sin modificar World. Para una llegada real desde extractor, horno o ensambladora, con un único alimentador, emite una muestra adicional que sale del plano de máquina durante el tick retrasado. Un belt anterior vacío sigue vacío para no duplicar la carga. La cola observada de una salida de cinta a máquina termina de entrar. Los códigos de instancia 64..67 usan pitch como distancia de plano y glow como normal cardinal. Nativo GL330 usa gl_ClipDistance[0], habilitado únicamente entre los pases de sombra y mundo, para recortar antes de rasterizar; WebGL2 conserva fallback fragmentario sin certificar en esta revisión. No cambia el formato de instancia de 12 floats.

Tests cubren cuatro orientaciones, tres productores, continuidad entre emisión y siguiente tick, bloqueo real del receptor, cancelación por rotación y alimentador ambiguo, limpieza y ausencia de escrituras de historia en World.

## Límites abiertos

- No certifica todas las intersecciones con carcasas: el recorte no construye bocas huecas en la geometría.
- Pausar salta a la muestra autoritativa; no conserva fase visual. Falta transición sin salto al pausar/reanudar.
- Mezclas ambiguas y otros transportes (brazos, splitters, subterráneas, camiones) conservan fallback. No llamarlo solución universal de logística.
- El barrido EGL es fixture determinista con fases impuestas, no vídeo de partida. `AUTOFACT_DUMP_EGL=1 AUTOFACT_PORTAL_CAPTURE=/ruta` con test `egl_headless_phase2b1_verify` guarda diez rasterizaciones y verifica que World no cambia y GL no tiene errores. Convertir PPM a PNG para el informe.
- Mesa/Wine no equivale a GPU/Windows físico. Primera cadena/ampliación no equivalen a progresión completa o diversión certificada.

HUD: inspector toma el color de las balizas reales y explicita pausa global sin confundirla con apagado manual. No es un rediseño completo. Alpha13 y guardados del jugador permanecen fuera de la candidata. El launcher del paquete debe fijar `AUTOFACT_DATA_DIR` a `partidas-candidata` junto al EXE.

## Entrega e higiene

`package_render_revision.py` exige hashes exactos en pilotos Linux/Wine y mediciones finales antes de generar informe HTML semántico autónomo, candidata aislada, fuentes y evidencia. Subir a Drive, verificar independientemente tamaño y MD5 y sólo después borrar compilaciones, capturas, paquetes y toolchains regenerables. Conservar fuentes y documentación de desarrollo.

Última comparación nativa con gl_ClipDistance: seis ventanas de 30 s, referencia r1 3.66589 FPS → candidata 3.93270 FPS, +7.28 % mediana. No demuestra significación estadística ni cierre de la regresión histórica. Perfil serializado final: mundo 189.23 ms, sombra 56.52 ms; no demuestra reducción de estas etapas contra el primer baseline (186.73/55.20 ms). No atribuir causalidad sólo a las medianas FPS. Equivalencia de fixture entre recorte nativo y fragmentario: nueve imágenes idénticas, una con diferencia en un único píxel de borde.
