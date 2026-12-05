# LAN v7: escalabilidad incremental conservadora

Continuación de [las tres fases LAN](LAN_PHASES.md). Protocolo v7 y guardado v11
sin cambios; la autoridad sigue siendo del anfitrión.

## Qué cambia

- `ReplicaEncoder` compara componentes tipados y reutiliza el texto canónico de
  registros de entidades que no cambiaron. Usa el mismo escritor v11, mantiene el
  orden espacial y comprueba generación/posición/tipo para evitar cachés ABA.
  Reutiliza los buffers de registros modificados. Los depósitos se reformatean
  siempre porque su texto depende de otra entidad. La caché se limita a 65.536
  slots; índices históricos mayores usan el escritor sin caché.
- El worker compara publicaciones verificadas y prepara únicamente componentes
  de máquinas modificadas cuando topología y registros globales permanecen
  iguales. Cintas, mineros, hornos, ensambladoras con la misma huella, brazos,
  subterráneas, splitters, silos y laboratorios tienen este camino.
- El lector canónico valida todos los registros modificados. El lote parcial no
  construye las cachés derivadas de energía/terreno de un mundo completo. Los IDs
  del invitado se resuelven en el worker con una topología local, nunca copiando
  IDs del anfitrión. Antes de escribir se validan **todos** los destinos, tipos y
  huellas; un fallo no instala parte del lote. LAB_PROJECT y standby se preservan.
- Topología, tier/huella, energía, terreno, inventario, investigación global,
  depósitos y camiones conservan el lector completo transaccional. Una
  instantánea completa de red también puede usar aplicación parcial si solo
  cambiaron componentes admitidos. No se introduce simulación especulativa.
- Los saltos por saturación del worker se comparan contra su último resultado
  entregado, no contra una petición descartada. Capacidad: una petición, un
  trabajo en curso y un resultado. Un intento retirado no entrega a otro.

## Invitado lento

El transporte cuenta tramas pendientes, incluida la que está escribiendo. Antes
de iniciar cualquier trabajo O(mundo), el anfitrión pospone la publicación si
hay dos o más tramas pendientes y reintenta con su cadencia de 100 ms. No bloquea
la simulación, no elimina deltas ya encolados y no avanza tick/base por una
publicación diferida. El canal de salida continúa acotado a ocho más una en curso;
los controles comparten esa cola y no ganan garantías de exactly-once.

Métricas adicionales de solo lectura: `incremental`, `edited_entities`,
`formatted_entities`, `reused_entities`, `send_deferred`, `pending_frames`.

## Medir sin extrapolar

`scripts/tests/measure_native_lan_producing.py` abre dos ventanas GL auténticas,
importa fábricas productivas de 16/128/1024 cadenas (96/768/6144 entidades) y usa
entrada OS para conectar, producir, guardar y salir. Observa contadores TCP
reales del transporte y CSV de etapas de `AUTOFACT_RENDER_PROFILE` ya existente.
Un SIGSTOP opcional del proceso invitado, después del intervalo medido, comprueba
que el anfitrión continúa y que el invitado vuelve a converger al pausar.

```sh
xvfb-run -a --server-args='-screen 0 2400x1100x24' \
  env LIBGL_ALWAYS_SOFTWARE=1 LC_ALL=C.UTF-8 \
  /usr/bin/python3 scripts/tests/measure_native_lan_producing.py \
  --binary target/release/autofact --output .cache/lan-producing-run --stall 1
```

Usar directorio nuevo. Ejecutar comparaciones secuencialmente y sin otras cargas
intensivas; conservar CSV, observaciones y hash de cada ejecutable. Los B/s se
calculan como diferencia de contadores / tiempo monotónico, con prefijos TCP de
aplicación pero sin cabeceras IP, retransmisiones ni overhead Wi-Fi. Los percentiles
suman etapas CPU/submission/present: **no son GPU timestamp queries ni mediciones
de deadlines entre cuadros**. QA, serialización de firma y escritura CSV están
activas en ambos ejecutables; su coste queda incluido y QA tiene etapa separada.
Viewport 1100×820 por ventana y cámara cerca de las primeras cadenas, no todas las
entidades visibles a la vez. Energía y vetas desactivadas para aislar producción.
Las placas de frontera incluyen controles fuera del intervalo; no usar ese total
como throughput por segundo. Mesa/Xvfb y loopback no certifican GPU/60FPS físicos,
red Wi-Fi/firewall, audio escuchado ni macOS GUI.

## Costes que siguen presentes

No es un protocolo binario con dirty bits de cada sistema: aún hay un barrido de
componentes, registros globales completos, ensamblado del texto canónico, hashes y
comparación/aplicación de deltas de líneas. El tráfico no se promete menor por
este cambio: conserva el criterio de ahorro y las instantáneas completas cada
dos segundos. El fallback completo sigue siendo necesario. Los resultados de
CPU, cuadros instrumentados y B/s deben informarse por separado, sin presentar
trabajo movido a otro hilo como trabajo eliminado.

La evolución v5 añade [pegado atómico de ajustes](../guides/MACHINE_CONFIGURATION.md), sin cambiar los contratos de delta/transporte descritos aquí.

La evolución v6 añade [tramos cooperativos acotados](../guides/COOPERATIVE_BELT_ROUTES.md): un intent por tramo y transacción completa de construcción en core. No altera el transporte ni el formato de guardado.

La evolución v7 añade [retirada segura por tramo](../guides/COOPERATIVE_BELT_REMOVAL.md) y un sello de topología de 8 bytes por publicación. El sello se instala junto al mundo decodificado, incluso cuando se reutiliza una réplica idéntica. No es un ID persistente ni añade recorridos O(mundo) por frame.
