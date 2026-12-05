> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

# Autofact · escritorio nativo alpha.11

Extrae el ZIP completo y abre **Autofact.exe**. Aplicación nativa, sin navegador ni servidor. `Iniciar-CPU.cmd` abre el diagnóstico 2D. Alpha.10 se conserva intacta como alternativa.

## Del aviso a la causa

Pulsa **Localizar y ver causa** en un aviso. Se vuelve a consultar el mundo, se centra la cámara sobre la máquina y se abre su inspector. No se mueve al ingeniero; **Seguirme** vuelve a él. Pulsaciones sucesivas del mismo grupo recorren sus máquinas.

Ahora también puedes pulsar un indicador del mundo para abrir directamente esa máquina. Los indicadores se limitan a 16, evitan superponerse entre sí y buscan una posición que no tape la selección de máquinas o cintas vecinas. No aparecen al construir ni sobre paneles. Los filtros de avisos también los ocultan.

### Leyenda sin depender del color

| Indicador | Significado |
|---|---|
| E! | Problema de energía |
| IN | Faltan insumos |
| OUT | Salida llena / pendiente de entrega |
| V0 | Sin mineral |
| T? | Revisar proyecto del laboratorio |
| C0 | Faltan chips científicos |
| II | Máquina pausada por ti; solo al señalarla |
| OK | Lista según requisitos; solo al señalarla |

**OK no significa que esté transfiriendo productos.** La pausa global detiene la simulación. La velocidad que aparece en la ensambladora es nominal; no una medida real de caudal.

## Diagnóstico concreto

El inspector separa la prioridad actual de los otros requisitos pendientes. Resolver un bloqueo no garantiza que desaparezcan los demás.

- **Receta:** cantidad exacta que falta para el siguiente ciclo y cuánto hay dentro de la máquina. Por ejemplo, `1 Cable (hay 1/2)`. No se confunde con lo que llevas en la mochila.
- **Horno:** respeta el metal del lote activo y el modo seleccionado. En Auto vacío puede aceptar hierro O cobre: alternativas, no ambos a la vez.
- **Salida:** productos almacenados, capacidad, tamaño del siguiente lote y espacio libre. Puede quedar espacio pero no caber un lote de dos objetos.
- **Receptor:** coordenadas S1/S2/… y destino real: sin receptor, cinta ocupada, tolva llena o reglas que revisar. Algunos receptores no están cubiertos y se mantienen como desconocidos. La compatibilidad instantánea no reserva capacidad ni garantiza caudal.
- **Electricidad:** fuera de red, red sin generación o disyuntor saltado, con una acción sugerida. Si existe información de red, se muestra la de ESTA máquina, no la red principal genérica.
- **Laboratorio:** proyecto pendiente y requisito de Chip separados. **Extractor:** reserva agotada/ausente y entrega pendiente cuando corresponde.

La información se presenta por párrafos. La rueda desplaza el inspector y la **X de la ensambladora permanece accesible** al desplazarse. También puedes cerrar con Esc.

## Corrección encontrada en QA

Un indicador grande podía tapar la celda de una cinta vecina e impedir seleccionarla/girarla. Se corrigió buscando posiciones alternativas y comprobando la proyección sobre el terreno. Hay una prueba de regresión en tres tamaños/escalas y el recorrido de alpha.10 vuelve a girar/desmontar esa cinta con entradas reales del sistema operativo.

## Compatibilidad y pruebas

Se conservan orientación, previsualización y confirmaciones de alpha.10, así como escala global 100/125/150 %. No cambian simulación, recetas, costes ni formato de partidas. El diagnóstico solo consulta el mundo.

- 204 pruebas Rust Linux / 207 Windows-target bajo Wine: 15 nuevas respecto de alpha.10.
- Piloto específico: 25 checks × Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU; nueve procesos y 27 capturas.
- Incluye cantidades exactas, causas simultáneas, apertura desde indicador, cierre tras desplazar, ventana 800×600, guardado sin mutación, reparación productiva real y reapertura.
- Reparación: ocho placas de un horno con salida llena llegan al silo tras colocar la cinta que faltaba; se verifica el guardado y otro proceso vuelve a encontrar la fábrica reparada.
- Regresiones: guía/construcción/confirmaciones en Wine/OpenGL; escala en Wine/CPU; puertos productivos y accesibilidad en Linux; ciclo de vida en Wine/OpenGL y CPU. Replay determinista de 186 estados y ocho trazas entre plataformas.

No certifica Windows real, GPU física, DPI ni rendimiento. No se ejecutó CI remoto ni QA del jugador. Los indicadores son acotados, no un mapa completo de cada problema; la lista lateral es por causa prioritaria y puede refrescar cada 15 frames. La explicación no calcula causas recursivas de toda una cadena. Sin servicio permanente, acceso a tu PC ni sincronización automática de partidas con Drive.
