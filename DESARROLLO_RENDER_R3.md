# Render r3 — pausa continua y salida frontal del horno

Candidata experimental aislada; no alpha14. No se modifican World/core, economía, recetas ni formato de guardado. No tocar alpha13 ni los saves personales.

## Problema y solución de fase

r2 interpolaba la carga durante la marcha pero, con `paused=true`, sustituía la muestra retrasada por la posición autoritativa y ocultaba `arrival_visual`. Resultado: salto/desaparición al pausar y movimiento inverso al reanudar.

r3 usa la misma fase `Session::acc / TICK_DT` en marcha y pausa. El acumulador ya se congela en `Session::update` durante la pausa: no hace falta otro reloj, captura de pantalla o movimiento de World. Las dos muestras (carga anterior + emisión de máquina) siguen el mismo camino. Reanudar con dt=0 conserva geometría; con tiempo transcurrido se permite el avance real correspondiente, no se exige imagen idéntica después de segundos de juego.

Cada `Sample` guarda además el valor autoritativo observado después del tick `(item, progress)`. Si el inventario cambia o se rota la cinta mientras está pausado, la historia deja de ser válida y se usa el estado actual; una vieja emisión no reaparece. No detecta ediciones que retiren y vuelvan a poner exactamente el mismo tipo/progreso entre frames: sin identidad por ítem son indistinguibles. Cargar/nuevo mundo limpia la historia.

## Alimentadores

La presencia física de una cinta vacía/no lista no basta para declarar ambiguo el origen de una llegada. Si no se observó una liberación compatible desde esa cinta, deja de contar como candidato para esa llegada. Una liberación real de cinta conserva prioridad visual sobre una salida potencial de extractor. Dos máquinas productoras hacia el mismo destino siguen siendo ambiguas: no se inventa qué productor ganó sin un registro de eventos. Brazos dirigidos al destino cuentan conservadoramente como origen desconocido, evitando atribuir su entrega a un extractor vecino. No equivale a continuidad universal de logística.

## Geometría

Sólo se cambia la salida frontal doble del horno existente: canal rebajado de z=.22 a .17, debajo del origen de carga z=.190; guías laterales separadas y marco hueco de acero con jambas y dintel. Se conserva huella 2x2 y estilo industrial. Una prueba de triángulos exige libre el prisma frontal local x=.901..1.001, y=puerto±.245, z=.181..419. No certifica el interior del horno, las entradas por otros lados, toda curva de carga o las bocas de otras máquinas. No se añade edificio, hueco funcional en core ni vía rápida.

## Pruebas

- Pruebas Rust de fases en cuatro orientaciones, entrada/salida de máquina, pausa repetida, edición y rotación, y `Session::update` con input real de pausa a dt=0.
- Barrido EGL: en cinco fases de cada sentido se renderiza marcha/pausa/reanudación y se comparan los buffers de instancias de carga. Diez capturas de fixture, 30 renders GL, World intacto, GL error 0. No es vídeo del jugador.
- `review_pause_continuity.py`: cinco transiciones con teclado nativo, comparación exacta de última fase/carga publicada en marcha con primera en pausa, y comprobación de congelación. Fixture importado, no progreso desde cero.
- El puente QA normal publica cada dos frames. La primera versión del piloto saltaba un frame y produjo un falso fallo de transición; se añadió `AUTOFACT_QA_EVERY_FRAME=1` sólo para la observación de continuidad. Fuera de ese test no cambia la cadencia. Datos de intentos se conservan como evidencia, no como tests aprobados.
- Puerta completa en `scripts/validate_render_r3.sh`: Linux/Wine, pausa, estados, nueva partida hasta primera cadena/ampliación, perfiles y comparación en marcha. No compilar ni ejecutar otros pilotos durante mediciones.

## Rendimiento y promoción

La referencia inmediata es r2 recompilada de las fuentes antes de estos cambios. Su SHA256 `ea6ccde6a6b08bd26a1324bd4fab6d707708afbc21306d5b0e9f1e03d4a823b2` coincide con el ELF r2 previamente entregado. No es la referencia anterior a la regresión histórica −6.54 %. Perfiles submit y glFinish son diagnósticos de pared; glFinish altera solapamiento y no es GPU timestamp. Las seis ventanas de 30 s no demuestran por sí solas significación estadística. Consultar resultados finales de la entrega antes de afirmar mejoras/regresiones. Windows bajo Wine/Mesa no certifica GPU o Windows físico. Sin promoción automática a estable.

## Higiene

Generar → subir Drive → verificar mediante `get_file` independiente tamaño/MD5 → borrar capturas, logs, binarios, paquetes, toolchains y caches. Conservar código, recursos de compilación y documentos de desarrollo. Única excepción de visor: `/home/user/Reporte_Autofact.html`.

## Resultado de esta ejecución

255 tests Rust Linux / 258 Wine; 11 checks de pausa, 9 estados y 31 de partida nueva por plataforma sobre hashes exactos. Comparación en marcha r2 3.665039 → r3 3.655234 FPS de mediana (-0.27 %), sin prueba de significación estadística. No se promueve ni se cierra el histórico −6.54 %. Datos crudos y binarios en evidencia remota.
