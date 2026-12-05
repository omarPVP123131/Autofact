# LAN: rendimiento, recuperación y cooperación por fases

## Fase 1 — carga produciendo

`cargo run --release -p autofact-render --example lan_producing_measure --locked`
crea 16/128/1.024 líneas independientes minero → cinta → fundición → cintas → silo.
Energía y vetas se desactivan en esta carga sintética; no se altera el simulador.
Cada tamaño produce y entrega placas durante 24 muestras a cadencia simulada de
10 Hz, tras calentamiento. No renderiza GUI: mide tramos CPU, no FPS reales.
`modeled_payload_bps` estima payload codificado + framing a 10 Hz, con full
periódico. No es una lectura del socket ni una certificación de Wi-Fi.

Muestra inicial local, release, 6.144 entidades / 5.120 placas entregadas durante
muestreo: p95 de tick 3.882 µs, serialización 3.267 µs, parse 5.407 µs y tramo
síncrono de red/parche/parse 8.321 µs. La muestra optimizada mantiene producción y
payload estimado (1.704.836 B/s); tramo principal 2.039 µs, instalación 242 µs,
parse de trabajador 5.656 µs. Son muestras comparativas, no umbrales universales.

La optimización mantiene el guardado v11 y la autoridad de simulación:

- Tamaño de snapshot calculado sin codificar/clonar todo el texto para medirlo.
- Validación de poses sin decodificar de nuevo mensajes recién codificados.
- `native_replica`: parser canónico fuera del hilo de cuadros, con un pedido y
  un resultado en cola; publicación de World completo en un límite de cuadro.
- Texto idéntico al último parse aprobado reutiliza la réplica, no la reconstruye.
- Si el parser está ocupado se omite trabajo de presentación, no se avanza una
  simulación invitada. La base textual verificada sigue la cadena delta; se intenta
  publicar una muestra posterior. El trabajador retirado no puede publicar en una
  nueva conexión, no escribe disco y no ejecuta ticks.

No se promete menor CPU total ni menor tráfico por este cambio. La serialización
host y la aplicación/verificación de parches siguen existiendo; las fábricas
produciendo pueden modificar tantas líneas que el full sea mejor que el delta.

## Fase 2 — recuperación sin replay

La UI distingue `Conectando`, `Recuperando mundo` y `Listo`, incluyendo RTT sin
ocultar el estado. Un handshake no basta para estar listo: hay que publicar una
réplica canónica válida. Al perder la base, se limpian acciones de UI y se suspenden
operaciones/movimiento hasta instalar un full de recuperación o descendiente
verificado. Un resultado de parser antiguo no puede finalizar esa recuperación.
Se conserva la fábrica visible y el slot local; no se ejecutan ticks invitados.
El plazo de recuperación es 10 s; después se restaura la sesión local y queda el
reintento explícito, nunca automático.

Se registran hasta 32 secuencias de acciones sin confirmar; solo un ACK pendiente
puede confirmarlas. Desconectar descarta la cola, retira el parser y explica las
acciones sin confirmar. Reintentar toma un mundo nuevo y nunca reproduce pedidos.
Esto NO garantiza exactly-once entre conexiones: si el host ejecutó antes del
corte pero se perdió el ACK, se debe revisar el mundo antes de repetir manualmente.

Contratos TCP cortan antes de ejecutar y después de ejecutar/antes de observar ACK
para construcción, crafting y recogida (seis casos). Verifican que reintentar no
repite, no crea acciones diferidas y conserva el slot local. Otro contrato usa
40.000 cintas para exceder realmente 1 MiB: el host explica tamaño/límite, drena un
Error antes de cerrar con plazo de 2 s y mantiene su fábrica/anuncio disponibles.
Si la conexión ya está rota no se promete entregar ese último mensaje.

## Fase 3 — investigación y operaciones compartidas (protocolo v4)

Nuevos comandos cerrados Research y Machine; dominios, coordenadas, truncaciones
completas y bytes sobrantes se validan igual que el resto del protocolo. v4 rechaza
clientes v3 con explicación; no cambia el formato v11 ni la ABI numérica web.

`cooperation.rs` opera sobre World del anfitrión sin tomar su selección UI:

- Investigación en EV-07 o laboratorio dirigido, con compare-and-set del proyecto
  observado; requisitos/desbloqueos se consultan al ejecutar. Cancelar no devuelve
  ni elimina módulos sin usar. El progreso requiere ticks del anfitrión.
- Cargar módulos de mochila en el destino seleccionado, acotado a su capacidad.
- Mejorar Mk.1 a Mk.2 mediante el método canónico: coste, tecnología y espacio del
  modo autoritativo. Se rechaza si ya no es Mk.1, sin cobrar dos veces.
- Combustible mediante el método canónico del generador dirigido.
- Rearmar solo la red de un destino válido. Un destino sin red no usa el fallback
  global EV-07 del control local; E sin selección invitada no hace nada global.

La UI conserva elección de proyecto localmente, pero Start/Stop/Load envían pedidos;
T/F/E no invocan rutas locales mutantes. Las transferencias comparten mochila y se
serializan con las acciones del anfitrión. Sin propiedad por jugador, persistent-ID
CAS ni exactly-once entre reconexiones. Láser/losas/rutas/copiar-pegar siguen fuera
del subconjunto invitado. Ningún comando puede suministrar tecnologías desbloqueadas,
cantidades arbitrarias de materiales ni World desde el cliente.

## Continuación: escalabilidad

La caché canónica de entidades, la aplicación parcial transaccional y la presión
de salida se describen en [LAN_SCALABILITY.md](LAN_SCALABILITY.md). Incluye el
piloto reproducible de cuadros instrumentados y tráfico TCP real, con límites
explícitos sobre Mesa, QA, fallback completo y costes O(mundo) restantes.
