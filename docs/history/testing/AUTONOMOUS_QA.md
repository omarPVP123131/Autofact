# QA autónomo de Autofact — protocolo operativo

## Objetivo y alcance real

El asistente debe poder **ver y operar la aplicación nativa**, no esperar siempre referencias del jugador ni sustituir el juego por HTML. Esta capacidad se implementó y usó en alpha.6: ventana real en Xvfb, teclado/ratón del SO, captura de pantalla y observación del estado. El HTML del informe es solamente un visor de evidencia.

Se distinguen tres niveles: lógica/replay; ventana real sobre escritorio virtual; Windows y hardware real. Esta separación también aparece en la documentación de Native SDK, que recomienda pruebas de lógica más automatización Xvfb y snapshots, sin confundirlas con todos los entornos físicos: [3](https://native-sdk.dev/docs/testing/ci). Se revisó además el enfoque de árbol semántico + acciones reales + capturas descrito por Gua, orientado a Godot/Unity: [1](https://github.com/link1345/gua). Autofact no usa esos motores ni se instaló Gua: se adaptó el patrón con un puente pequeño propio en Rust.

## Implementación disponible

- `desktop_qa.rs`: observación local opt-in. Si no existe `AUTOFACT_QA_DIR`, no escribe evidencia. Con la variable definida publica `state.json` atómicamente cada dos frames.
- Snapshot: PID del juego, contador de frames, pantalla, controles con acción/rectángulo/habilitación, pausa, posición, número de entidades, huella del mundo canónico, marcadores, destino, validación de colocación y error del ciclo de vida.
- **No contiene receptor de comandos, socket, servidor web, teletransporte ni acceso a la PC del jugador.** El directorio lo decide el desarrollador. Los snapshots pueden contener nombres de marcadores: usa partidas sintéticas, no datos personales.
- `native_pilot.py`: observa el snapshot y envía teclado/ratón a la ventana real mediante xdotool. Puede capturarla y abrirse esa captura con la herramienta del asistente. Las acciones no se inyectan en `DesktopUi::dispatch`.
- `test_native_atlas.py`: dos procesos con rutas temporales Unicode aisladas. Guarda acciones+estados JSONL, log, nueve capturas y resultados. Ante excepción conserva captura FALLO y traceback, y sale con código no-cero.
- El runner rechaza un directorio de evidencia no vacío. Se espera cambio de frame entre pulsaciones para que un segundo Backspace no sea interpretado como tecla aún mantenida. El primer clic de activación puede repetirse **solo si sigue en Start**, no se duplican ciegamente operaciones destructivas.
- `qa_native_gate.sh`: comando reproducible que falla al primer error. Compila, ejecuta unidades y recorre ventana/mapa/juego, ciclo de vida y continuidad HUD. No corre como daemon.

## Cómo repetirlo

Dependencias de desarrollo Linux: Rust estable con rustfmt, compilador C y pkg-config; librerías X11/Wayland/OpenGL; Xvfb, xdotool y Pillow para `/usr/bin/python3`. Para el target Windows usado aquí: MinGW x86_64, `rustup target add x86_64-pc-windows-gnu` y Wine. No son requisitos del jugador del ZIP.

```bash
# Desde la raíz del proyecto, con cargo en PATH:
./scripts/qa_native_gate.sh

# Solo el nuevo recorrido, con salida NUEVA:
xvfb-run -a env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  AUTOFACT_TEST_OUTPUT="$PWD/pruebas-mi-cambio/atlas" \
  /usr/bin/python3 scripts/tests/test_native_atlas.py
```

Prueba Windows/Wine, en un display aislado y **secuencial**, nunca compartido con otra suite gráfica:

```bash
xvfb-run -a env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  WINEPREFIX="$HOME/.cache/windows-dev/wine" WINEARCH=win64 WINEDEBUG=-all \
  AUTOFACT_TEST_EXECUTABLE="$PWD/target/x86_64-pc-windows-gnu/release/autofact.exe" \
  AUTOFACT_TEST_RUNNER=/usr/lib/wine/wine64 \
  AUTOFACT_TEST_OUTPUT="$PWD/pruebas-mi-cambio/atlas-wine" \
  /usr/bin/python3 scripts/tests/test_native_atlas.py
# Añade AUTOFACT_TEST_CPU=1 para diagnóstico CPU 2D.
```

El camino de Wine puede variar por distribución. Nunca reutilices un WINEPREFIX de trabajo personal ni AUTOFACT_DATA_DIR de un jugador para fallos deliberados de filesystem.

## Sesión exploratoria del asistente, paso a paso

1. Arranca Xvfb con la herramienta de procesos persistentes, por ejemplo `Xvfb :99 -screen 0 1280x960x24 -ac`.
2. Crea **dos carpetas vacías y aisladas** de partida y observación; lanza el binario con `DISPLAY=:99 AUTOFACT_DATA_DIR=... AUTOFACT_QA_DIR=...`.
3. Inspecciona y actúa:

```bash
DISPLAY=:99 /usr/bin/python3 scripts/tests/native_pilot.py --state /ruta/qa inspect
DISPLAY=:99 /usr/bin/python3 scripts/tests/native_pilot.py --state /ruta/qa click 'Lifecycle(Demo)'
DISPLAY=:99 /usr/bin/python3 scripts/tests/native_pilot.py --state /ruta/qa key F4
DISPLAY=:99 /usr/bin/python3 scripts/tests/native_pilot.py --state /ruta/qa shot /ruta/captura.png
```

4. Abre `captura.png` con `read_file` para **inspección visual real**. Si hay un defecto, reproduce el paso, guarda captura/estado, corrige y añade regresión antes de empaquetar.
5. Comprueba hechos con un segundo oráculo: bytes `.map`/`.bak`, estado canónico, inventario o una región de píxeles. No declares un modal correcto únicamente porque cambió alguna región de la pantalla.
6. Cierra normalmente cuando necesites comprobar preferencias; usa terminar proceso solo para limpieza/fallo deliberado. Detén después el display de prueba.

Los comandos `inspect` y `shot` por sí solos no constituyen pruebas aprobadas. Para cierres esperados, la suite espera código de salida del proceso y no un frame que quizá ya no se publicará.

## Matriz mínima antes de entregar

- Formato, unidades, render sin ventana y CPU Windows.
- Atlas con zoom, paneo, selección, nombre/cancelación/borrado y límites.
- Reinicio real con marcador/destino y sin teletransporte ni cambio del mundo al navegar en pausa.
- Caminar, construir, rechazo y dirección de transporte.
- Nueva y Demo: cancelar, descartar, guardar; fallo real de escritura preserva sesión y slot.
- Regresiones de inicio/salida, F5/F9, UI config y `.bak`.
- Replay de 24 escenarios / 186 estados + trazas. Los deltas intencionales se documentan, no se aprueban cambiando un hash esperado sin explicación.
- Abrir capturas representativas (mapa, colocación válida/bloqueada, confirmación/error).
- Gate del paquete: hash de los binarios de los recorridos igual al del EXE distribuido, ZIP probado y SHA256 por miembro.

## Defectos y correcciones observados en alpha.6

1. Navegar en cámara lejana cambiaba registros persistentes incluso en pausa: generación en render y exploración por cámara. Se corrigió y añadió unidad con mundo procedural, paneo remoto, update y pack 3D, comparando el texto canónico exacto.
2. Ratón mantenido después de cancelar podía alcanzar el mundo. Se agregó bloqueo hasta liberación y una regresión.
3. El replay sintético no liberaba el botón entre clics, por lo que el bloqueo nuevo lo interpretaba correctamente como pulsación mantenida. El harness se corrigió para modelar liberaciones reales; no se desactivó la protección del juego.
4. La comprobación histórica completa de mapas dejó de ser aplicable a 13 checkpoints por el radio de materialización fijo. El nuevo comparador exige igualdad actual Linux/Wine en los 186, observaciones históricas iguales en los 186 y permite diferencias históricas **solo** en GENERATED/VEIN. El comparador antiguo y su fallo quedan conservados, no se reetiquetan como PASS.
5. Se corrigió el piloto para distinguir foco inicial, liberación de teclas y salida de proceso sin frame final. Los fallos de harness no se presentan como aprobaciones del producto.

## Qué no garantiza

- Wine no es Windows real; llvmpipe/Mesa no es una GPU física.
- Sin OCR, sin certificación de DPI/resolución y sin comparación visual exhaustiva. Las capturas se revisan y los píxeles se muestrean; no se infiere de ello ausencia de clipping en todo estado posible.
- Un playtest guionizado no equivale a horas de juego abierto, equilibrio o diversión.
- La CI está configurada pero no se lanzó remotamente desde este workspace. No hay repositorio remoto vinculado ni servicio de ejecución futura instalado.
- El asistente puede continuar sin pedir referencias visuales **durante una sesión activa**; no ejecuta trabajo fuera de ella ni observa tu escritorio.
- El escalado general de HUD, filtros de avisos y pruebas de hardware siguen en la lista posterior: no se consideran aprobados por existir este piloto.

## Extensión alpha.7: filtros y texto del SO

`test_native_accessibility.py` añade 16 comprobaciones, 3 procesos y 5 capturas por configuración. Prueba seis filtros, ausencia de destinos de clic ocultos, recuperación con un botón, cambio visible de tipografía sin mover hitboxes ni mundo, entrada exacta `Minería José ñ`, reinicio, y corrupción aislada de `UI_OPTIONS 1` sin perder marcadores. Los snapshots ahora incluyen `large_hud_text` y `muted_issues`. Se sigue sin aceptar comandos en el juego.

```bash
xvfb-run -a env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  AUTOFACT_TEST_OUTPUT="$PWD/pruebas-nuevas/ux-linux" \
  /usr/bin/python3 scripts/tests/test_native_accessibility.py

# Windows PE / Wine: compilar también el inyector externo de teclado Win32.
cargo build --release -p autofact-render --example native_text_inject \
  --target x86_64-pc-windows-gnu --locked
# En un DISPLAY X11 aislado ya activo, con WINEPREFIX configurado:
AUTOFACT_TEST_EXECUTABLE="$PWD/target/x86_64-pc-windows-gnu/release/autofact.exe" \
AUTOFACT_TEST_RUNNER=/usr/lib/wine/wine64 \
AUTOFACT_TEST_OUTPUT="$PWD/pruebas-nuevas/ux-wine" \
/usr/bin/python3 scripts/tests/test_native_accessibility.py
# Añadir AUTOFACT_TEST_CPU=1 para repetir con respaldo CPU.
```

**Entrada y diagnóstico, sin atajos semánticos:** Xvfb/xdotool usa tres keysyms Latin-1 estables en el display aislado mediante `xmodmap` (dependencia `x11-xserver-utils`). Las asignaciones efímeras de xdotool podían desaparecer antes de que un frame de software consumiera los eventos. En el backend X11 de minifb se activa LC_CTYPE del entorno UTF-8 antes de abrir XIM, se refrescan cambios globales de teclado y se rechaza una longitud XIM fuera del buffer. En Wine, remapear teclas X11 después de arrancar tampoco garantiza actualizar la distribución Win32: `native_text_inject.exe` usa **SendInput KEYEVENTF_UNICODE** y no PostMessage/WM_CHAR directo. Busca la ventana Autofact del PID observado y exige que tenga el foco; es una herramienta de QA externa, no se incluye en el ZIP del jugador. WM_CHAR y UTF-16 siguen el camino real del SO hacia el callback del juego. Esto no certifica distribuciones físicas, IME ni portapapeles.

El piloto de continuidad HUD se actualizó para esperar frames semánticos antes/después de las entradas, en vez de depender de esperas fijas. Se mantienen los mismos checks visuales, de backup y de mundo. No ejecutar suites gráficas ni pruebas Wine que arranquen el escritorio en paralelo sobre el mismo DISPLAY/prefix.

La evidencia final alpha.7 está identificada en `pruebas-alpha7/estado.json`. Los intentos fallidos se conservan como diagnóstico, sin mezclarlos con resultados finales. El empaquetador `scripts/package_accessibility_alpha.py` rechaza evidencia vinculada a otro ejecutable. CI quedó configurado para el nuevo recorrido Linux; **no se ejecutó el workflow remoto**. La ampliación tipográfica es contextual, no DPI global.

## Extensión alpha.8: inspeccionar, reparar y comprobar producción

`desktop_ports.rs` añade un modelo de solo lectura compartido por tarjeta sobre el mundo e inspector. Usa `smelter_output_cells`/`machine_output_cells` de la simulación, incluida huella de ensambladora por nivel. La capacidad de receptores cubiertos se contrasta en unidades contra `try_accept_item` en 2,304 combinaciones; se verifica aparte la excepción de brazos. Receptores no implementados devuelven desconocido. Sin objeto en cinta/brazo no se afirma compatibilidad. No se cambiaron reglas del core.

`test_native_ports.py`: 16 checks, dos procesos, seis capturas por configuración. Horno lleno sin receptor → colocar cinta real → correr hasta observar ocho objetos en silo → pausa → F5 → comprobar bytes decodificados del mapa → reinicio. Se verifica además inspector de ensambladora Mk.2, cantidades faltantes, tres salidas y nueve entradas, y ausencia de mutaciones por mera inspección. Se conservan el mapa resultante y JSONL para comprobar el resultado sin fiarse solo de la tarjeta. Snapshot QA añade `flow`, `flow_visible`, posiciones proyectadas de entidades y stock del silo; sigue sin receptor de comandos.

```bash
xvfb-run -a env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  AUTOFACT_TEST_OUTPUT="$PWD/pruebas-nuevas/puertos-linux" \
  /usr/bin/python3 scripts/tests/test_native_ports.py
# Windows PE/Wine: mismas AUTOFACT_TEST_EXECUTABLE/RUNNER del protocolo anterior.
# AUTOFACT_TEST_CPU=1 cambia al respaldo CPU. Nunca mezclar suites en un DISPLAY.
```

Hallazgos del piloto: en Wine el primer clic de una ventana recién reabierta puede dedicarse a activación. Los lanzamientos ahora hacen un clic real e inocuo sobre el fondo de Start y comprueban que siguen ahí antes de comenzar. El piloto mantiene clics normales durante frames observados y libera el botón en `finally`, para no encolar down+up entre dos polls lentos. Las salidas que cierran el proceso no esperan frames inexistentes. La cadena espera un estado de inventario observado, no cuatro segundos de reloj: Mesa/Wine puede simular más despacio. Se corrigió además un índice de columna del parser de prueba (contador de salida vs alternador). No se relajó el objetivo de ocho placas.

El layout histórico fijo de la ensambladora cambió deliberadamente por la explicación más larga. La prueba mantiene tamaños/posiciones exactos actualizados y el resto de regresiones de scroll/hitbox; no se declara paridad visual con HTML. El footer de la nueva tarjeta se corrigió tras detectar una línea recortada en captura. Evidencia intermedia y final diferenciada en `pruebas-alpha8/estado.json`. Workflow Linux configurado para el nuevo recorrido, pero no ejecutado remotamente.

## Extensión alpha.9: escala general, coordenadas y ventanas pequeñas

`desktop_scaling.rs` define una sola transformación entre el framebuffer físico y el área lógica para las dos capas de UI. El muestreo de píxeles, el inverso del ratón y los rectángulos físicos exportados al piloto coinciden en sus bordes. Solo `DesktopUi.hover` se convierte a coordenadas lógicas: el `FrameInput.mouse_pos` que llega al mundo sigue siendo físico. Las acciones de mapa, radar, carga, nuevo y enfoque pasan dimensiones físicas a `Session`/`NativeFlow`. Los indicadores del mundo se reproyectan al plano lógico. La preferencia `UI_SCALE 1` tiene checksum propio y se separa antes del decodificador estricto `UI_OPTIONS 1`, sin cambiar el formato del mapa.

Área lógica mínima 800×600, ajuste automático explícito a la ventana. 150 % a 1600×1200; 137 % a 1100×820; 100 % a 800×600; 80 % a 640×480. No se afirma que 150 % quepa en cualquier ventana. HUD compacto, ajustes desplazables, inventario compacto con lista recortada y paginación de marcadores en el atlas. CPU redimensionable con framebuffer real. Los tests nuevos comprueban inversos/bordes, ausencia de solapamiento de los controles superiores, invariancia de cámara/mundo, clic escalado y conservación del puntero físico, preferencias antiguas/corruptas y acceso a seis filtros/doce marcadores en ventana pequeña.

```bash
cargo test --workspace --locked
cargo build --release --locked
xvfb-run -a --server-args="-screen 0 1920x1440x24" env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  AUTOFACT_TEST_OUTPUT="$PWD/pruebas-nuevas/escala-linux" \
  /usr/bin/python3 scripts/tests/test_native_scaling.py
# Windows PE/Wine, sin ninguna otra suite Wine o gráfica en el mismo display/prefix:
cargo build --release --target x86_64-pc-windows-gnu --example native_window_resize --locked
DISPLAY=:99 LC_ALL=C.UTF-8 WINEDEBUG=-all LIBGL_ALWAYS_SOFTWARE=1 \
  AUTOFACT_TEST_EXECUTABLE="$PWD/target/x86_64-pc-windows-gnu/release/autofact.exe" \
  AUTOFACT_TEST_RUNNER=/usr/lib/wine/wine64 AUTOFACT_TEST_OUTPUT="$PWD/pruebas-nuevas/escala-wine" \
  /usr/bin/python3 scripts/tests/test_native_scaling.py
# Añadir AUTOFACT_TEST_CPU=1 para respaldo CPU.
```

`native_window_resize.exe` es una herramienta QA externa: enumera solo la ventana visible Autofact del PID observado, ajusta el tamaño exterior al cliente con `AdjustWindowRectEx` y llama `SetWindowPos`. No manda un WM_SIZE falso ni órdenes al juego. Bajo Wine, redimensionar el X11 exterior con xdotool no garantiza un cambio del cliente Win32; esa primera prueba falló y se conserva como diagnóstico. Linux usa `xdotool windowsize`. No se incluyen estos ayudantes QA en el ZIP del jugador.

`test_native_scaling.py`: 36 checks, tres procesos y 16 capturas por configuración. Pide las tres escalas mediante clic real, compara tamaños/píxeles/cámara, prueba pausa, selecciona un horno mediante sus coordenadas físicas, recorre ajustes/inventario/mapa en cuatro tamaños, guarda/reabre y corrompe solo la sección de escala. El mapa guardado se compara byte a byte. Se conservaron dos fallos iniciales del piloto Linux (clave de observación inexistente y catálogo persistido entre iteraciones) y los intentos Wine no aprobados; no se cuentan como certificación. Las primeras pruebas unitarias Wine arrancaron el prefix sin DISPLAY y dieron un fallo de filesystem; se reinició el wineserver, se unificó DISPLAY/LC_ALL y se repitió toda la suite satisfactoriamente, sin cambiar storage ni rebajar tests.

Evidencia aceptada y hashes exactos en `pruebas-alpha9/estado.json`. Linux: 180 pruebas Rust; Windows-target bajo Wine: 183. Escala: Linux/OpenGL, Windows-Wine/OpenGL y Windows-Wine/CPU, 108 checks, nueve procesos y 48 capturas. Regresiones adicionales: puertos+atlas Linux, filtros/Unicode Wine/OpenGL y ciclo de vida Linux/Wine (doce procesos entre ambos, con CPU). Replay actual: 186 estados/observaciones y ocho trazas iguales entre plataformas, manteniendo las trece diferencias históricas GENERATED/VEIN documentadas, sin cambio de reglas del core. CI ampliado pero no ejecutado remotamente. Alpha.8 y sus archivos de evidencia no se modifican.

## Extensión alpha.10: orientación, previsualización y confirmaciones

`desktop_guidance.rs` añade un indicador base/destino en el área de juego despejada. Interseca el rayo con una zona segura, conserva dirección relativa a la cámara y muestra distancia desde el ingeniero. `FocusDestination` solo centra la cámara usando dimensiones físicas; no mueve al jugador ni cambia el mundo. La etiqueta no invade la columna del radar y cede ante una confirmación para evitar controles superpuestos. Se oculta en modales y herramientas de construcción.

La previsualización usa `machine_output_cells`, la huella real del tipo y las reglas de admisión ya existentes; no clona ni construye una máquina de prueba en el mundo. Cubre horno, ensambladora Mk.1 nueva, cinta, brazo y extractor. La cinta no se anuncia con una única entrada trasera. Solo Cable de la receta inicial de ensambladora permite evaluar material; los demás se mantienen como desconocidos. No se certifica caudal. Subterráneas dependientes de emparejamiento y otros tipos no reciben puertos ficticios.

Las confirmaciones observan la secuencia de feedback SFX ya existente, su texto y el haz nuevo; no producen SFX nuevos ni modifican el core. Se diferencian colocación, giro/reorientación, desmontaje y error. El haz debe ser nuevo para no confundir otro sonido posterior con otra colocación. Temporizador UI en tiempo real, incluso en pausa; no se persiste. Es la última acción reconocida, no un log exhaustivo por entidad de todos los arrastres.

**Fallo real encontrado y corregido:** la tarjeta podía expirar mientras el ratón permanecía pulsado y dejar pasar el botón mantenido al mundo. `DesktopUi.input` conserva la captura del gesto hasta la liberación física. La prueba unitaria retira la tarjeta entre frames y exige cero mutación; el piloto real pulsa con la tarjeta aún visible, mantiene el botón hasta observar su desaparición y exige que no aparezca otra entidad. No confundirlo con hacer un clic nuevo sobre una coordenada obsoleta cuando la tarjeta ya desapareció.

```bash
xvfb-run -a --server-args="-screen 0 1920x1440x24" env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  AUTOFACT_TEST_OUTPUT="$PWD/pruebas-nuevas/guia-linux" \
  /usr/bin/python3 scripts/tests/test_native_guidance.py
# Windows: compilar ayudantes externos native_window_resize/native_text_inject de alpha.9.
# Usar AUTOFACT_TEST_EXECUTABLE/RUNNER y opcional AUTOFACT_TEST_CPU=1.
# DISPLAY y WINEPREFIX deben ser constantes y las suites gráficas secuenciales.
```

24 checks × tres configuraciones finales, seis procesos y 30 capturas. Configuraciones: Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU. El piloto comprueba flecha/destino fuera de vista, distancia invariante al mover cámara, órbita en GL (zoom en CPU 2D), foco sin teletransporte, ventana compacta, aviso → inspector real, geometría antes/después de cuatro giros, colocación/rotación/desmontaje reales y fallos sin materiales. Dos oráculos de píxeles verifican flecha cian y confirmación ámbar. El mapa al final de colocar/girar/desmontar en Sandbox debe ser byte a byte idéntico al inicial. Reapertura: destino/escala restaurados y ninguna confirmación obsoleta.

Los primeros intentos corrigieron dos supuestos del piloto: FollowEngineer tiene dos accesos legítimos (se elige el botón etiquetado Seguirme) y la órbita GPU se controla con U/Z, no con el atajo antiguo mencionado en comentarios. Se detectó además que agrandar una ventana Linux sin moverla podía dejar parte fuera del display virtual: los pilotos la mueven al origen y `native_pilot.shot` rechaza capturas recortadas. Una pasada anterior que completó las acciones pero no tenía el nuevo control de captura queda fuera de aceptación. El antiguo piloto HUD pulsaba un punto fijo del botón Fijar objetivo; al crecer la tarjeta de construcción se actualizó para pulsar el hitbox observado, manteniendo los oráculos de píxeles, mapa y backups.

El empaquetador alpha.10 exige hashes de los binarios finales. Evidencia aceptada: guia-linux-final, guia-wine-final, guia-wine-cpu-final; escala-wine-final; puertos-linux-final; atlas-linux-final; hud-wine-cpu-final; ciclo-wine-final. Pruebas unitarias: 189 Linux / 192 Windows-target bajo Wine (nueve nuevas frente a alpha.9). Replay: 186 estados/observaciones actuales y ocho trazas iguales; las trece diferencias históricas GENERATED/VEIN permanecen acotadas. CI configurado pero no ejecutado remotamente. No se certifica Windows real, GPU física, DPI, rendimiento ni un historial exhaustivo de feedback. Alpha.9 se preserva por hash.

## Extensión alpha.11 — producción explicada, no simulada de nuevo

`production_diagnosis.rs` consulta `hud_feedback::condition`, recetas, cantidades, límites reales de buffers y estado eléctrico de la entidad. Conserva prioridad manual/potencia/salida/insumos/proyecto y muestra otros requisitos simultáneos. No hace tick, ni construye una copia de máquina en el mundo. En horno se usa `accepts_ore`: un lote activo con salida pendiente puede seguir requiriendo el mismo metal; un Auto vacío expresa hierro O cobre, no dos insumos obligatorios. Ensambladora: hay/necesario/faltante de cada ingrediente del siguiente lote. Laboratorio: proyecto y Chip; extractor: reserva y ciclo pendiente de entregar. Electricidad: red de la entidad, nunca el `main_network` si es otra. No afirma actividad efectiva: estado sano “Lista según requisitos”; velocidad nominal o pausa global explícita.

El inspector conserva geometría y consulta de receptores de alpha.10. `desktop_diagnosis.rs` presenta prioridad, cantidades y salida en párrafos medidos por el mismo algoritmo que dibuja; razones de receptor se limitan a reglas conocidas y no se anuncian falsos caudales. X de ensambladora fija incluso al desplazar; cuerpo y controles continúan desplazables. Unit test dejó de exigir y de alpha.10 para exigir dimensiones, acceso a controles y scroll con la nueva longitud real.

Indicadores OUT/IN/E!/V0/T?/C0; estados II/OK solo al señalar. Máximo 16, separación entre indicadores, filtros existentes y supresión con modales o construcción. `InspectMachine(x,y)` vuelve a consultar entidad/ancla, abre inspector y centra cámara sin teletransportar. Contorno de huella al señalar/seleccionar. Los avisos laterales reutilizan ese acceso y mantienen recorrido por grupo y destino de navegación. No cambia el formato de preferencias/partidas.

**Regresión real encontrada al repetir alpha.10:** el nuevo badge del horno tapaba el pick de la cinta de salida y R giraba la orientación general en vez de la cinta. Se corrigió eligiendo entre alturas alternativas del badge y proyectando cinco muestras de su área ampliada al terreno: nunca debe tapar otra entidad. Test de pick vecino en 1100×820/100, 1600×1200/150 y 800×600/150; recorrido OS de alpha.10 vuelve a colocar/girar/desmontar y capturar clic sobre recibo hasta que expira.

`test_native_diagnosis.py`: 25 checks en Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU, tres lanzamientos por configuración, nueve capturas por configuración. Dos directorios de partida aislados: el importador público correctamente rehúsa reemplazar una partida, así que la fixture eléctrica se importa en otra carpeta (no se rebaja la política de almacenamiento). Inspección/pause-toggle de ida y vuelta termina con mapa byte a byte idéntico. Construcción real de cinta y simulación deliberada entregan las ocho placas al silo. Reapertura confirma almacenamiento reparado. Otra partida observa simultáneamente red ausente, salida 10/10 y Cable parcial 1/2. Oráculo ámbar verifica píxeles del badge real.

Correcciones del piloto, no del juego: entrada de receta Circuit enumera primero Engranaje y después Cable; Command36 pausa y Command37 deposita; no asumir modo inicial Sandbox/Costos (se observa validez del sitio antes de alternar). Wine lento podía perder keydown+keyup entre frames: Pilot.key ahora mantiene tecla hasta observar frames, igual que el ratón. El test del recibo temporal emite el clic de colocar hasta observar creación, suelta y pulsa el recibo aún visible sin esperas artificiales; conserva rechazo de objetivo obsoleto y comprobación de captura durante la expiración. No se cuenta ningún intento fallido como aceptación ni se amplió el temporizador del producto para aprobarlo.

Aceptación por hashes finales: diagnostico-linux-final-02, diagnostico-wine-final-03, diagnostico-wine-cpu-final-02; guia-wine-final-03; escala-wine-cpu-final; puertos-linux-final; accesibilidad-linux-final; ciclo-wine-final. 204 pruebas Rust Linux / 207 Windows-target Wine (15 nuevas). Replay 186 estados/observaciones actuales y ocho trazas iguales; 13 deltas históricos de generación acotados. Fuentes core intactas; en Session/lib.rs solo se añade declaración del módulo de consulta. Windows/GPU física/DPI/rendimiento y CI remoto sin certificar. No se repitió todo el atlas ni HUD legacy de alpha.10: no atribuirles una pasada nueva.

```bash
xvfb-run -a --server-args="-screen 0 1920x1440x24" env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  AUTOFACT_TEST_OUTPUT="$PWD/pruebas-nuevas/diagnostico" /usr/bin/python3 scripts/tests/test_native_diagnosis.py
```

El empaquetador `scripts/package_diagnosis_alpha.py` comprueba hashes de binarios en manifiestos de pilotos finales, cuenta pruebas, valida ZIP PE x64 y hashes de miembros, y preserva alpha.10 por hash. El gate y CI incluyen diagnóstico; solo ejecutado localmente aquí.

## Alpha.12: tramo, ajustes y conexiones fijadas

`test_native_construction.py` opera por teclado/ratón del SO: 32 comprobaciones, dos procesos y diez capturas por configuración. `construction_probes` solo devuelve coordenadas de celdas sintéticas; no crea objetos. El recorrido comprueba presupuesto agregado sin obstáculos, cancelación al cruzar UI, codo horizontal-primero y Escape, cinco cintas y gasto exacto de cinco placas, rechazo de cintas existentes sin reorientarlas, copia de ensambladora sin mutar origen, pegado de receta+dirección, rechazo de destino con salida almacenada, conexión fijada a 150 % y autoajuste 800×600, entrega real de ocho placas y reapertura.

```bash
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  AUTOFACT_TEST_OUTPUT="$PWD/pruebas-nuevas/construccion" \
  /usr/bin/python3 scripts/tests/test_native_construction.py
```

Para Wine añade `AUTOFACT_TEST_RUNNER=wine` y `AUTOFACT_TEST_EXECUTABLE` con ruta absoluta al EXE; `AUTOFACT_TEST_CPU=1` selecciona diagnóstico 2D. También debe usarse `LC_ALL=C.UTF-8` en **cargo test bajo Wine**: con locale POSIX esta instalación de Wine falla al crear un archivo Unicode de una prueba de guardado; el fallo serial y paralelo se conservó y no se cuenta como PASS. Con UTF-8 pasan todas sin omitir pruebas.

Se corrigieron tres problemas del propio piloto, no del juego: un extremo del primer tramo caía bajo el radar y correctamente cancelaba; la proyección CPU y su inercia hacían frágil apuntar tras paneos (se selecciona mediante el aviso real que centra la máquina); y F5 podía reemplazar el recibo temporal antes de comprobarlo (se observa inmediatamente después de construir, antes de guardar). Los intentos fallidos/supersedidos quedan en el respaldo, separados de la evidencia aceptada. `test_native_desktop.py` normaliza ahora a absoluta la ruta del EXE antes de cambiar de directorio de trabajo.

Estado final: `pruebas-alpha12/estado.json`; informe `INFORME_QA_ALPHA12.html`. El empaquetador alpha.12 rechaza hashes de binarios distintos, resultados fallidos y conteos inesperados. Core, Session y formato intactos frente a alpha.11. La nueva suite se añadió al gate local y a la configuración CI; **CI remoto no se ejecutó**. No se repitieron todas las suites atlas/HUD; ver la matriz exacta del informe.

## Alpha.13: dos codos y salida explícita

`test_native_route_order.py` añade un piloto OS de 35 comprobaciones, cuatro procesos y ocho capturas por backend. Ejecuta H primero y V primero en partidas Unicode aisladas. Cada escenario contiene un poste que bloquea SOLO el otro codo: Shift modifica la previsualización, conserva preferencia y extremo, marca una celda bloqueada y no muta el mundo; soltar Shift restaura el tramo válido. Se verifican las siete direcciones exactas, la salida a (10,7), coste de siete placas, entrega de ocho placas y reapertura para cada orden. Cubre Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU. Las capturas se revisaron visualmente; no son vistas web.

Ejecutar igual que el piloto de construcción, sustituyendo el script por `scripts/tests/test_native_route_order.py` y usando un directorio de evidencia NUEVO. La suite se incorporó a `qa_native_gate.sh` y al workflow; CI remoto sigue sin ejecutarse. El gate completo no se ejecutó como una sola orden en esta entrega: se ejecutaron por separado las unidades, checks, replay, nuevo piloto y regresiones declaradas en el informe. No se repitieron diagnóstico/puertos/accesibilidad/atlas/HUD completos.

El nuevo orden de codo es una preferencia temporal de UI; Shift lo invierte mientras se mantiene, también en el frame de liberación del ratón. El extremo mostrado es geométrico, no aceptación ni caudal. El core de simulación y Session no cambiaron. Las seis unidades nuevas cubren cuadrantes/enlaces, preferencia no destructiva, Shift reversible, rechazo independiente de obstáculos, igual coste+serialización y botón dentro de la tarjeta mínima. La evidencia aceptada y los hashes finales están en `pruebas-alpha13/estado.json`.
