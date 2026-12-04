# Pulido v0.9 — referencias y decisiones previas

Revisión realizada antes de modificar la simulación de v0.8.

## Fuentes primarias consultadas
- Factorio: https://wiki.factorio.com/Research — selección explícita en la pantalla tecnológica; el cambio de proyecto conserva progreso; ciencia consumida por laboratorios. Factorio usa un proyecto global por equipo, no asignaciones individuales en el juego base.
- Factorio: https://wiki.factorio.com/Lab — laboratorios alimentados por paquetes científicos y energía.
- Factorio: https://wiki.factorio.com/Mining — los minerales sólidos se agotan y los extractores se detienen cuando no quedan recursos.
- Satisfactory: https://satisfactory.wiki.gg/wiki/MAM — interfaz de árboles de investigación, requisitos, recompensas y acción explícita Research. Los MAM comparten proyecto/progreso; no se confunde con proyectos independientes por máquina.
- Satisfactory: https://satisfactory.wiki.gg/wiki/Resource_Node — los nodos principales son infinitos; los depósitos superficiales son finitos. No se atribuye a este juego el agotamiento de sus nodos automatizables.
- Satisfactory: https://satisfactory.wiki.gg/wiki/Indicator_Light — estados de trabajo, espera, falta de energía y reposo manual; el color debe acompañarse de explicación textual.

## Adaptación a Autofact, no copia literal
1. Cumplir la petición del usuario: cada laboratorio nace sin proyecto. El jugador selecciona una tecnología y confirma Investigar. No hay selección automática al terminar. El progreso y los desbloqueos son comunes, pero cada laboratorio necesita una asignación explícita propia.
2. La cápsula EV-07 sigue permitiendo la investigación inicial, también solo con una elección explícita.
3. Vetas finitas compartidas por láser y extractor. Solo se descuenta una unidad al entregarse efectivamente; una salida bloqueada no destruye mineral. Guardar/cargar y regenerar chunks no repone reservas agotadas.
4. Reserva inicial moderada y mayor riqueza lejos del aterrizaje: explorar y usar camiones adquiere una utilidad real, sin agotar el arranque en unos segundos.
5. Interfaz uniforme: identidad, estado explicado, entrada/salida, configuración visual y acciones secundarias. Investigación en ventana amplia como inventario; sin fórmulas ni elección automática por abrir la ventana.
6. Pulir las máquinas existentes, sin añadir trenes, planos, materiales ni más tecnologías en esta entrega.
