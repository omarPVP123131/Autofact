> Documento histórico conservado como contexto. Sus comandos y resultados no son la interfaz activa ni una ejecución actual de CI. Véase [documentación vigente](../../README.md).

# Autofact · escritorio nativo alpha.10

Extrae el ZIP completo y abre **Autofact.exe**. Sin navegador ni servidor. `Iniciar-CPU.cmd` abre el diagnóstico 2D. Alpha.9 permanece intacta como alternativa.

## Encontrar tu destino sin perder al ingeniero

- Si hay un destino activo, aparece una flecha hacia él cuando sale del área de juego despejada. Si está dentro, se representa con un rombo. Sin destino activo, la referencia es **Base EV-07**.
- La etiqueta muestra distancia **desde el ingeniero**, no desde la cámara. Clic en ella: **ver la zona**, sin caminar ni teletransportar al jugador.
- **Seguirme** vuelve al ingeniero. **Ver base** solo mueve la cámara. F4 conserva el mapa y sus marcadores.
- La flecha se recalcula con la cámara, incluida la órbita en OpenGL. El modo CPU es un diagnóstico 2D: no añade órbita 3D.
- Para no tapar los controles, la etiqueta cede temporalmente su espacio a una confirmación de acción. También se oculta al construir o abrir paneles.

## Previsualizar antes de colocar

La huella y la flecha de orientación indican si se puede construir. La tarjeta inferior conserva la razón concreta de un rechazo: materiales, terreno, investigación o espacio ocupado.

En los tipos cubiertos se añaden celdas **E / S** antes de construir:

- **Horno / ensambladora nueva:** seis celdas de admisión lateral y dos de salida, según su dirección. Los brazos conservan su excepción de admisión por cualquier cara.
- **Brazo:** recoge detrás y entrega delante.
- **Cinta:** muestra la celda de entrega y dirección de transporte. Una cinta vacía admite desde cualquier cara; no se inventa una única entrada posterior.
- **Extractor:** entrega delante; la entrada es la veta bajo su celda.
- **Subterráneas y otros tipos:** no se promete un puerto cuando depende del emparejamiento u otra regla no cubierta. El detalle se consulta tras colocar.

La tarjeta enumera destinos externos y el receptor que existe en cada celda. **La geometría no demuestra compatibilidad de material ni caudal.** Solo se evalúa aceptación para el material conocido de la receta inicial de una ensambladora nueva: Cable. Para los demás materiales previstos se muestra “material por evaluar”; el inspector de la máquina ya construida ofrece el diagnóstico disponible. Una colocación inválida no promete conexión.

## Confirmaciones de acciones

Una tarjeta breve confirma **colocado**, **orientación actualizada**, **reorientado**, **desmontado** o **acción no completada**. Algunas acciones añaden un marco sobre el punto afectado. La tarjeta expira también con la simulación pausada y no se guarda en la partida.

Estas confirmaciones observan el feedback ya emitido por la sesión: muestran la última acción reconocida, no un historial exhaustivo de todas las operaciones de un arrastre.

**Corrección importante:** un clic que empieza sobre UI queda capturado hasta soltar el botón, aunque desaparezca una confirmación o se cierre el panel. No debe empezar a colocar o desmontar en el mundo al desaparecer el control.

## Se mantiene

Escala global 100/125/150 %, ajuste automático para ventanas pequeñas, inventario compacto, filtros de avisos, guardado F5 y carga F9. No se cambian recetas, costes, simulación ni formato de partidas. Ver `docs/history/alpha/LEEME_ESCALA_ALPHA9.md` para la distinción entre escala solicitada y efectiva y la compatibilidad al alternar versiones.

## QA y límites

189 pruebas Rust Linux / 192 Windows-target bajo Wine. El piloto específico ejecuta 24 comprobaciones, dos procesos y diez capturas en cada una de tres configuraciones: Linux/OpenGL Mesa, Windows-Wine/OpenGL Mesa y Windows-Wine/CPU. Incluye perder la referencia de un destino, volver al ingeniero, girar la vista, previsualizar, girar/colocar/desmontar una cinta, rechazar una construcción sin materiales, mantener un clic mientras expira la tarjeta y guardar/reabrir.

También se repitieron escalado, puertos con producción real, atlas/juego, continuidad HUD con backup y ciclo de vida. El replay determinista compara 186 estados y ocho trazas entre plataformas.

**No es certificación sobre Windows real, GPU física, cambios de DPI entre monitores ni rendimiento.** No se ejecutó CI remoto ni QA del jugador. No hay servicio permanente, acceso a tu PC ni sincronización automática de partidas con Drive. Informe ilustrado y manifiesto de evidencia incluidos en el ZIP.
