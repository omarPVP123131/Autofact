# HUD nativo: atribución GL y blur modal

## Qué se mide

`AUTOFACT_RENDER_PROFILE` sigue conservando su esquema de 11 etapas CPU. En particular,
`HUD_GL` **no es tiempo de GPU**: puede bloquear esperando el mundo 3D anterior.
La variante `AUTOFACT_RENDER_PROFILE_SYNC=1` inserta `glFinish` y cambia el solapamiento.

`AUTOFACT_HUD_PROFILE=/ruta/nueva.csv` habilita otro diagnóstico, independiente:

- Duración CPU de llamadas para mundo/partículas, upload de fondo, blit de escena,
  composición de fondo, blur horizontal/vertical y upload/composición de primer plano.
- Dos timestamps GL por etapa; se consultan resultados únicamente cuando todas las
  consultas utilizadas de ese frame están disponibles. Ocho slots, 128 queries como
  máximo; se descartan muestras si el anillo está ocupado. `skipped_frames` lo revela.
- Los intervalos de timestamps incluyen ejecución ordenada, esperas y huecos de la
  cola GL. **No son tiempo aislado de GPU ocupada**, ni se deben sumar a los tiempos CPU.
- Sin variable no se crean archivos, queries ni buffers del perfil. No se inserta
  `glFinish` desde el perfil asíncrono. Las consultas pertenecen al contexto GL y no
  crecen con la duración de la sesión. El último trabajo pendiente puede no aparecer
  en CSV al cerrar: nunca se espera por él desde la partida.

En llvmpipe, la atribución inicial a 1280×720 encontró aproximadamente 0.5–0.6 ms
CPU para un upload cuando se había drenado GL; los ~130 ms que aparecían en algunas
llamadas correspondían principalmente a esperar el render 3D anterior. No justifica
reescribir el HUD con dirty rectangles ni atribuir ese tiempo al ancho de banda.
El blur modal sí mostró intervalos propios altos (~65–134 ms por pasada según panel).

## Cambio acotado

Se compilan dos variantes adicionales del mismo shader: radio 9 para sigma exactamente
3 y radio 15 para sigma exactamente 5. Mantienen `uSigma` uniforme, `exp`, orden de
acumulación, muestras y normalización originales. Sólo eliminan el control dinámico
del límite del bucle. Otros valores usan el programa original. La selección vive en
`gpu_blur.rs`, no añade estado de simulación ni modifica input, geometría o guardados.

`AUTOFACT_HUD_BLUR_REFERENCE=1` fuerza el programa original para diagnóstico.
Se descartó una primera variante que hacía sigma constante: era más rápida en Mesa,
pero el constant folding cambiaba redondeos/píxeles. No forma parte del código final.
No se hace reducción de resolución ni aproximación de pesos.

## Reproducir

Linux con EGL OpenGL 3.3+ y Mesa. Ejecutar solo, sin compilaciones ni pilotos paralelos
para comparar tiempos; conservar el driver y configuración. El script compila antes
de iniciar las medidas y rechaza una salida ya utilizada:

```sh
python3 scripts/dev/profile_hud_gl.py /ruta/vacia/hud-abba
# Opcional: --hd para 1920×1080.
```

Orden original/nuevo/nuevo/original; mundo demo congelado, cámara y luz constantes,
escala 100 %, estados jugando/inventario/laboratorio, ocho frames de calentamiento y
24 muestras por estado. Guarda CSV crudo, renderer, hashes RGBA y p50/p95/p99 por etapa.
Compara presentación completa RGBA, no sólo la textura del mundo. La muestra pequeña
hace que p99 sea exploratorio, no una certificación de latencia de cola.

La regresión A/B/A también cruza 12 estados, tres escalas y día/noche (144 casos por
resolución), comprueba identidad de guardados y errores GL:

```sh
LIBGL_ALWAYS_SOFTWARE=1 AUTOFACT_DUMP_EGL=1 \
AUTOFACT_HUD_BLUR_EQUIVALENCE=1 \
AUTOFACT_R9_HUD_EQUIVALENCE=/ruta/nueva/equivalencia \
cargo test --release -p autofact-render \
gpu_gl::tests::egl_headless_phase2b1_verify --locked -- --exact --nocapture
# Añadir AUTOFACT_HUD_EQ_1080=1 para 1920×1080.
```

El nombre histórico de esa variable no significa certificación o promoción r9.

## Alcance

Este banco EGL no presenta una ventana nativa: no mide swap, compositor, VSync, ni
latencia de entrada. El instrumento también puede habilitarse en el ejecutable nativo;
`present_ms` del perfil CPU sigue siendo una medida de llamada/wait, no un timestamp
de scanout. La mejora del shader modal no implica mejora general de FPS jugando:
el render del mundo sigue siendo caro en Mesa. Confirmar rendimiento real sin queries
en GPUs físicas queda separado; no se cambia el límite de 60 FPS ni VSync.

## Contraste con presentación nativa

```sh
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
/usr/bin/python3 scripts/dev/profile_hud_native.py \
target/release/autofact /ruta/vacia/hud-nativo --seconds 12
```

Mismo binario con selector original/nuevo en ABBA, viewport 1100×820 y fixture pequeña
no productiva/pausada; cuatro segundos de calentamiento y al menos diez de observación.
No habilita queries ni `glFinish`; usa el CSV CPU existente y QA de sólo lectura.
Comprueba fábrica/cámara entre ejecuciones, renderer GL (no fallback CPU) y salida 0
por la UI. No mezcla sus números con el mundo demo/resolución distintos del banco EGL.

En la corrida de validación Mesa, medianas por cuadro inventario 222–224→202–207 ms,
ajustes 297–303→261–263 ms; HUD CPU parecido, mejora en agregado HUD GL y no un simple
traslado a present. Present inventario tuvo pequeñas subidas en una corrida: conservar
cada p50/p95/p99, no afirmar que todas las etapas mejoran. Sin modal, 73–74→76–77 ms y
colas variables (incluidas regresiones); no hay ganancia general ni certificación FPS.
288 escenarios A/B/A EGL (dos resoluciones) no tuvieron diferencias de píxeles.
