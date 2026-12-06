# Arranque guiado · escritorio nativo

Abre **ARRANQUE · Ver objetivos** en el HUD. El panel es opcional y se puede
ocultar con el mismo botón. No bloquea la fábrica ni cambia la herramienta.
Los objetivos son actividades de esta sesión, no recompensas ni tecnologías:

1. **Extrae mineral:** observar bajar la reserva de una veta de hierro o cobre.
   Sirven el láser y un minero que realmente extraiga; el kit inicial no cuenta.
2. **Funde placas:** observar consumo en una fundición y aumento de su material
   de salida en los inventarios/buffers observados, con modo estable.
3. **Mueve carga por cinta:** observar un objeto avanzar por una cinta normal,
   manteniendo su tipo y la dirección. Colocar cintas vacías no completa el paso.
4. **Fabrica en ensambladora:** observar consumo de los ingredientes de un lote y
   aumento del producto de la receta estable. Colocar/configurar la máquina no basta.

Los pasos se pueden observar fuera de orden; la ayuda apunta al primero pendiente.
**Localizar destino** centra solo la cámara en la veta o máquina existente más
cercana al ingeniero. No camina, construye, teletransporta ni deposita materiales.
Sin destino válido, el botón queda deshabilitado y la ayuda explica qué preparar.
Usa **Seguirme** para volver al ingeniero y **Ver base** para encuadrar la fábrica.

El panel recuerda que la pausa impide observar actividad. Se oculta bajo modales
y en Sistema; al ocultarlo deja de interceptar el área del panel. En ventanas
pequeñas solo aparece la cabecera si no cabe el contenido sin invadir la hotbar;
en tamaños lógicos muy pequeños se omite. El seguimiento sigue activo al plegarlo.

## Guardado, sesiones y cooperativo

El progreso es **efímero**: cargar/reemplazar la partida o cambiar entre local e
invitado reinicia la observación. Guardar no borra lo observado, pero los objetivos
no se escriben en el archivo. No se concede progreso retroactivo por stock cargado.
No es un tutorial persistente, un logro oficial ni un contador económico.

En invitado se lee la fábrica instalada desde la réplica del anfitrión, sin
simularla localmente. Abrir, ocultar y localizar son controles UI locales. Se
mantienen el protocolo LAN y **guardado v11**: la guía no añade comandos ni paquetes.

## Alcance de la evidencia

El observador compara muestras, no dispone de un libro mayor de producción.
Exige más que stock o edificios presentes, y rebasa su referencia cuando cambia
la topología para no atribuir una sustitución a producción. Las actividades pueden
pertenecer a máquinas diferentes: **4/4 no prueba que toda la cadena esté conectada**.

Con producción/consumo simultáneos, reposición continua o réplicas espaciadas puede
no ver un lote o el movimiento entre muestras. Debe observar actividad posterior;
no se inventa progreso histórico para compensarlo. Operaciones manuales simultáneas
pueden volver ambiguas las diferencias de inventario; no usar este panel para
contabilidad, recompensas, antitrampas ni estadísticas autoritativas.

La lógica de evidencia vive en `startup_guide`, separada de `desktop/startup`.
La sesión expone un sello de continuidad del mundo instalado: una decodificación
completa de la misma réplica no parece una partida nueva. No se añaden reglas al
core ni se modifica el adaptador de red; solo se permiten los controles locales
en la lista de acciones invitadas de la UI. La guarda de capas protege el nuevo
observador y la vista contra importaciones de transporte.

## Pruebas

- Tests Rust: cadena productiva real; stock inicial/reembolsos/pausa insuficientes;
  rebase y reinicio; réplicas con ediciones parciales y reemplazos completos sin ticks
  locales; apertura, foco solo cámara, input, modales y tamaños compactos.
- `scripts/tests/test_native_startup_guide.py`: entrada real del SO, cadena activa,
  cuatro actividades, captura, persistencia sin objetivos y salida cero.
- `scripts/tests/test_native_lan.py`: abrir/localizar desde invitado sin alterar
  mundo ni ingeniero, además de las regresiones cooperativas existentes.
- `scripts/tests/test_native_route_order.py`: ambos codos en OpenGL; aserción de
  recibo tipado, en lugar del antiguo título genérico de construcción.

Pilotos Linux CPU/Xvfb y Mesa no equivalen a hardware físico, Windows/macOS GUI,
GPU, audio escuchado ni certificación de FPS. No promueven r9.
