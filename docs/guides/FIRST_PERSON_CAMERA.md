# Cámara desde los ojos del ingeniero

**F6** alterna entre la cámara normal y primera persona en el renderizador 3D
nativo y WebGL2. No es una cámara voladora: la posición del ojo sigue al
ingeniero, incluida la altura de cintas y losas. No añade objetivos ni tutoriales.
El fallback CPU sigue siendo cenital y no activa este modo.

- **WASD / flechas:** mueven al mismo ingeniero, con las colisiones y ejes de
  movimiento actuales, relativos al giro de cámara.
- **Arrastrar con botón central:** usa el giro y la inclinación ya existentes.
- **U/E y Z:** giran; **RePág / AvPág:** cambian la inclinación con el mismo
  sentido que en la vista normal. E conserva su prioridad para rearmar fusibles.
- **Inicio (Home):** restablece la mirada horizontal en primera persona.
- **F6 otra vez:** restaura el foco, giro, inclinación, zoom y modo de seguimiento
  de la cámara anterior; no teletransporta al ingeniero. El seguimiento normal,
  si estaba activo, puede volver a acercarse al jugador después.

La inclinación usa el suavizado común, pero permite mirar arriba y abajo
(aproximadamente ±77°). La órbita conserva sus límites originales. En primera
persona no hay paneo libre ni zoom de rueda. Las órdenes explícitas de vista
(minimapa, Ver base, cápsula, presets de zoom) vuelven a la cámara normal.
C no desengancha la primera persona.

Se oculta únicamente el cuerpo local para no ver dentro del casco. El otro
ingeniero y los efectos de luz/láser siguen presentes. No hay captura permanente
del ratón: el cursor sigue disponible para interactuar con la fábrica y la UI.

## Protección de entrada y selección

La UI modal y la recuperación de foco conservan la propiedad de la entrada:
F6 no atraviesa inventario, inspector, mapa, menús o campos de texto. Un tramo
bufferizado activo se cancela sin construir; se puede pulsar F6 nuevamente al
terminar ese gesto. Un clic sostenido no construye al cambiar de cámara.

Los controles de mirada siguen respetando la captura de la UI: apartar el cursor
de sus botones para girar/inclinar, igual que en la cámara normal.

Los rayos hacia el cielo, detrás del ojo o a más de 24 celdas no seleccionan suelo.
La construcción, retirada y extracción no convierten esos rayos en celdas falsas.
Se mantiene el picking al plano del suelo; esto **no** incorpora selección por
caras/altura de modelos ni un nuevo sistema de oclusión.

## Separación de responsabilidades

`camera/first_person.rs` contiene la geometría y el picking fallable.
`session/first_person.rs` conserva/restaura la vista y conecta el ojo al jugador.
La frontera de entrada nativa sigue filtrando foco, UI y gestos. No cambian
`autofact-core`, el formato de guardado ni el protocolo LAN: cada jugador tiene
su cámara local, usando los ejes de movimiento 3D ya existentes.

## Validación reproducible

```sh
cargo test --workspace --locked
cargo build --release -p autofact-game --locked
cargo build --release -p autofact-web --target wasm32-unknown-unknown --locked
AUTOFACT_TEST_EXECUTABLE=/ruta/al/autofact \
AUTOFACT_TEST_OUTPUT=/var/tmp/autofact-fp-piloto-nuevo \
MESA_SHADER_CACHE_DIR=/var/tmp/autofact-mesa \
xvfb-run -a -s '-screen 0 1920x1200x24' \
  python3 scripts/tests/test_native_first_person.py
```

El piloto usa teclado/ratón del SO y comprueba alternancia, propiedad de menús,
movimiento, mirada, clic al cielo, restauración y salida con código cero.
Linux/Mesa automatizado no certifica Windows físico, rendimiento, audio ni LAN
en dos equipos. La compilación Wasm no equivale a una prueba de navegador.
