# Reparar transportadores sin destruir su carga

## Defecto reproducido

Al reanudar la fábrica real construida durante la prueba de primera fábrica,
se pausó y desmontó individualmente una cinta que llevaba Mineral de Hierro.
La cinta desapareció, pero su mineral no volvió al inventario. La reproducción
nativa se hizo antes de modificar código. Dos regresiones Rust fallaron también
contra el código anterior: faltaba exactamente la unidad transportada.

`World::demolish_at` ya prometía preservar el contenido interno antes de borrar
la entidad. Rescataba productos e insumos de almacenes/máquinas, pero no los campos
`Belt.item`, `UndergroundBelt.item`, `Inserter.held` ni `Splitter.buffer`.

## Corrección y límites de responsabilidad

Antes de `despawn`, la misma rutina de demolición toma una instantánea de la unidad
que realmente lleva ese transportador y la añade al rescate existente. No se
infieren objetos de sus filtros, orientación, progreso o receta.

- Costes: se conserva la carga y se reembolsa la construcción como antes.
- Sandbox: se conserva la carga; no se regalan materiales de construcción.
- El destino sigue siendo `refund_item`: mochila o silo según la red logística.
- Demoler de nuevo la celda vacía no devuelve nada más. Reconstruir produce un
  transportador vacío, no otro ejemplar de la carga rescatada.
- `despawn` sigue siendo la operación ECS de bajo nivel, no una segunda ruta de
  reembolso. Los depósitos y camiones conservan su rescate ya implementado allí;
  no se les añade otro rescate que duplicaría inventario.
- La retirada **por tramo** sigue admitiendo solo cintas vacías. No cambia su
  validación, sus transacciones ni su protección frente a cambios concurrentes.

La corrección está en core: interfaz, aplicación y anfitrión utilizan la API de
demolición existente. No requiere tocar LAN, mensajes, autoridad, predicción o
formato de réplica; el anfitrión ya llama `World::demolish_at` para `Demolish`.
No se añade interfaz o ayuda al jugador. No cambia recetas, costes, guardado v11
ni wire v8. Cambia el resultado defectuoso: la carga deja de desaparecer.

Se conserva la aritmética saturada de `ItemBag/refund_item`; no es una nueva
transacción de protección contra desbordamiento de saldos `u32::MAX`.

## Regresiones

`world/demolition_cargo_tests.rs` está separado de construcción. Cuatro pruebas:

1. Matriz de 288 casos: cuatro transportadores, nueve materiales, Cost/Sandbox y
   logística activada/desactivada, con/sin silo. Carga + reembolso exactos y una
   segunda demolición sin duplicado.
2. Transportadores vacíos: ningún objeto ficticio por tener un filtro configurado.
3. Desmontar/reconstruir: carga conservada, nueva cinta vacía y línea vecina intacta.
4. Guardar/cargar la carga recuperada y conservar la semántica de `despawn`.

```sh
cargo test -p autofact-core demolition_cargo_tests
cargo test --workspace --locked
cargo build --release -p autofact-game --locked
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env AUTOFACT_TEST_CPU=1 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_factory_rebuild.py
```

Omitir `AUTOFACT_TEST_CPU` para OpenGL. Cada ejecución requiere una carpeta vacía
en `AUTOFACT_TEST_OUTPUT`. El piloto usa una **partida de prueba deliberada**, no
Nueva partida: con recursos y electricidad/vetas desactivadas para aislar reparación.
Se explicita Cost y logística desactivada. No se debe atribuir esta prueba a la
progresión/economía inicial ni a una certificación de energía.

Con entrada real del sistema: copiar ajustes sin mutación, pipeta de ensambladora,
girar duplicado al Sur, construir, pegar receta/orientación del origen, alimentar
la nueva máquina, desmontar cinta cargada, recuperar 1 mineral + 1 placa de coste,
reconstruir con pipeta al Este, producir con el duplicado y seguir entregando en
la línea original. Guarda, cierra con código 0, relanza y comprueba el mineral.
Observación QA y lectura del guardado solamente; sin despachos QA de comandos.
No certifica GPU física, audio, FPS, DPI ni LAN de dos procesos.
