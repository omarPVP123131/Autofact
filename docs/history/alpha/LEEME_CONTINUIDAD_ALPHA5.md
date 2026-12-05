> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

# Autofact · Windows x64 · alpha.5 — continuidad y protección

Esta entrega continúa el HUD nativo alpha.4 y añade **recuperación del destino y objetivo entre sesiones** y **copia de la generación anterior de la partida**. No requiere navegador, servidor ni herramientas de desarrollo. Extrae el ZIP y ejecuta `Autofact.exe`.

**Estado:** desarrollo con pruebas automáticas. El jugador ha pospuesto su QA; no se presenta su aprobación como realizada. Windows PE x64 probado bajo Wine/Mesa, no en Windows real ni GPU física.

## Nuevo al volver a jugar

1. Fija un destino («Guiarme a base», o localiza una máquina desde los avisos).
2. Selecciona un edificio y pulsa «Fijar objetivo» si quieres seguir sus materiales.
3. Guarda la partida y sal normalmente.
4. Al abrir y elegir **Continuar**, recuperas el destino y el objetivo asociados a ese guardado.

Se conserva también la barra rápida y la preferencia gráfica anteriores. El formato `AUTOFACT_UI 1` mantiene sus primeras tres líneas y añade un bloque `HUD_NAV 1` con comprobación de consistencia: alpha.4 puede seguir leyendo su barra y calidad, aunque no conoce el bloque nuevo.

### No mezclar fábricas

- La orientación se vincula a una huella del mundo canónico guardado. Se restaura únicamente después de cargar correctamente el mapa coincidente; no se aplica sobre la demo de fondo del inicio.
- Nueva partida, Demo y el atajo N limpian destinos/objetivos y la asociación del mundo anterior.
- Si reemplazas el archivo por otro mapa, no se arrastran los marcadores anteriores.
- Recargar el mismo guardado desde el menú o con F9 conserva el destino/objetivo actual.
- Si sales desde el inicio sin entrar al mundo, no se borra la orientación pendiente de la sesión anterior.
- Si no has guardado nunca la nueva fábrica y eliges descartarla, no se asocia su orientación al mapa anterior.
- El HUD continúa sin mover automáticamente al ingeniero. Cámara y posición del jugador todavía no forman parte del mapa guardado.

La huella FNV-1a del bloque de UI permite detectar desajustes y errores accidentales; **no es una firma de seguridad ni prueba de autenticidad**. Un bloque HUD truncado, dañado o con coordenadas no finitas/fuera de rango se ignora sin perder la barra y calidad válidas. Las preferencias se publican mediante temporal en la misma carpeta + sync + rename, evitando truncarlas en el sitio.

## Copia anterior de la partida

Ubicación por defecto en Windows:

```text
%LOCALAPPDATA%\Autofact\autofact.map       partida principal
%LOCALAPPDATA%\Autofact\autofact.map.bak   generación anterior válida
%LOCALAPPDATA%\Autofact\autofact-ui.cfg    preferencias y orientación
```

Se mantienen APPDATA como alternativa y AUTOFACT_DATA_DIR como override. El ZIP no contiene ni sustituye tus partidas.

### Reglas de protección

- Antes de publicar un guardado **distinto**, si la partida anterior se puede leer y validar, se conserva exactamente en `.bak`.
- Guardar sin cambios no rota la copia. El primer guardado sin archivo previo no genera una copia artificial.
- Si la principal tiene integridad inválida, no se copia encima de una `.bak` buena. Un guardado explícito de una sesión nueva puede reemplazar una principal textual corrupta, conservando la copia anterior; errores de lectura/permisos o texto no UTF-8 pueden bloquear la operación de forma segura.
- Si no se puede publicar la copia de una principal válida, **se rechaza reemplazar la principal** y se muestra el error. Durante Guardar y salir, la sesión se conserva para reintentar, cancelar o descartar.
- La importación explícita sigue siendo crear-sin-reemplazar y no fabrica una copia extra.

**Es una sola generación anterior, no un historial ilimitado, autoguardado ni backup en la nube de tu PC.** También puede desaparecer si borras la carpeta o falla la unidad. No se certifican cortes eléctricos, fsync del directorio, NTFS/OneDrive/redes reales ni escritores concurrentes. Conserva copias externas de partidas importantes. CRC32 detecta daños accidentales, no autentica mapas.

### Recuperación manual, sin sustituciones silenciosas

Si necesitas usar `.bak`, cierra primero el juego. Conserva la principal actual con otro nombre y **copia**, no muevas, `autofact.map.bak` a `autofact.map`. Vuelve a abrir y elige Continuar. No se ha añadido recuperación automática ni un botón de restauración: ninguna copia reemplaza tu partida sin una acción explícita.

## Otra corrección de interfaz

El desplegable **Sistema** se dibuja y recibe clics por encima de los paneles de navegación. Así Guardar/Cargar/Salir no quedan tapados por el estado de cámara o destino. Se añadió una prueba de orden de hit-testing y el recorrido gráfico sale a través de ese menú.

## Evidencia de esta entrega

- **143 pruebas Rust Linux:** 32 core + 109 render + 2 CLI.
- **146 pruebas Rust del target Windows bajo Wine:** 32 core + 112 render + 2 CLI.
- **16 pruebas nuevas frente a alpha.4:** codec del HUD, compatibilidad de preferencias, rechazo de datos inválidos, asociación/restauración de mapas, reinicio, recarga, publicación de backups y prioridad del menú, entre otras.
- **6 procesos de ciclo de vida Linux + 6 Windows PE/Wine**, cinco OpenGL y uno CPU en cada plataforma: carga, guardado, fallo real, cancelación y salida.
- **3 recorridos específicos de continuidad, de 2 procesos cada uno:** Linux OpenGL, Windows PE/Wine OpenGL y Windows PE/Wine CPU. Se comprobó cierre/reapertura, destino y objetivo visibles tras Continuar, conservación del mundo mientras se navega en pausa, `.bak` idéntica a la principal anterior tras construir y guardar, y no rotación al repetir el mismo guardado.
- Comprobación render sin ventana y CPU Windows; formato; sonda Win32 HWND/HINSTANCE/cierre. Las capturas y reportes están en `pruebas-continuidad/` y el ZIP incluye una selección.

Durante el primer ensayo de rutas Unicode en el Wine de esta sesión se detectó locale POSIX sin UTF-8, que también impedía una escritura directa de prueba. Se repitió la batería con `LC_ALL=C.UTF-8`; no se eliminó ni desactivó la prueba. Los recorridos GUI también usan rutas Unicode. Esto no sustituye comprobar nombres y permisos en un Windows real.

Las pruebas visuales verifican regiones de píxeles y presencia de paneles, no OCR ni equivalencia visual perfecta. No se volvió a ejecutar la batería histórica completa de 186 checkpoints ni se convierte la configuración de CI en una ejecución remota aprobada.

## Respaldo y distribución

En Drive se creó `autofact/`, con `artifacts/` para entregas versionadas y `respaldos/` para snapshots de fuentes/evidencia e histórico. Se preservan alpha.2 Linux, alpha.3 y alpha.4 Windows, además de la nueva entrega alpha.5. El respaldo del código incluye manifiesto SHA256 y excluye cachés y compilaciones temporales.

**Esto respalda lo que existe en el workspace del proyecto. No tenemos acceso a las partidas de tu PC y no se han subido desde ella.** No se ha instalado sincronización ni una tarea automática futura: las subidas se realizan y verifican en esta sesión. Los permisos de Drive no se hacen públicos.

## Qué sigue después

1. Mapa ampliado y marcadores personales editables/persistentes.
2. Señales visuales de entrada/salida y construcción más legibles, con menos dependencia de texto.
3. Filtros y silenciamiento de avisos; escalado de HUD y resolución.
4. Confirmación para los reinicios Nueva partida/Restaurar demo durante una sesión, que todavía pueden reemplazar el mundo en memoria sin confirmación. La protección actual cubre la salida y el archivo, no todos los cambios en memoria.
5. QA del jugador cuando decida revisarlo; después, correcciones basadas en los bugs observados. Sigue pendiente Windows real, drivers y DPI.

Los controles y el resto del HUD son los de [alpha.4](LEEME_HUD_ALPHA4.md). **M sigue alternando Costos/Sandbox**, no abre un mapa. La aplicación sigue abriendo a 1100×820; no se habilita redimensionado ni mapa ampliado en esta revisión. Portable x64 sin firma digital ni instalador, con objetivo Windows 10/11 y OpenGL 3.3 aún pendiente de comprobar en esos sistemas.
