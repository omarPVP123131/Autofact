> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

# Autofact · escritorio nativo · alpha.12

**Construir con intención, copiar solo ajustes y ver conexiones sin mantener el cursor encima.**

## Iniciar en Windows x86_64

1. Extrae TODO el ZIP en una carpeta. Abre `Autofact.exe`.
2. Si falla OpenGL, prueba `Iniciar-CPU.cmd`: diagnóstico 2D, no el render 3D normal.
3. Nueva partida, demostración o continuar son opciones explícitas. No hay guardado automático: **F5 guarda; F9 carga**. El diálogo de salida protege los cambios pendientes.

No necesita navegador ni servidor. No incluye un servicio permanente ni sincronización de partidas con Drive. Windows real y GPU física todavía no están certificados: el EXE se probó bajo Wine.

## Nuevo: tramo de cintas por arrastre (opcional)

- Selecciona **Cinta [1]**. Activa **Tramo: SÍ** en su tarjeta de colocación; inicialmente está desactivado para conservar el arrastre inmediato anterior.
- Pulsa en terreno libre y mantén el botón izquierdo mientras mueves el extremo. Se dibuja una vista previa y se muestra **coste TOTAL**, materiales disponibles y celdas bloqueadas.
- Suelta para colocar el tramo entero. **No se coloca nada mientras lo mantienes pulsado.** Si falta presupuesto o hay alguna celda inválida, no se coloca ni cobra parcialmente.
- **Esc o cruzar cualquier control/panel cancela todo el gesto.** Debes soltar el ratón antes de comenzar otro. Cambiar tamaño, herramienta, partida o modo de coste también cancela.
- Máximo **64 celdas**. El codo es fijo: primero horizontal y después vertical. No es búsqueda automática de rutas ni evita obstáculos.
- Cada cinta apunta a la siguiente. La última usa la orientación elegida **al comenzar** el gesto; elígela antes con **R**. La vista previa indica las direcciones N/E/S/O.
- Las cintas existentes se consideran bloqueadas: este modo no las gira ni sustituye. Desactiva Tramo para usar el comportamiento inmediato anterior.
- En Sandbox no hay coste; el modo con coste respeta el presupuesto y las reglas del juego. No se añadieron máquinas ni se cambiaron recetas.

## Nuevo: copiar y pegar ajustes

1. Abre el inspector de una **ensambladora** o **horno**.
2. Pulsa **Copiar ajustes**. Solo se copia la receta o modo de metal, y la dirección de salida.
3. Selecciona otra máquina del mismo tipo. El inspector muestra **qué se va a pegar**, si es compatible y por qué podría estar bloqueado.
4. Pulsa **Pegar ajustes** para confirmar. Una confirmación permanece en el inspector.

No copia objetos, inventarios, progreso, nivel ni pausa de la máquina. No afecta al origen. Cambiar una receta/modo en un destino con materiales, salida o ciclo en marcha se rechaza: vacíalo y termina el ciclo primero. Si la receta ya coincide, se puede copiar la dirección sin vaciarlo. Una ensambladora no pega su receta en un horno ni al revés. Se respeta el mínimo de nivel que declare cada receta; las recetas actuales permiten nivel 1.

El portapapeles es temporal de esta sesión, no se guarda en la partida.

## Nuevo: conexiones fijadas

En el inspector, pulsa **Ver conexiones**. Se cierra el panel y quedan fijadas en el mundo las entradas, salidas y descripción de receptores de esa máquina, aunque muevas el puntero. **Esc** quita la fijación.

- Se distingue una salida con receptor de si **acepta ahora**, está ocupada, no existe o requiere revisar reglas.
- La aceptación es instantánea: **no reserva capacidad ni garantiza caudal**. La pausa global sigue deteniendo la simulación.
- No repara automáticamente la fábrica ni mueve al ingeniero. Es consulta de solo lectura.

## Orientación y controles conservados

- **F4** mapa ampliado; radar/minimapa, destinos, «Seguirme» y «Ver base» para no perderse.
- **Espacio** pausa; **I** mochila/taller; **T** investigación; **Q** cursor/inspección.
- Sistema → Ajustes: escala 100/125/150 %, texto contextual y filtros. En ventanas pequeñas la escala efectiva puede bajar para mantener controles accesibles.
- Avisos laterales y etiquetas IN/OUT/E! llevan al diagnóstico de cantidades y causas de alpha.11.
- Rueda para desplazar inspectores largos; su X permanece accesible.

## Partidas y compatibilidad

El core de simulación, `Session` y el formato v11 permanecen intactos frente a alpha.11, verificados por hash de fuentes. Las nuevas herramientas de UI no se serializan. Usa `Autofact.exe --paths` para localizar tu partida, preferencias y copia `.bak`; conserva copias antes de reemplazar ejecutables. No borres archivos de tu partida para actualizar. Alpha.11 sigue disponible como alternativa separada.

## Pruebas de esta entrega

- **218** pruebas Rust Linux; **221** del target Windows ejecutadas bajo Wine, en entorno UTF-8.
- Piloto de construcción: **32 comprobaciones × 3 configuraciones**, 6 procesos y 30 capturas: Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU.
- Cada recorrido construyó cinco cintas por arrastre, cobró cinco placas, entregó ocho placas al silo y verificó la partida tras abrir otro proceso.
- Regresiones: diagnóstico 25 checks Linux; guía 24 Wine; escala 36 Wine/CPU; puertos 16 Linux; accesibilidad 16 Linux; ciclo de vida 6 procesos Wine (5 GL + 1 CPU).
- Replay: 186 estados iguales entre plataformas y observaciones históricas, ocho trazas; trece diferencias históricas acotadas a generación/mineral, ya documentadas.
- El hash del binario de cada piloto aceptado coincide con el de esta entrega. El ZIP incluye SHA256 por miembro e informe con capturas reales.

**Límites:** no Windows físico, GPU real, cambios de DPI del SO, IME ni certificación de rendimiento; no se ejecutó CI remoto ni QA del jugador. No se repitieron en esta entrega todos los recorridos antiguos del atlas/HUD. Rechazo por nivel mínimo, copia de modo de horno y cancelación por redimensionado tienen regresiones unitarias; el recorrido OS principal de copiado usa ensambladoras. Las capturas CPU son 2D de diagnóstico. No se promete ausencia total de errores.
