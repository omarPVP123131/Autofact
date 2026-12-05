# Tramos cooperativos de cintas · LAN v8

## Uso nativo, local o invitado

1. Equipa **Cinta** (atajo `1` de la barra predeterminada).
2. En la tarjeta de construcción activa **Tramo: ACTIVADO**. La colocación
   individual anterior sigue disponible mientras el modo de tramo esté desactivado.
3. Elige **Codo: H primero** o **V primero**. Mantener Shift invierte temporalmente
   esa elección durante el gesto; no modifica la preferencia guardada en la UI.
4. Mantén el botón izquierdo en el inicio y arrastra al final. Verás celdas,
   orientación, salida final, coste total disponible y bloqueos. El tramo es un
   codo ortogonal explícito, no un buscador automático de rutas.
5. Suelta para colocar localmente o **solicitar TODO al anfitrión** en LAN.
   El invitado no construye, gasta ni reserva recursos durante la vista previa.
   «TRAMO ENVIADO» confirma la solicitud, no su ejecución. El estado LAN informa
   la confirmación/rechazo y la réplica muestra el resultado del anfitrión.

Máximo **64 celdas incluyendo ambos extremos**. Un gesto en la misma celda coloca
una cinta. Cada celda apunta a la siguiente; la última conserva la orientación de
construcción capturada al empezar. Los gestos largos se rechazan, nunca se truncan.

Escape, cruzar UI, abrir un modal, botón derecho, pérdida de foco, cambio de tamaño,
cambio de herramienta/modo o de sesión cancelan sin colocar. Sin primera réplica
válida no se inicia ni encola un tramo de invitado. Una cola llena no cae como
alternativa en colocaciones individuales. Al desconectar se descarta el gesto:
no se aplica a la fábrica local restaurada.

## Todo o nada

Core genera una única lista acotada sin celdas repetidas. Valida todas las huellas
1×1 y el presupuesto completo antes de mutar. Si falla una celda o faltan materiales,
no crea cintas, no cosecha flora, no reorienta máquinas y no gasta recursos.

**Las cintas existentes también bloquean**, cualquiera que sea su orientación.
No se mezclan reutilización, reorientación ni demolición dentro de una solicitud.
Las estructuras multicelda, EV-07 y los elementos superficiales protegidos siguen
las reglas canónicas. La flora que permite construcción se despeja y entrega el
mismo botín que al construir individualmente en ese modo, solo tras aprobar todo.

En modo Costos, se reserva el coste total de una vez por material, en el orden
canónico mochila → silos si la red logística está desbloqueada. Sandbox sigue sin
coste. Después del preflight solo quedan operaciones internas sin errores de
colocación: despejar, crear cintas y actualizar potencia una vez. No hay ticks ni
callbacks en medio. **No es una transacción de recuperación ante caída del proceso
ni un sistema de deshacer**, y no promete mejora de FPS.

## Autoridad y protocolo

Ambos equipos deben usar la misma compilación **v8**; se rechazan versiones anteriores.
El comando nuevo 11 contiene inicio, final, orientación final, orden del codo y modo
observado. Es fijo: **29 bytes de payload de paquete Request**, más el prefijo TCP.
No acepta una lista arbitraria de celdas, precios, inventario, saldo ni mundo del cliente.
El parser valida dirección, booleanos, longitud, truncamientos y bytes sobrantes.
Las diferencias de coordenadas se calculan en i64 antes de reservar memoria/iterar.

El anfitrión vuelve a generar el tramo y valida el estado actual, no confía en el
color verde del invitado. Usa su modo de construcción: si ya no coincide con el
observado, rechaza en vez de cobrar o regalar un cambio no visto. Solicitudes que
compiten por una celda o presupuesto se serializan; la siguiente se revalida.
No cambia la selección, herramienta, posición ni orientación del ingeniero anfitrión.

Un tramo consume una de las ocho plazas de la cola de UI, no una por cinta. Continúa
el límite de 32 acciones sin confirmar y la protección por secuencia de conexión.
No hay reenvío automático tras un corte: el host pudo ejecutar antes de perder el ACK;
revisa su fábrica antes de repetir. Los tramos aplicados se guardan como cintas
ordinarias en v11, sin migración. El gesto/preferencia de UI no se guardan en el mundo.

## Responsabilidades y cobertura

- `autofact-core/world/belt_routes`: geometría, preflight completo y transacción;
  comparte limpieza de vegetación y primitivas de creación con construcción individual.
- `autofact-net/belt_route`: intención fija y dominio de protocolo, sin depender de core.
- `autofact-render/native_lan/belt_routes`: cola y validación del modo/autoridad.
- `desktop/construction`: gesto, representación y mensajes; usa geometría y validación
  de core también en local, sin una segunda implementación de reglas LAN.

Regresiones de núcleo: límites 1/64/65, extremos i32 y ambos órdenes/cuadrantes,
conservación íntegra ante rechazo, mochila/silos, cintas cargadas, flora protegida,
botín equivalente a construcción individual, coste exacto y guardado/carga.
Regresiones LAN/UI: intención única sin edición especulativa, saturación de cola,
modo y recursos autoritativos, conflictos, TCP real, secuencia duplicada y cancelaciones.
El piloto nativo usa dos procesos Linux, X11 y clics del SO; comprueba el gesto
retenido, cinco cintas/cinco placas y rechazo sin cola parcial, además de las regresiones
cooperativas anteriores. No equivale a dos PC físicos ni certifica GUI Windows/macOS,
GPU física, Wi-Fi o audio escuchado.

Resultados, historial y separación de capas: [contrato de acciones](../architecture/BELT_ACTION_RESULTS.md).
