# Entrada nativa: UI, cámara y redimensionado

## Fallos reproducidos

Tres regresiones se ejecutaron antes de cambiar producción y fallaron: los atajos
R/G atravesaban el inspector (rotaban una máquina y recogían su inventario), otros
atajos de mundo atravesaban paneles y el frame de cierre con Escape podía dejar
pasar acciones simultáneas. El menú de sistema tampoco era una frontera completa.

También se encontraron dos rutas fuera de esa frontera: P/Home se ejecutaban en
el host OpenGL antes de preguntar a la UI; y el hit-test de un frame de resize
utilizaba los rectángulos/foco del tamaño anterior.

## Política explícita

`desktop/input_boundary.rs` aplica propiedad de entrada alrededor del routing de
`view_input.rs`. No introduce otro mapa de teclas ni modifica las reglas del core.

- Un panel modal o menú de sistema posee tanto el frame de apertura como el de
  cierre. Se descartan por defecto los campos de comandos/movimiento de mundo.
- Guardar/cargar sobreviven **si el routing no los consumió**. Texto de marcadores,
  mapa e inicio/confirmación mantienen sus reglas específicas; no se reinyectan
  F5/F9 que ya hayan consumido.
- Los botones siguen pudiendo ejecutar acciones intencionales. I/F4/Escape, Tab,
  Enter y la pipeta de cierre conservan el routing existente. T se interpreta como
  toggle UI de investigación, no como comando oculto detrás de otro panel.
- Excepción contextual explícita: [G en el inspector](../guides/INSPECTOR_COLLECTION.md)
  activa el mismo comando del botón de recoger para la selección válida y con
  productos. Se consume dentro de UI, nunca se reinyecta como orden del mundo.
  No está activo en otros paneles ni en su frame de cierre/cambio.
- N no reemplaza una fábrica detrás de un panel ni al cancelar un tramo. Sigue
  disponible en Inicio y desde el mundo con la confirmación ya existente.
- Los gestos consumidos no reaparecen como clic, pipeta central o demolición al
  soltar: se limpian los latches de Session y se captura hasta soltar los botones,
  incluido el arrastre central/Alt. El hover inactivo sin gesto sigue disponible.
- Los tramos de cinta retienen su propio gesto: no se convierte un frame mantenido
  en una liberación artificial. Los atajos de mundo no atraviesan ese buffer.

No se congela la simulación por abrir un inspector; se evita que la UI ejecute
comandos involuntarios. La pausa continúa siendo una acción explícita.

## Resize y hosts

CPU y OpenGL llaman `input_at_viewport` con las dimensiones reales **antes** del
hit-test. Si cambian, se sincronizan escala y viewport lógico, se invalidan los
hits y el foco antiguos, y se consume el gesto pendiente. El siguiente pintado
reconstruye las zonas de clic. No se despacha una acción desde geometría obsoleta.

P/Home del host OpenGL se evalúan después del routing, solo cuando la UI no posee
el frame; eso incluye apertura/cierre simultáneo y resize. La cámara compartida
sigue preservando el punto focal al cambiar su viewport; no se cambian zoom,
proyección, límites de órbita ni fórmulas del ray-picking.

## Regresión y límites

Quince contratos en `desktop/tests/input_boundary_tests.rs` cubren comandos,
frames de cierre, texto, F5/F9, botones intencionales, captura central, latches,
N/inicio, tramos de cinta y foco de cámara/geometry nueva a varias escalas.
Se conserva el contrato previo de hover físico y muestreo escalado.

`scripts/tests/test_native_input_boundary.py` usa entrada real del sistema y
observación QA de solo lectura: inspector, menú, texto de marcador, cámara,
resize 800×600/1600×1200/1100×820, escalas 150/125/100, guardado byte a byte y
salida estricta 0. Puede ejecutarse con OpenGL o `AUTOFACT_TEST_CPU=1`.

```sh
cargo test --workspace --locked
cargo build --release -p autofact-game --locked
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_input_boundary.py
```

Cada repetición necesita un destino vacío en `AUTOFACT_TEST_OUTPUT`. El workflow
nativo incluye el nuevo piloto Linux y conserva construcción, ciclo de vida,
diagnóstico y paridad. No se cambian guardados v11, preferencias, licencias,
dependencias ni el cliente DOM web. No se certifican hardware, DPI, rendimiento,
macOS o Windows físico ni se promueve r9 por estas pruebas.
