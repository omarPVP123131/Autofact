# Señales de máquina sin más paneles

Se reutilizan las luces y los indicadores existentes. Colores consistentes:

- Verde: requisitos actuales disponibles; **no prueba producción ni caudal**.
- Cian: requisitos disponibles, pero simulación en pausa global.
- Gris: máquina pausada manualmente.
- Azul: problema de energía.
- Ámbar: insumos, veta, proyecto o módulos pendientes.
- Rojo: salida llena/bloqueada.

Los códigos existentes `IN`, `OUT`, `E!`, `V0`, `T?`, `C0` y `II` conservan una
alternativa al color. El contorno y los indicadores del mapa usan ahora el mismo
color que la luz/inspector; no todo bloqueo es ámbar ni toda pausa es verde.

En CPU TopDown una luz pequeña en la carcasa refleja ese mismo estado, una por
ancla; se omite por debajo de 24 px/celda. OpenGL conserva sus balizas 3D existentes.
No se añaden luces dinámicas, nuevas mallas, pulsos ni animaciones de trabajo ficticias.

Con la herramienta de inspección, pasar el cursor por una máquina muestra su
motivo breve en la **línea de estado existente**. No es otro panel ni un control.
Se oculta sobre HUD, modales y construcción; guardado y otros mensajes temporales
tienen prioridad. Pausa global se indica también si existen otros bloqueos.
La lectura describe la máquina completa aunque se apunte a una celda interior.

## Una fuente de diagnóstico

`factory_motion::machine_state` ya no repite los límites de inventario, requisitos
de receta, veta y proyecto: traduce `hud_feedback::condition`. Esa consulta también
alimenta los inspectores y las alertas. `machine_signal` adapta texto y color;
`draw/signals` dibuja la pequeña luz CPU y `desktop/machine_signal` usa la línea
existente. Ambas capas tienen pruebas de lectura/no mutación; signal y vista están
protegidas contra imports de transporte.

Sin cambios en economía, simulación, guardado v11 ni wire v8. En invitado se lee
la réplica instalada sin emitir comandos. La aceptación de conexiones sigue siendo
instantánea, no reserva capacidad ni garantiza producción futura.

## Pruebas reproducibles

```sh
cargo test --workspace --locked
python3 scripts/ci/check_layers.py
xvfb-run -a --server-args="-screen 0 1920x1440x24" \
  env AUTOFACT_TEST_CPU=1 LC_ALL=C.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 \
  /usr/bin/python3 scripts/tests/test_native_machine_signals.py
```

Omitir `AUTOFACT_TEST_CPU` para OpenGL. Los pilotos operan ventanas nativas con
entrada OS y QA de solo lectura. CPU verifica píxeles reales de las luces;
diagnóstico comprueba indicador rojo de salida, cantidades y reparación real;
LAN comprueba hover del invitado sin cambiar fábrica, ingeniero o inventario.
Xvfb/Mesa no certifica GPU física, Windows, audio ni 60 FPS/VSync.

Sin misiones, tutorial automático ni nuevos avisos permanentes.
