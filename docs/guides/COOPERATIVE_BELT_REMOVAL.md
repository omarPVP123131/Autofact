# Retirada segura por tramo · LAN v8

## Uso

En nativo local o invitado, elige **X · Demoler** y activa **Retirar: ACTIVADO**
en la tarjeta inferior. Por defecto sigue **Retirar: individual**: la demolición
anterior no cambia, tampoco su comportamiento sobre máquinas o contenidos.
El nuevo modo de retirada solo admite **cintas normales vacías**, no túneles,
insertadores, máquinas, huecos ni vegetación. No es una selección rectangular ni
busca caminos automáticamente.

Mantén el botón izquierdo en la primera cinta, arrastra y suelta en la última.
El codo H/V y Shift para invertirlo funcionan igual que al construir tramos.
El límite es **64 celdas incluyendo extremos**; misma celda = una cinta.
La vista previa marca con X lo seleccionado, muestra bloqueos y devolución.
No hay cambios de mundo mientras se sostiene el gesto.

Soltar aplica todo localmente o manda **una solicitud completa al anfitrión**.
El recibo pendiente significa solicitud, no confirmación de ejecución. El resultado
tipado correlacionado y la siguiente réplica reflejan la decisión del anfitrión. El invitado
nunca elimina ni acredita materiales por adelantado.

Escape, UI, modales, botón derecho, cambio de herramienta/modo, tamaño, pérdida
de foco y cambio de sesión cancelan sin retirar. Al desconectar no se ejecuta
sobre la fábrica local restaurada. No se puede comenzar antes de una réplica
válida y una cola llena no cae en demolición individual como alternativa.

## Todo o nada y devolución

Se comprueban primero todas las celdas, su estado observado y el destino de la
devolución. Si hay una cinta cargada, un hueco, máquina, estado cambiado o un
saldo que desbordaría u32, **no se retira ni devuelve nada**. Las cintas pausadas
vacías son válidas, conservando su estado observado para la comparación.

En **Costos**, se devuelve el 100 % de los materiales de las cintas mediante
`refund_item`: primer silo en el orden canónico si la red logística está
habilitada y existe alguno; en otro caso, mochila. No se hace una segunda
acreditación en el invitado. En **Sandbox** no se devuelven materiales.
No se rescatan objetos en este modo porque las cintas cargadas se rechazan.
No modifica la demolición individual, que conserva sus reglas anteriores.

Tras validar, la fase de commit solo despawnea IDs ya validados, devuelve el
coste agregado y actualiza potencia una vez. No hay ticks ni callbacks en medio.
No es deshacer, recuperación ante caída, una reserva ni un bloqueo de la fábrica.

## Protección frente a selecciones antiguas

Core emite un **sello opaco de topología**, único dentro del proceso y no guardado,
al crear un mundo o crear/eliminar entidades mediante las primitivas canónicas.
Se transmite con cada snapshot/delta y solo se expone cuando **esa misma réplica**
se instala en el hilo de juego, nunca al recibir el paquete antes de decodificarlo.
No se comparan EntityIds del invitado con los del anfitrión.

La selección conserva el sello inicial y la dirección/pausa de cada celda desde
que entra en el camino seleccionado. Los estados de las celdas que salen del
camino se descartan: memoria acotada a 64 entradas. Una cinta inicialmente cargada
no se convierte en candidata por vaciarse durante ese mismo gesto: hay que volver
a seleccionar. Una cinta vacía que recibió carga antes de ejecutar se rechaza.
El progreso numérico residual de una cinta vacía no se considera carga.

**Límite conservador explícito:** cualquier creación o retirada en otra zona de
la fábrica también invalida el sello, aunque no toque el tramo. Cancela y vuelve
a seleccionar. Esto evita retirar un reemplazo idéntico en las mismas coordenadas
(ABA) sin introducir IDs persistentes, mapas por cliente ni historiales de mundos.
Los estados comparados son los actuales; no se registra el historial de cada giro,
pausa o tránsito de objeto si se revierte antes de la validación.

El host compara de nuevo sello, todas las celdas y modo observado. No acepta
precios ni destinos de reembolso del cliente. Acciones concurrentes se serializan;
una segunda solicitud sobre el mismo tramo no puede volver a acreditar materiales.
El límite y deduplicación de secuencia de conexión siguen activos. Tras un corte,
no se reproduce automáticamente ninguna solicitud; el host pudo ejecutarla antes
de perder el ACK: revisa la fábrica antes de repetir.

## Compatibilidad y módulos

**LAN v8**, incompatible con v7 y anteriores: ambos equipos deben actualizarse.
Comando 12: extremos, orden del codo, modo observado, sello u64 y 64 bytes de estados
(1..8 para las celdas seleccionadas, cero obligatorio en la cola sin usar). Payload
Request fijo de **100 bytes**, más el prefijo TCP. No hay coordenadas arbitrarias
por celda ni una lista de costes. Parser estricto para límites, booleanos, estados,
sello no nulo, truncamientos y bytes sobrantes.

Snapshot/delta añaden **8 bytes** de sello. Cabecera de snapshot: **55 bytes**.
Su presupuesto de 1 MiB y cálculo de ahorro delta se ajustan al formato real.
Guardados **v11 sin cambios**: no persisten sello, gesto ni modos temporales de UI.

- `core/world/belt_removal`: lectura, preflight y retirada atómica; reutiliza
  `BeltRoute` para la geometría y las primitivas de despawn/refund canónicas.
- `net/belt_removal`: intención acotada sin depender de core.
- `native_lan/belt_results`: adapta comandos/resultados al contrato compartido;
  `native_lan/belt_removal` conserva un wrapper de compatibilidad.
- `desktop/belt_removal`: selección observada, presentación y mensajes; comparte
  propiedad/cancelación del gesto con construcción, sin un segundo bucle de entrada.

Cobertura: tamaños 1/64 y rechazo de exceso/huecos, codos, carga, orientación/pausa,
ABA, desbordamiento, devolución mochila/silo/Sandbox, guardado, cola, cancelaciones,
TCP real y sello instalado con la réplica. El piloto nativo usa clics del SO en dos
procesos Linux bajo Xvfb; no certifica dos PC físicos, GPU, rendimiento, GUI Windows/
macOS ni audio escuchado.

Resultados, historial y separación de capas: [contrato de acciones](../architecture/BELT_ACTION_RESULTS.md).
