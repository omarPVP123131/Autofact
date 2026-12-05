# Atribución del mundo 3D (nativo OpenGL)

## Contrato

`AUTOFACT_WORLD_PROFILE=/ruta/gl.csv` habilita ocho intervalos independientes:
`scene_pack`, `instance_upload`, `shadow`, `opaque`, `transparent`, `particles`,
`hud_background_cpu`, `hud_tail`. Sin la variable, no se crean consultas para este
colector. Se reutiliza el colector acotado del HUD, con nombres independientes;
no cambia el render normal ni el formato de guardados.

Cada colector tiene ocho slots, ocho etapas y dos timestamps por etapa:
128 consultas como máximo por contexto. Se consulta disponibilidad sin bloquear;
si el anillo sigue ocupado se omite el frame en lugar de esperar. `skipped_frames`
permite detectarlo. El CSV contiene `frame,stage,cpu_call_ms,gl_interval_ms` y el
contador de omisiones. Habilitar HUD y mundo simultáneamente duplica ese coste;
no es el modo utilizado para medir aquí.

**No interpretar `gl_interval_ms` como GPU ocupada aislada.** Son timestamps
ordenados en una cola: pueden incluir inactividad de CPU y esperas del driver.
`cpu_call_ms` mide envío/esperas de llamadas, no solo trabajo propio de la etapa.
No sumar percentiles, CPU y GL, ni convertir el banco offscreen en FPS de pantalla.
El intervalo opaco incluye limpieza y, si se activa expresamente, el prepass de
investigación r8; los pilotos de este documento lo desactivan. El límite del
transparente se marca incluso sin instancias. La cola HUD incluye composición y
cualquier primer plano modal, no exclusivamente dibujo del HUD.

## Banco EGL reproducible

Requiere toolchain Rust, EGL/Mesa y dependencias nativas. Destinar toolchain,
`CARGO_HOME`, `CARGO_TARGET_DIR`, `TMPDIR` y caché Mesa a disco temporal fuera de
las fuentes. No llenar el workspace ni un `/tmp` pequeño con compilaciones.

```sh
export CARGO_TARGET_DIR=/var/tmp/autofact-target
export TMPDIR=/var/tmp
export MESA_SHADER_CACHE_DIR=/var/tmp/autofact-mesa-cache
python3 scripts/dev/profile_world_gl.py /var/tmp/world-query --samples 48
python3 scripts/dev/profile_world_gl.py /var/tmp/world-control --samples 48 --no-queries
```

Usar destinos nuevos. El script compila antes de medir, exige que el test EGL
realmente se ejecute, comprueba seis casos, ocho etapas y exactamente N muestras
por etapa/caso cuando están activas las consultas. El control conserva el CSV de
CPU pero **no** las consultas GL. `SUMMARY.json` registra hashes de fuentes,
guardados y RGBA, recuentos visibles, tiempos y p50/p95/p99 por etapa. Los hashes
de fuentes y el estado dirty identifican cambios aún no publicados; HEAD por sí
solo no identifica un experimento sin commit.

Tres fábricas deterministas (96/768/6144 entidades), cada una de día y noche:
6 entidades por cadena, hornos con mineral disponible, requisitos de energía y
vetas desactivados. Misma cámara, zoom `.59092224`, yaw `.22`, pitch `.82`, centro
(14,9), 1280×720, sombras 2048² y PCF original; tiempo visual 2.5, pausa, HUD
immersive sin modales. El test exige partículas >0, guardado intacto y GL_NO_ERROR.
La fábrica mayor no equivale a 6144 entidades visibles; se registran instancias,
luces y partículas realmente enviadas. Ocho frames de calentamiento por caso;
`flush` por frame, `finish` solo para drenar calentamiento y completar el bloque
medido. La media de bloque incluye ese drenaje final. Las escrituras CPU también
perturban; el percentil 99 de 48 muestras es exploratorio.

### Primera línea base válida, software llvmpipe

Mesa 25.0.7, LLVM 19.1.7; no GPU física. 48 muestras × 6 casos.
El piloto previo con cero partículas está excluido, no se presenta como baseline.

| Entidades/luz | Instancias | Partículas | Media bloque ms | Opaco GL p50 ms | Sombras GL p50 ms |
|---|---:|---:|---:|---:|---:|
| 96 día | 299 | 78 | 124.07 | 102.03 | 7.37 |
| 96 noche | 299 | 78 | 126.71 | 103.61 | 8.21 |
| 768 día | 1085 | 299 | 241.93 | 188.90 | 32.35 |
| 768 noche | 1085 | 299 | 237.86 | 181.39 | 30.96 |
| 6144 día | 2320 | 650 | 368.75 | 248.70 | 74.41 |
| 6144 noche | 2320 | 650 | 363.03 | 249.49 | 67.30 |

Preparación CPU p50: 0.061–0.919 ms. La prioridad de investigación es el pase
opaco, después sombras, no reescribir la simulación ni eliminar efectos.

Control sin consultas: medias 136.42/141.42/239.32/248.26/356.01/352.92 ms en el
mismo orden. Los seis RGBA y guardados son idénticos a la ejecución con consultas.
La variación va en ambas direcciones: no atribuir toda diferencia al coste fijo
de instrumentar ni anunciar ganancia de una ejecución aislada.

## Presentación nativa separada

```sh
cargo build --release -p autofact-game --locked
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  /usr/bin/python3 scripts/dev/profile_world_native.py \
  "$CARGO_TARGET_DIR/release/autofact" /var/tmp/world-query \
  /var/tmp/world-native --seconds 12
```

Requiere `xdotool` y Pillow. Emplea teclado/ratón del SO y QA de solo lectura;
importa los mapas EGL en datos aislados, pausa y recarga para eliminar ticks de
arranque. Verifica la longitud/CRC32 del sobre nativo y compara **el payload**
exacto, no el sobre, con el guardado EGL; vuelve a guardar y comparar al final.
Exige cámara/firma de mundo invariables en cada ventana de medición, tamaño
1100×820, pausa y salida 0 de cada uno de los tres procesos. Guarda capturas,
CSV CPU, hashes del binario/mapa, índices de filas y observaciones QA.

El perfil nativo usa cámara/HUD predeterminados, no los parámetros EGL. **No
mezclar sus timings con los anteriores.** `present_ms` delimita `swap_buffers` y
`window_ms` la actualización de ventana. Sin `glFinish`, sin consultas por defecto.
La opción `--queries` guarda además intervalos GL crudos; no se utilizó en esta
línea base. QA y CSV siguen activados. Tampoco certifica VSync/compositor físico.

| Entidades/luz | Frames | Total etapas p50/p95 ms | Present p50/p95 ms |
|---|---:|---:|---:|
| 96 día | 116 | 94.76 / 157.59 | 9.06 / 19.21 |
| 96 noche | 107 | 103.01 / 168.07 | 9.13 / 18.03 |
| 768 día | 43 | 263.48 / 332.01 | 10.48 / 19.76 |
| 768 noche | 40 | 278.84 / 350.78 | 10.07 / 21.77 |
| 6144 día | 39 | 285.01 / 382.30 | 10.47 / 19.51 |
| 6144 noche | 40 | 285.00 / 372.46 | 10.35 / 13.12 |

“Total etapas” se calcula sumando las etapas CPU de **cada fila** y después su
percentil: no es suma de percentiles ni tiempo scanout. Incluye QA; excluye
trabajo entre marcadores/limitador. P99 está en la evidencia, sin confianza
estadística suficiente para convertirlo en criterio de lanzamiento.

Dos pilotos nativos fallaron por comparar el sobre de integridad con el payload;
se preservan como fallos excluidos. La ejecución final verificó los seis casos,
los tres ExitCode 0 y los guardados exactos. No hay certificación Windows/Mac,
audio físico, GPU física o 60 FPS derivada de este banco.

## Experimento descartado: límite de 24 luces

Se probó un programa especializado solo cuando hay exactamente 24 luces:
eliminaba la comprobación uniforme `i >= uLightCount`, sin cambiar aritmética,
orden ni muestras. Los seis RGBA coincidieron exactamente con la referencia en
el piloto y entre los cuatro runs A/B/B/A. La comparación posterior usó
48 frames/caso, ocho warmup, sin consultas GL, mismo binario de test y selector
de referencia explícito; A1 referencia, B1/B2 candidato, A2 referencia.

| Caso | A1 / B1 / B2 / A2 media bloque ms | Cambio candidato vs referencia |
|---|---|---:|
| 96 día | 129.62 / 133.73 / 130.46 / 121.23 | +5.32% |
| 96 noche | 124.91 / 139.60 / 137.84 / 137.62 | +5.68% |
| 768 día | 219.84 / 238.30 / 246.83 / 247.64 | +3.78% |
| 768 noche | 224.77 / 245.41 / 248.95 / 257.22 | +2.57% |
| 6144 día | 323.96 / 362.58 / 361.91 / 377.84 | +3.23% |
| 6144 noche | 352.50 / 354.82 / 350.13 / 365.05 | −1.76% |

Cambio = media(B1,B2)/media(A1,A2)−1; negativo sería menos tiempo.
La deriva entre runs es considerable; los casos de 96 entidades incluso usan
el mismo programa original en ambos modos. **No hay ganancia robusta probada**;
se retiraron el programa especializado, la macro de shader y su selector. No se
publica como regresión causal de 5% ni como optimización aceptada. La evidencia
conserva el prototipo rechazado para auditoría, no como dependencia del repo.

Siguiente experimento: aislar el coste de materiales/iluminación del opaco,
conservar fallback y comparar píxeles antes de cualquier ensayo temporal. No
reducir sombras, luces, partículas o calidad para fabricar una ganancia.

## Gates locales del bloque

- Rust workspace release: 376 passed, 0 failed, 2 ignored (no se cuentan como pass).
- Python publicación/release: 15 + 6 pruebas correctas.
- Formato, layout y publicación: correctos; sin secretos detectados por el
  verificador heurístico (no es auditoría exhaustiva).
- Build release nativo y `cargo check` WebAssembly: correctos.
- Confirmación final EGL: seis casos × 12 muestras × ocho etapas, partículas
  activas; todos los RGBA/guardados coinciden con la línea base de 48 muestras.
- Regresión de entrada modal/cámara/resize Linux OpenGL: correcta con guardado
  preservado y salida 0. No se extrapola a Windows físico ni a rendimiento.

La CI multiplataforma y sus releases se verifican por separado tras publicar;
los gates locales anteriores no se presentan como resultados remotos.
