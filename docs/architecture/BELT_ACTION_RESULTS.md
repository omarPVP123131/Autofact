# Resultados de acciones de cintas · LAN v9 / guardado v11

## Contrato y límites

Este corte cubre construir y retirar tramos de hasta 64 celdas. No añade reglas de
juego, deshacer general, blueprints ni cambios de guardado. La demolición individual
y el gesto antiguo siguen disponibles. No migra todas las operaciones históricas
de Session: desacoplar no significa prometer mantenimiento LAN cero.

```text
desktop/{construction,belt_removal} → Session::submit_belt_action
                                      ├─ local → World::execute_belt_action
                                      └─ invitado → adaptador native_lan/belt_results
host: DTO → BeltAction → World::execute_belt_action → resultado → DTO
cliente: DTO correlacionado → diario de aplicación → desktop/belt_feedback
```

- **Core:** `world/belt_actions` contiene `BeltAction`, `BeltActionResult`, éxito
  con cantidad/materiales y errores específicos. La ejecución reutiliza las
  transacciones canónicas de construir/retirar; no hay precios ni reglas duplicados
  en LAN. La validación del modo corresponde a la autoridad.
- **Aplicación:** `session/belt_actions` decide ejecución local o remota.
  `action_feedback` mantiene un diario nativo acotado de 64 entradas, sin sockets,
  DTOs, textos UI ni reloj de frames. Conserva pendientes antes que terminales al
  desalojar entradas; la ventana de transporte permite como máximo 32 pendientes.
- **Adaptador LAN:** traduce tipos y mantiene `seq → {ticket, acción}` de la
  conexión actual. Valida clase y cantidad al recibir una respuesta, elimina la
  correlación al terminar y descarta respuestas sin pendiente. Un ACK genérico no
  puede confirmar un tramo. Ni recepción de resultado ni recibo mutan el mundo:
  la réplica autoritativa sigue siendo la única actualización del invitado.
- **Presentación:** usa el contrato de aplicación, localiza motivos/celda y muestra
  cantidad y materiales efectivamente cobrados o devueltos. No importa el protocolo.
  Menú Sistema: últimas tres entradas, solo lectura, sin botones de reenvío/deshacer;
  en ventanas demasiado bajas se omite la tarjeta para no tapar controles.

El diario registra pendientes al intentar enviar; las intenciones en la cola de
frame aún no transmitidas se convierten en «no enviada» si se descartan. El rechazo
inmediato de una entrega a la cola también se registra como no enviada. Los tickets
crecen durante la sesión y se conservan al restaurar la partida local; no se guardan
ni son IDs globales persistentes. Una identidad interna de diario evita que la UI
confunda el ticket #1 de una partida nueva con el #1 anterior.

## Estados y desconexión

- **Pendiente:** solicitud enviada, aún sin decisión conocida.
- **Aplicada:** cantidad confirmada; materiales cobrados al construir o devueltos
  al retirar. Sandbox informa ausencia de cobro/devolución, no inventa precios.
- **Rechazada:** motivo tipado; celda cuando se conoce (ocupada, terreno, cápsula,
  hueco, cinta cargada), materiales insuficientes, modo/selección cambiados o
  desbordamiento. Rechazo canónico = cero cambios parciales.
- **Sin confirmar:** hubo corte con solicitud pendiente. El host pudo ejecutarla.
  Revisar su fábrica antes de repetir; jamás se reproduce automáticamente.
- **No enviada:** descartada antes de entrar al transporte; no equivale a rechazo
  del host ni a una ejecución incierta.

Al desconectar se conserva el diario incluso después de restaurar el mundo local.
El aviso de resultado desconocido tiene prioridad sobre descartes posteriores de
cola para que no quede oculto. Una solicitud nueva toma de nuevo la prioridad.
Una respuesta antigua actualiza solo su propia entrada y no desplaza el recibo
más reciente ni dispara su sonido. Respuestas duplicadas se ignoran. No hay
persistencia/exactly-once entre reinicios ni recibo recuperable tras cerrar el juego.

Los materiales del resultado son costes/reembolsos canónicos, no diferencias de
inventario global: producción simultánea o botín de vegetación no se atribuyen al
coste del tramo. Los destinos de reembolso siguen las reglas existentes de silo/
mochila; el cliente no los elige y no acredita una segunda vez.

## Protocolo y guardas de arquitectura

LAN **v9**, incompatible con v8 y anteriores: ambos equipos usan la misma compilación.
`Packet::BeltResult` (tag 11) lleva secuencia, clase y éxito o error con dominio
estricto. `autofact-net` sigue sin depender de core; los DTOs no son el modelo de
aplicación. Requests y metadatos de réplica conservan su forma de v7. El guardado
permanece en **v11**, sin entradas de diario ni cambios de economía/simulación.

`python3 scripts/ci/check_layers.py` protege direcciones de dependencia core/net,
el diario y los tres módulos de vista de este corte. Se ejecuta en Linux, Windows y
macOS junto con fixtures positivos/negativos. No es un verificador universal de
arquitectura: es una guarda explícita del tramo migrado; Session conserva deuda
histórica. Los presupuestos de tamaño de módulos no se aumentan.

## Verificación reproducible

- `cargo test --workspace --locked`: contratos core, parser estricto, adaptador,
  correlación/duplicados, ACK erróneo, corte/restauración, cola y UI.
- `cargo check -p autofact-web --target wasm32-unknown-unknown --locked`.
- `python3 scripts/ci/test_layer_boundaries.py`, `check_layers.py`,
  `check_layout.py`, `check_repository.py` y los demás `test_*.py` de CI.
- `scripts/tests/test_native_lan.py`: dos procesos nativos con entrada del SO;
  ticket/cantidad y cobro/reembolso de cinco placas; captura del historial.
- `scripts/tests/test_native_construction.py`: recibo de resultado local, costes,
  gesto previo, portapapeles de ajustes y persistencia.

Los pilotos CPU/Xvfb de Linux no certifican dos PC físicos, Windows/macOS físicos,
firewall, audio escuchado, GPU ni FPS. No promueven por sí solos un candidato r9.
