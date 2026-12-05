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
