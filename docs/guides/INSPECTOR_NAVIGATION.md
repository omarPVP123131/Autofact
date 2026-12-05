# Cambiar de máquina sin cerrar el inspector

Cuando hay varias máquinas del mismo tipo, la cabecera del inspector muestra
**Anterior**, posición/total y **Siguiente**. Recorre anclas en orden de filas
(`y`, después `x`), con vuelta al inicio/final. No ordena por ID de entidad,
receta, distancia o diagnóstico; los distintos niveles de ensambladora comparten tipo.

Seleccionar no configura. La configuración copiada se conserva al cambiar de
máquina; **Pegar ajustes** continúa siendo explícito y sujeto a la validación
existente. No se transfieren objetos ni progreso. Una pieza única no añade botones.
Si la cabecera es demasiado estrecha, se omiten; se puede seleccionar desde el mapa
como antes. Tab y activar siguen recorriendo los controles normales del modal,
sin nuevos atajos que compitan con los existentes.

La selección no mueve cámara ni ingeniero, no construye, no pausa máquinas y no
modifica inventario. Al cambiar se reinician scroll, foco y subvista del destino
para no reutilizar controles de la máquina anterior. Los ajustes reales se leen
de la nueva selección, nunca se heredan implícitamente de la anterior.

## Responsabilidad y concurrencia

`desktop/inspector_navigation` realiza una pasada sin asignaciones por las
posiciones del mundo instalado. Consulta el tipo canónico de core; no recorre
cada celda de la huella ni conserva IDs entre réplicas. Cada acción vuelve a
consultar el mundo, así que no usa una lista de destinos obsoleta si desaparece
una máquina. Selección borrada o modal incompatible: no hace nada.

El dispatch trata esta acción local antes de las rutas de autoridad; el módulo
no importa transporte y `check_layers.py` protege la frontera. No se cambia
core, red, economía, guardado v11 ni wire v8. En invitado solo cambia su selección:
configurar sigue usando las acciones autoritativas existentes.

## Pruebas

```sh
cargo test --workspace --locked
python3 scripts/ci/check_layers.py
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env AUTOFACT_TEST_CPU=1 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_inspector_navigation.py
```

Omitir `AUTOFACT_TEST_CPU` para OpenGL. El piloto verifica cabeceras de
ensambladora y horno, navegación circular, portapapeles conservado, pegado solo
explícito, máquina cargada, selección única, guardado y salida cero. El piloto
LAN comprueba además el cambio local en invitado antes del pegado autoritativo.
Se requiere salida vacía y binario release compilado. Xvfb/Mesa no certifica
GPU física, audio, Windows PowerShell 5.1, 60 FPS ni dos PC físicos.

Sin misiones nuevas, avisos automáticos ni ampliación de la guía opcional.
