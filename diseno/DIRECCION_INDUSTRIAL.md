# Autofact · dirección vigente: fábrica tosca, pesada y usada

## Corrección explícita del jugador

> «No quiero que se vea limpio, si no tosco como una fábrica; referencias visuales toma de Satisfactory y Factorio».

Esta instrucción reemplaza la interpretación previa de pulido como simplificación y limpieza. Pulir significa coherencia, peso, materialidad y buena lectura; **no eliminar suciedad, complejidad mecánica ni desgaste**. Se mantienen las funciones existentes; no añadir máquinas para compensar el acabado.

## Referencias inspeccionadas, no solo mencionadas

### Satisfactory — galería oficial

- Fuente: https://www.satisfactorygame.com/
- Press: https://www.satisfactorygame.com/press/
- `referencias-industriales/satisfactory-3.jpg`: extractor, cintas cargadas, carcasa modular, marcos metálicos gruesos, cableado, contraste entre suelo/roca y estructura industrial.
- `referencias-industriales/satisfactory-8.jpg`: máquinas voluminosas, grandes bridas, tuberías y apoyos; pintura naranja y grafito con materiales diferenciados. No se necesita copiar su vegetación ni sus sistemas de tuberías.
- Tomar: construcción estructural creíble, espesor, puntos de unión, pintura industrial y metal expuesto. No interpretar todo Satisfactory como oxidado: la tosquedad para Autofact combina su peso mecánico con el desgaste de Factorio.

### Factorio — captura del press kit oficial

- Fuente: https://www.factorio.com/presskit (redirige al press kit de soporte).
- Captura: https://www.factorio.com/static/img/screenshots/screenshot-1.jpg
- `referencias-industriales/factorio-oficial.jpg`: terreno terroso irregular, hormigón marcado, bases oscurecidas, maquinaria de piezas mecánicas, bandas cargadas, densidad logística y acentos de funcionamiento sobre una paleta industrial apagada.
- Tomar: fábrica trabajada, suciedad localizada, contraste de materiales y actividad legible. No copiar sprites ni incrustar capturas como texturas del juego.

Las imágenes de terceros se conservan únicamente como referencia identificada. No son capturas de Autofact ni assets implementados.

## Traducción concreta a Autofact

| Superficie | Objetivo | Evitar |
|---|---|---|
| Terreno natural | Tierra compactada, grava y roca irregular a escala coherente; cambios de material y desgaste de uso | Plano beige, suelo vacío uniforme o ruido fotográfico con la misma intensidad en todas partes |
| Pavimento | Hormigón áspero / placas de acero; juntas hundidas, bordes desportillados, parches oscuros y zonas pulidas por roce | Baldosas limpias azuladas de showroom; agujeros/rejillas aleatorias sin estructura |
| Bases de máquinas | Hollín y polvo acumulados en contactos; apoyos visibles y sombras que anclen la masa | Objetos flotantes o aura negra idéntica alrededor de todo |
| Carcasas | Chapa gruesa, pintura ocre gastada, acero oscuro expuesto, tornillería y soldaduras legibles | Plástico uniforme, brillo de juguete o contornos artificialmente blancos |
| Cintas | Bastidor pesado, rodillos, goma gastada y carga visible; continuidad en giros y uniones | Tiras limpias o decoración que tape dirección/carga |
| Señalización | Amarillo de seguridad desvaído donde tenga función | Rayas amarillas por todo el suelo sin motivo |
| Atmósfera | Sombras, calor y humo ya existentes que refuercen producción, sin esconder máquinas | Suciedad como filtro de pantalla, oscurecer todo o brillo excesivo |

## Cómo debe distribuirse la suciedad

- Variación amplia del material de fondo; textura media para grava/desconchones; microdetalle reservado para acercamientos.
- Acumulación en juntas, recovecos y apoyos. Desgaste por roce en superficies expuestas y zonas de paso.
- Los hornos pueden sugerir calor/hollín y las zonas de mineral polvo; no fingir una simulación de suciedad persistente que no existe.
- Marcas vinculadas a geometría/ubicación reales, sin añadir colisiones, objetos recogibles ni recursos gratuitos.
- No copiar ni añadir tuberías nuevas solo porque aparecen en las referencias: trabajar sobre las máquinas y estructuras que ya existen.

## Estado y aceptación

- El estudio limpio anterior queda descartado como dirección, conservado como historial y respaldado previamente.
- Se restauraron `mesh3d.frag.glsl` y `mesh3d.rs` exactamente al estado oficial alpha.13 mediante hashes, antes de una nueva pasada industrial. No se alteraron saves, core ni Session.
- Este cambio es de dirección artística y referencias, **no una nueva implementación acabada**. No se publicó alpha.14 ni se presentan capturas de referencia como resultados del juego.
- Próxima implementación: primero materiales de suelo/placas y desgaste de modelos existentes; comparar de cerca y desde cámara jugable. Mantener cadenas productivas y QA nativo antes de publicar.
- Criterio: «se siente como una instalación de trabajo pesada y usada», conservando lectura de carga, dirección y estado. No «más limpio» ni simplemente «más oscuro».

## Actualización: primera implementación industrial probada

Se aplicó una primera pasada al shader y paleta de modelos existentes. Las fuentes ya no están en el estado restaurado alpha.13: esa restauración fue el punto de partida verificado. Cambios, capturas y limitaciones actuales en `pruebas-industrial/REVISION_INDUSTRIAL.html` y `ESTADO.json`. 224 pruebas Rust y 35 comprobaciones de rutas Linux aprobadas. No se ha probado Windows/Wine de nuevo. Aún faltan masa/materialidad visual, encuadre automático y lectura nocturna; no se presenta como acabado final.

## Pasada industrial 2 — continuación aprobada por el jugador

Se mantiene la dirección tosca aprobada. Se reforzaron carcasas de mineros/hornos con tapas atornilladas sin ampliar huellas; silos con más segmentos. Ver base ahora encaja instalación inicial y anexos construidos cercanos fuera del HUD; no depende de paneo de la revisión. Luz nocturna ambiental elevada discretamente; siguen zonas oscuras. 229 pruebas Linux / 232 bajo Wine y 35 verificaciones de rutas en cada plataforma. Capturas reales y pendientes en `pruebas-industrial2/REVISION_INDUSTRIAL2.html`. Alpha.13 estable intacta.


## Pulido de entorno 3 — árboles, menas, suelo, calor y empalmes

Se conserva la maquinaria pesada aprobada. Árboles ramificados y menas rocosas; juntas/patches de pavimento; material térmico condicionado a operación y empalmes laterales abiertos. 233 pruebas Linux / 236 Windows GNU bajo Wine, 35 rutas y 10 verificaciones de entorno por plataforma. Biblioteca 43830→42097 vértices, 56982→54795 índices; 60 mallas y cero pases/texturas adicionales. Medición llvmpipe acotada, sin garantía de GPU física ni costo cero. Informe y límites: `pruebas-entorno3/REVISION_ENTORNO3.html`. Core/saves/release alpha.13 preservados. No es alpha.14.


## Flujo 4 — movimiento, estados y partida nueva

Se implementó interpolación 3D de cintas con un tick de demora, inferencia conservadora de entradas laterales y relojes mecánicos que se congelan al detenerse. Estados según requisitos/capacidades reales, luz nocturna ambiental y etiqueta que diferencia viewport de margen HUD. Partidas nuevas reales Linux/Wine hasta primera ampliación: 31 checks cada una. Candidata final: 241/244 Rust, matriz nativa y 35 rutas cada plataforma. Los últimos ajustes de etiqueta/rotación se validan en la candidata final; hashes separados de las partidas nuevas anteriores. Core/saves/release estable sin cambios. Informe: `pruebas-flujo4/REVISION_FLUJO4.html`. No alpha.14, sin certificación GPU física/costo cero ni diversión.
