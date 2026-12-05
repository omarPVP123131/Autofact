> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

# Autofact · alpha.8 — entender y reparar la cadena

Extrae todo el ZIP y abre **Autofact.exe**. Rust/OpenGL nativo de escritorio; no necesita navegador ni servidor. `Iniciar-CPU.cmd` abre el respaldo diagnóstico 2D. Alpha.7 permanece disponible por separado.

## Inspección logística

Con la herramienta **Cursor/Láser (Q o Esc)**, pasa el cursor por un horno o ensambladora existente:

- **E azul** identifica celdas adyacentes por las que puede recibir ingredientes compatibles. Hay tres caras para alimentación directa; el frente queda reservado a salida. **Los brazos pueden cargar por cualquier cara**, incluso la frontal.
- **S1, S2…** identifica las celdas externas de salida, usando la misma geometría que la simulación. Un horno tiene dos salidas; una ensambladora usa su huella real: 2, 3 o 4 según nivel.
- Una tarjeta inferior muestra dirección, coordenadas y si cada destino **ACEPTA ahora**, **NO acepta ahora** o está **SIN evaluar**. Las letras siguen siendo legibles sin depender únicamente del color.
- Haz clic en la máquina para ver la explicación completa en el inspector. La ensambladora indica exactamente los ingredientes que faltan para **un ciclo**, no una estimación de demanda por minuto. El panel mantiene desplazamiento cuando el contenido no cabe.

También hay tarjetas de flujo para extractores, cintas y brazos: salida del extractor; salida y admisión de la cinta; celda de recogida, filtro y destino del brazo. La cinta admite por cualquier cara si está vacía, no solo por una supuesta boca trasera.

## Qué significa la compatibilidad

Es una consulta de solo lectura a **material, dirección y espacio en ese instante**. No reserva espacio, no simula el siguiente tick y no promete caudal. Una cinta ocupada puede liberar espacio inmediatamente después. Una salida compatible no resuelve por sí sola falta de energía o insumos de la máquina.

La previsualización conoce destinos cinta, horno, ensambladora, silo, laboratorio, divisor, boca subterránea y cápsula EV-07. **Generadores, estaciones y otros destinos no cubiertos se muestran SIN evaluar**, no se presentan falsamente como incompatibles. En cintas o brazos sin objeto aún no se evalúa compatibilidad de material. El modo automático del horno refleja el producto que tenga activo actualmente.

Las nuevas marcas se dibujan sobre el plano del suelo y se omiten cerca de los paneles/bordes para no tapar el HUD. No sustituyen una vista 3D completa de tuberías, ni indican caudal de toda la fábrica. Al abrir mapa, inventario u otro modal se oculta la tarjeta del mundo; el inspector usa su propio diagnóstico.

## Se conserva

- **F4** abre el mapa; **M** sigue siendo Costos/Sandbox.
- Marcadores, nombres con acentos y ñ, seis filtros de avisos y texto contextual grande de alpha.7.
- Guardado F5, copia anterior `.bak` y confirmaciones antes de sustituir la fábrica.
- Mismo formato de mapa. No se cambian recetas, reglas de entrega ni costes con este incremento.

Consulta `docs/history/alpha/LEEME_INTERFAZ_ALPHA7.md` y `docs/history/alpha/LEEME_MAPA_ALPHA6.md`. Haz copia de tu carpeta de datos antes de alternar versiones. No hay autosave; cámara y posición del jugador no se serializan en el mapa. No se incluyen partidas personales en el ZIP.

## Prueba realizada

173 pruebas Rust Linux y 176 Windows-target bajo Wine. Cuatro pruebas unitarias nuevas; una contrasta 2,304 combinaciones de material/dirección/capacidad en receptores conocidos contra la entrega real de la simulación.

Nuevo recorrido de ventana nativa: **16 comprobaciones por configuración**, dos procesos y seis capturas, en Linux/OpenGL, Windows-PE/Wine/OpenGL y Windows-PE/Wine/CPU. El piloto encuentra un horno lleno sin receptor, coloca la cinta que falta con teclado/ratón, espera a que las ocho placas lleguen al silo, comprueba cantidades exactas en el archivo guardado y reabre la fábrica. Inspeccionar en pausa debe conservar mundo, jugador y bytes guardados.

Regresión adicional de filtros/Unicode en Linux y Wine/OpenGL; mapa/juego en Linux y Wine/CPU; continuidad HUD en Wine/CPU; ciclo de vida en Linux y Wine. Replay: 186 estados actuales iguales Linux/Wine, 186 observaciones históricas iguales y ocho trazas iguales. Detalles y configuración exacta en `ESTADO.json` e `INFORME_QA.html`.

**No es certificación Windows real, GPU física, DPI ni rendimiento.** No se ejecutó CI remoto ni QA del jugador. Los fallos intermedios del piloto están separados de los resultados finales. El piloto solo opera un escritorio virtual de desarrollo durante una sesión activa, no tu PC ni un servicio permanente.

## Lo que sigue pendiente

Escalado global de paneles, botones y tipografía/DPI; previsualización de todos los tipos de máquina; entrada IME/pegado/selección/grafemas; pruebas en Windows y hardware físicos. Alpha.8 resuelve este primer bloque de puertos y diagnóstico, no todo el plan de interfaz.
