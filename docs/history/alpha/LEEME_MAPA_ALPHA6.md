> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

# Autofact · alpha.6 — mapa, construcción y QA autónomo

Extrae el ZIP y abre **Autofact.exe**. Sigue siendo Rust/OpenGL nativo: no requiere navegador, servidor ni herramientas de desarrollo. Portable Windows x64; `Iniciar-CPU.cmd` abre el diagnóstico 2D si necesitas aislar un problema de render.

**Pruebas Windows realizadas bajo Wine/Mesa, no en un PC Windows real.** No se certifican hardware, drivers, DPI, rendimiento ni ausencia total de bugs. El jugador ha pospuesto QA y no se presenta su aprobación como realizada.

## 1. Mapa ampliado — F4

Pulsa **F4** o «Mapa ampliado» en la esquina superior derecha. **M sigue siendo Costos/Sandbox.**

- Norte arriba; máquinas en gris, recursos muestreados en ocre, zona no explorada oscura.
- Ingeniero, base EV-07 y foco de la cámara diferenciados.
- Rueda o botones +/- para zoom, desde 0.5 hasta 16 píxeles por celda.
- Botones N/S/E/O para desplazar el mapa; Ingeniero/Base para recentrar.
- Clic en el mapa para elegir un punto; «Marcar punto / ingeniero» lo añade. Si no has elegido punto, marca al ingeniero.
- Hasta **12 marcadores**, seleccionables, renombrables y borrables.
- Renombrar: escribe, Backspace borra, Enter confirma, Esc cancela. Máximo 32 caracteres. El editor actual usa teclas físicas A-Z, números, espacios y guion; Shift permite mayúsculas. **No hay todavía IME, pegado ni entrada completa de acentos**; el almacenamiento sí conserva nombres Unicode válidos.
- «Guiarme y ver zona» fija un destino y mueve la cámara, **no teletransporta al jugador**.
- F4/Esc/Cerrar vuelve al juego. La simulación no se pausa por abrir el mapa: pausa antes con Espacio si necesitas inspeccionarlo sin avanzar la fábrica.

El mapa no es un atlas de todo el planeta ni una imagen exacta del terreno: ofrece una vista desplazable y acotada, muestrea recursos y respeta la niebla en ellos. Las máquinas construidas y tus marcadores se representan explícitamente. El zoom del mapa no modifica el zoom de la cámara de juego.

### Persistencia sin mezclar partidas

Marcadores, destino y objetivo se guardan al cerrar normalmente, en `autofact-ui.cfg`, vinculados a la huella del último mundo guardado. Guarda primero el mundo si es una fábrica nueva. Se restauran después de cargar correctamente el mapa coincidente, no en la demo de fondo del inicio. Nueva/Demo y cargar otro mundo limpian la asociación anterior. Recargar el mismo mapa conserva el HUD actual.

`MARKERS 1` añade un bloque acotado y comprobado a las preferencias. Un bloque de marcadores corrupto se ignora sin destruir el bloque HUD válido. **No cambia el formato del mapa.** Al volver a alpha.5, una configuración con este bloque extra puede no restaurar su destino/objetivo; la partida y la barra rápida siguen siendo legibles. Evita alternar versiones si quieres conservar el HUD ampliado. FNV/CRC detectan errores accidentales: no son autenticación.

## 2. Construcción más legible

- Borde proyectado de la huella y rótulo **OK · COLOCAR** o **X · BLOQUEADO**, además del fantasma existente.
- El panel inferior explica la causa concreta de rechazo y los materiales.
- Etiquetas de dirección **ENTRADA/SALIDA** al previsualizar cinta, brazo o subterráneo. Son referencias de orientación: no prometen modelar todos los puertos posibles de cada máquina.
- El objetivo fijado de alpha.5 sigue disponible.

La previsualización no sustituye la validación en el momento de construir: si el mundo cambia mientras la miras, el intento se vuelve a validar.

## 3. Protección antes de reemplazar una fábrica

Durante una partida con cambios sin guardar, **N**, «Nueva partida» y «Restaurar demo» muestran una confirmación:

- **Guardar y continuar:** publica el guardado anterior antes de reemplazar el mundo en memoria.
- **Descartar y continuar:** reemplaza el mundo en memoria sin escribirlo al archivo.
- **Cancelar / Esc:** vuelve a la misma fábrica.

Si falla guardar, no se ejecuta el reemplazo y la sesión permanece disponible. Si no hay cambios, se permite reemplazar sin preguntar. En el inicio se mantiene la elección explícita Nueva/Demo. Cargar F9 sigue siendo una carga explícita; esta revisión no añade confirmación para todos los comandos posibles.

Se conserva la protección `.map.bak` de alpha.5: una generación anterior válida, sin rotar al guardar lo mismo. No es autoguardado ni historial ilimitado. Para recuperación manual y rutas consulta `docs/history/alpha/LEEME_CONTINUIDAD_ALPHA5.md`.

## 4. QA sin depender de tus capturas

Esta revisión incorpora un **piloto de QA para la ventana real**, no para una réplica HTML:

1. Escritorio Xvfb aislado, render OpenGL/Mesa o CPU.
2. Observación local de controles, rectángulos, estado del mundo y errores, mediante `AUTOFACT_QA_DIR` (desactivado normalmente).
3. Teclado y ratón reales inyectados por el sistema operativo; el puente no despacha acciones ni modifica la partida.
4. Capturas reales, registro de pasos y estados, validaciones sobre píxeles y bytes del guardado.
5. Fallo con código no-cero y captura de diagnóstico; directorios de evidencia nuevos para no reutilizar un PASS viejo.

**Ya se ejecutó** caminata, pausa/reanudación, construcción válida/bloqueada, editor de marcador, reinicio con restauración, cancelación de reinicio, demo y fallo real de filesystem al publicar la copia anterior. El asistente también puede abrir esas capturas, inspeccionarlas y actuar por pasos con `scripts/tests/native_pilot.py`.

No necesitas estar presente para esos recorridos durante una sesión activa. Esto no implica que el asistente continúe trabajando tras terminar la conversación ni que se haya instalado un servicio 24/7. La CI queda configurada en los archivos del proyecto, **pero no se ejecutó remotamente**.

### Bugs hallados por el nuevo QA

- **La cámara alteraba el guardado en pausa:** generar terreno en el render añadía registros GENERATED/VEIN; mover la cámara también exploraba niebla. Ahora la materialización sigue al ingeniero con radio fijo 3 y la exploración al ingeniero con radio 1; el render y navegar con la cámara no materializan datos persistentes. Al caminar sí se genera/explora terreno normalmente.
- **Clic mantenido tras cerrar una confirmación:** podía alcanzar un inspector/acción del mundo. Ahora se espera la liberación del ratón antes de devolverlo al mundo; se añadió regresión.

## Evidencia y límites

- **158 pruebas Rust Linux / 161 Windows target bajo Wine**, 15 más que alpha.5.
- **16 comprobaciones del piloto por plataforma/backend**, en Linux OpenGL, Windows/Wine OpenGL y Windows/Wine CPU; dos procesos por recorrido y nueve capturas por recorrido.
- Regresiones de ciclo de vida: seis procesos Linux + seis Windows/Wine (OpenGL y CPU).
- Regresiones del HUD y continuidad alpha.5: Linux OpenGL, Wine OpenGL y Wine CPU, incluyendo cierre/reapertura y `.bak` exacta.
- Replay nativo: **24 escenarios, 186 estados coincidentes Linux/Windows-Wine y 186 observaciones iguales al histórico**; 180 acciones ejercitadas y seis controles ausentes no ejercitados. Ocho checkpoints de traza coinciden entre plataformas.
- **13 mapas de replay difieren del histórico únicamente en registros GENERATED/VEIN**, por el cambio intencional de generación descrito. No se presenta como igualdad completa con el navegador histórico ni se volvió a ejecutar el navegador.
- Render sin ventana, CPU Windows, formato y sonda de HWND/HINSTANCE/cierre también comprobados.

El piloto combina estado y muestras de píxeles; **no es OCR, juicio visual exhaustivo, equivalencia visual perfecta, certificación de GPU ni sustituto de toda exploración humana**. Los recorridos y defectos quedan documentados en `docs/testing/AUTONOMOUS_QA.md` y en el informe de evidencia.

### Pendiente del pulido posterior

Escalado general del HUD/DPI y resolución, filtros/silenciamiento de avisos, más señales de puertos en máquinas ya construidas, editor Unicode/IME completo y más exploración abierta. Esta entrega completa los tres incrementos principales de alpha.6 y el piloto de QA, no presenta esas mejoras posteriores como terminadas. La ventana nativa sigue siendo 1100×820.
