# AUTOFACT — Documento de Diseño de Juego y Arquitectura (GDD v0.9 · Base Viva)

> **Estado del documento:** v0.9 Consolidado (**Fases 1, 2A, 2B.1, 2B.2, 3A, 3B, 3.5 y 4A completadas**). Inventario de un clic, camiones autónomos y pulido de maquinaria/HUD; investigación explícita por laboratorio y vetas finitas. Expansión futura: trenes y planos industriales.  
> **Filosofía de desarrollo:** *Paso a paso, sin prisas, sin deuda técnica y dándole amor a cada detalle mecánico, visual y de controles antes de escalar en cantidad de máquinas.*  
> **Plataforma principal:** Ejecutable nativo de escritorio (`autofact-game` en Rust + OpenGL 3.3 Core, con respaldo `--cpu` intacto).  
> **Vista previa portátil:** Compilación WebGL2 + WASM autónoma (`jugar_autofact.html`) con la misma simulación, mallas 3D CAD y shaders `.glsl`; interfaz web adaptada a ventanas modales.

---

## 1. Visión, Escala Planetaria y Fantasía Central

**Autofact** es un juego de automatización industrial en **3D real** con cámara orbital táctica (`47°` tres-cuartos con giro e inclinación libres) que fusiona **50 % la solidez arquitectónica, puertos directos y limpieza técnica de *Satisfactory*** con **50 % la legibilidad logística, brazos insertadores, mundo abierto procedural por semilla y atmósfera nocturna de *Factorio***.

### Aclaración Clave de Escala: Banco de Pruebas MVP vs. Planeta Abierto por Semilla
- La explanada FICSIT actual (`26×18` losas de hormigón armado rodeada de cuenca geológica basáltica) es **únicamente el banco de pruebas de ingeniería inicial (MVP / Zona Cero de Impacto)** para calibrar colisiones, shaders PBR, sombras `2K`, audio mecánico y ergonomía al milímetro.
- **El mundo real de Autofact es un Planeta Abierto Procedural por Semilla (`Seed: u64`) estilo *Factorio***:
  - Sin muros artificiales ni plataformas flotantes cerradas: el jugador aterriza junto a **`EV-07`** en el chunk `(0, 0)` y puede caminar, pavimentar losas industriales y tender líneas logísticas libremente en cualquier dirección del planeta.
  - Los yacimientos cercanos al punto de impacto garantizan el arranque (Hierro, Cobre, Piedra y Carbón iniciales), mientras que las cuencas lejanas generadas por semilla ofrecen vetas de mayor riqueza y minerales avanzados (Cuarzo/Sílice, Crudo/ Sulfuro, Titanio), motivando la futura red de transporte de larga distancia.

### Premisa Narrativa: Cápsula `EV-07`
Durante una maniobra de evacuación orbital, la cápsula de ingeniería **`EV-07`** sufrió una desviación atmosférica y se estrelló en una meseta basáltica rica en magnetita. El resto de la tripulación cayó dispersa a decenas de kilómetros en otros biomas del planeta (`EV-03`, `EV-11`, `EV-14`). Levantar una megafábrica automatizada es la única vía para alimentar el transpondedor orbital, triangular sus balizas y establecer rutas logísticas hacia ellos.

---

## 2. Los 4 Pilares de Diseño

1. **Ergonomía Industrial e Interfaz por Clic Izquierdo (*Game Feel* primero):**
   - **Clic Izquierdo directo sobre cualquier máquina existente abre su Interfaz Interactiva de Maquinaria** al instante (tanto en modo Cursor `[Q]` como mientras sostienes una herramienta de construcción, evitando demoliciones o sobreescrituras accidentales).
   - **Pipeta contextual (`Q` / clic central)** estilo Factorio, **Cintas *Smart*** que invierten sentido y curvan esquinas al arrastrar sin demoler ni gastar placas extra, y **auto-emparejamiento inteligente** de túneles subterráneos.
2. **Logística Híbrida 3D (*Puertos Directos × Brazos Insertadores × Subterráneos*):**
   - Las máquinas pesadas conservan **puertos directos de cinta** limpios al estilo *Satisfactory*, mientras que los **Brazos Insertadores 3D (`1×1`)** permiten carga lateral, extracción selectiva desde Silos/Hornos y filtrado quirúrgico, complementados por **Cintas Subterráneas** que cruzan bajo hasta `4` celdas ocupadas (`span` máx. `5`).
3. **Claridad Industrial "Cero Plastilina" + Diagnóstico Instantáneo:**
   - Materiales PBR lineales sobre geometría CAD biselada, vetas minerales facetadas reales, **semáforo LED 3D físico** en cada chasis, **Overlay `Alt`/`Tab`** de puertos E/S y túneles subterráneos en cian/ámbar, y **Minimapa táctico interactivo**.
4. **Atmósfera Planetaria Viva:**
   - Ciclo solar continuo (**Amanecer -> Día -> Atardecer -> Noche profunda estilo Factorio**) con **linterna cónica real en el casco** del ingeniero, faros de trabajo en maquinaria y control rápido de hora con `L`.

---

## 3. Decisiones Consolidadas de Progresión y Fases

Estas decisiones fueron acordadas explícitamente para mantener una curva de aprendizaje limpia y cero deuda técnica:

### 3.1 Investigación Híbrida en 2 Etapas (`EV-07` Inicial -> Laboratorios `2×2`)
1. **Etapa Inicial — Núcleo de Análisis Integrado en `EV-07`:**
   En los primeros compases de la partida, el jugador **no necesita fabricar laboratorios dedicados antes de estabilizar su industria básica**. La propia cápsula estrellada **`EV-07`** recibe placas/componentes iniciales por cinta transportadora en sus puertos físicos, procesando las primeras tecnologías fundamentales (logística subterránea, brazos filtradores, metalurgia del cobre y ensamblaje Mk.1).
2. **Etapa Industrial — Laboratorios Modulares `2×2`:**
   Una vez dominado el ensamblaje inicial, se desbloquean los **Laboratorios de Calibración (`2×2`)** escalables en paralelo. El jugador diseña matrices de laboratorios alimentadas por cintas y **Brazos Insertadores 3D** (incluyendo paso de paquetes de telemetría de laboratorio a laboratorio al estilo *Factorio*), mientras `EV-07` pasa a actuar como **Transpondedor de Hitos Mayores de Fase**.

### 3.2 Escala Modular de Maquinaria (`Mk.1 2×2 -> Mk.2 3×3 -> Mk.3 4×4`) y Economía de Mochila
- **Huellas Escalables por Tier:** La **Ensambladora CNC Mk.1** arranca en huella compacta **`2×2`** (`Footprint::for_tier(tier)`) para encajar con agilidad junto a las Fundiciones `2×2`, dejando la arquitectura lista para **Ensambladoras Pesadas Mk.2 (`3×3`)** y **Plantas de Manufactura Mk.3 (`4×4`)** de 3–4 insumos y mayor velocidad.
- **Fundición Inteligente (`Auto` + Bloqueo Opcional):** Un mismo modelo de Fundición `2×2` funde **Hierro** o **Cobre** automáticamente según el mineral que entre cuando su tolva está vacía (`SmelterMode::Auto`), permitiendo además fijar `Solo Fe` o `Solo Cu` en su Interfaz de Clic Izquierdo para blindar líneas dedicadas.
- **Economía Progresiva (`Mochila [G]` -> `Red Logística de Silos`):** En `Modo Costos [M]`, el pionero construye inicialmente consumiendo materiales de su **Mochila personal** (recogiendo lotes de Silos o máquinas cercanas con **`[G]`** o desde la Interfaz de Clic Izquierdo). En **Fase 2B.2**, una investigación tecnológica desbloqueará la **Red Logística de Almacenes**, permitiendo construir consumiendo directamente del stock global de todos los Silos conectados.

### 3.3 Mapa de Fases Consolidado

| Fase | Estado | Enfoque Mecánico y Técnico | Entregables Clave |
| :--- | :--- | :--- | :--- |
| **Fase 1 & 1.5** | **✓ Completada** | Núcleo determinista `20 TPS`, Motor 3D OpenGL 3.3 + WebGL2, Ciclo Solar, Pipeta `Q` y Cintas *Smart* | Cadena `Veta Fe -> Minero -> Cinta -> Fundición 2×2 -> Splitter -> Silo`, `EV-07` y sombras `2K` |
| **Fase 2A** | **✓ Completada** | **Logística Híbrida 3D + Interfaz Interactiva por Clic Izquierdo** | **Cinta Subterránea** (`span <= 5`, auto-par), **Brazo Insertador 3D** (`180°` + filtro), **Splitter con Filtro Izquierdo** y **UI Interactiva por Clic Izquierdo** |
| **Fase 2B.1** | **✓ Completada** | **Cobre + Ensambladora CNC Mk.1 (`2×2`) + Mochila Progresiva (`[G]`)** | Vetas 3D de **Malaquita/Cobre**, `Placa Cu`, `Bobina Cu`, `Engranaje Fe`, `Módulo Telemetría Mk.1`, **Ensambladora CNC `2×2`** multi-receta, filtros de 7 ítems y `.map` **v5** |
| **Fase 2B.2** | **✓ Completada** | **Investigación en `EV-07` + Árbol Tecnológico + Laboratorios `2×2` + Mk.2 (`3×3`)** | Bahía física `PodDockBay` en **`EV-07`** (`x=0`), Árbol Tecnológico `[T]` (4 nodos), **Red Global de Silos**, mejora en sitio a **Ensambladora Mk.2 (`3×3 · 1.5×`)**, **Laboratorio Modular `2×2`** encadenable por Brazos 3D, Haz Orbital y `.map` **v6** |
| **Fase 3A** | **✓ Completada** | **Planeta Abierto `32×32` por Semilla + Carbón Antracita + Losas FICSIT (`+35 %`)** | Chunks procedurales `32×32` (`seed: u64`), 3 biomas geológicos, vetas 3D de **Carbón Antracita**, construcción libre en suelo natural + **Losas FICSIT `[B]`** (`+35 %` vel.), *Frustum Culling* 3D, **Radar Planetario** exploratorio y `.map` **v7** |
| **Fase 3B** | **✓ Completada** | **Red Eléctrica Híbrida 3D (Catenarias *Factorio* × Disyuntor *Satisfactory*)** | Micro-reactor **`EV-07`** (`15 MW`), **Postes Eléctricos 3D `[0]`** (cobertura `7×7` + catenarias colgantes `<= 10` celdas), **Generador Térmico `2×2`** (`+15 MW`, volante giratorio + humo doble), **Disyuntor por Red `[E]`** y `.map` **v8** |
| **Fase 3.5** | **✓ Completada** | **Ecosistema Xeno-Industrial + Láser Extractor 3D + Taller Manual `[I]` + Barra Rápida Reasignable `1..0`** | Bosques de **Xeno-Árboles Bioluminiscentes**, **Peñascos Ricos** y **Restos Orbitales `EV`**, recurso **`Xeno-Madera`** (biomasa térmica + postes tempranos), **Láser Extractor 3D** (`[Q]+Clic` o `[V]`), **Bodega de Emergencia `EV-07`**, **Taller Portátil** (6 recetas en cola), **HUD Descongestionado + 10 Ranuras Reasignables** y `.map` **v9** |
| **Fase 4A** | **✓ Completada** | **Camiones y estaciones + Inventario visual** | Estación `2×2`, flota autónoma, rutas A* con preferencia por carreteras, carga/descarga por cintas/brazos, creación automática de pasos previos y `.map v10` |
| **Pulido v0.9** | **✓ Completado** | **HUD y maquinaria existentes** | Ventanas coherentes, investigación explícita/local, pausa y reservas finitas persistentes `.map v11` |
| **Fase 4B** | **Siguiente** | **Trenes, Planos y expediciones** | Ferrocarriles, señalización, *Blueprints* y cápsulas aliadas |

---

## 4. Arquitectura de Rendimiento para Planeta Abierto (`Chunk Streaming`)

Para garantizar que un mundo abierto estilo *Factorio* mantenga **`60 FPS` sólidos en render y `< 2 ms/tick` en simulación** incluso con decenas de miles de estructuras y millones de celdas exploradas, el motor sigue estas reglas estrictas de arquitectura:

1. **Particionado Espacial en Chunks de `32 × 32` Celdas (`ChunkCoord(i32, i32)`):**
   - El mapa global deja de ser un rectángulo fijo y pasa a ser un diccionario disperso de chunks `32×32` generados determinísticamente bajo demanda a partir de `(seed: u64, chunk_x, chunk_y)` mediante ruido coherente multi-octava + campos Voronoi para cuencas minerales.
   - Sólo se serializan en `.map` los chunks modificados por el jugador o con entidades activas (*delta-saving*), manteniendo archivos de guardado ligeros y rápidos.
2. **Separación de Chunks Activos vs. Inactivos y Transporte `O(1)`:**
   - Los chunks sin maquinaria solo almacenan su losa/geología compacta (`u8` por celda) y tienen **costo `0` por tick** en `autofact-core`.
   - Próxima optimización de cintas (*Transport Lines* estilo Factorio): agrupar tramos continuos de cintas sin ramificaciones en segmentos contiguos donde avanzar toda la fila de ítems cuesta `O(1)` por tramo en lugar de iterar celda por celda.
3. **Renderizado 3D con *Frustum Culling* por Chunk + *Instancing* Agrupado:**
   - La cámara `Orbit3D` calcula la huella del *frustum* sobre el plano `z = 0` (con margen para sombras solares) y **descarta bloques enteros de `32×32` celdas fuera de pantalla en `O(1)`** antes de empaquetar instancias GPU.
   - La malla de terreno exterior y de losas FICSIT se cachea por chunk (regenerándose únicamente cuando se construye o demuele una losa en ese chunk), evitando reconstruir geometría estática cada fotograma.

---

## 5. Catálogo Mecánico Actualizado (Hasta Fase 4A)

- **Láser Extractor 3D del Pionero (`[Q]` + mantener Clic Izquierdo sobre objetivo, o mantener `[V]` en Web / `[Z]` en nativo):** Alcance `11.5` celdas con haz de plasma cian 3D, iluminación puntual dinámica y chispas de corte; extrae **vetas infinitas** (`Fe`, `Cu`, `Carbón`), tala **Xeno-Árboles** (`+4 Xeno-Madera`) y **Matorrales** (`+2 Xeno-Madera`), fractura **Peñascos Polimetálicos** (`+3 Mena Fe, +2 Mena Cu, +2 Carbón`) y desguaza **Restos Orbitales `EV`** (`+Placas Fe/Cu, +Engranajes, +Bobinas y +Módulo`).
- **Terminal Personal `[I]` (Mochila `3×3` + Taller Portátil + Catálogo Reasignable `1..0`):**
  - **Taller Portátil con Cola (`HandCraftState`):** Fabrica a mano 6 recetas esenciales (`Placa Fe`, `Placa Cu`, `Carbonizar Madera: 2 Mad -> 1 Carbón`, `Bobina Cu ×2`, `Engranaje Fe`, `Módulo Mk.1`) con botones `+1` / `+5` y cancelación con reembolso `100 %`.
  - **Catálogo de Construcción (12 edificios) + Barra Rápida de 10 Ranuras (`1..9, 0`):** Permite equipar cualquier edificio o asignarlo a las teclas `1..0` pasando el ratón y pulsando el dígito (o con Clic Derecho directo en la barra rápida).
- **`Cinta Transportadora` (`1×1`, costo: `1 Fe`, `0 MW`):** `120 ítems/min`, *Smart Overwrite* al arrastrar, transporta los **9 ítems 3D** (incluida **`Xeno-Madera`**) y sigue operando durante apagones para cebar calderas.
- **`Cinta Subterránea` (`1×1`, costo: `3 Fe`, `0 MW`):** Auto-emparejada hasta `5` celdas (`4` libres bajo tierra); su Interfaz por Clic Izquierdo (`[F]`) alterna entre `▼ Entrada` y `▲ Salida`.
- **`Brazo Insertador 3D` (`1×1`, costo: `3 Fe`, `0.25 MW`):** Giro `180°` entre cintas, Silos, Fundiciones, Ensambladoras CNC, Generadores Térmicos, `EV-07` y Laboratorios `2×2` (*daisy-chaining*), con **Filtro Selectivo de 9 ítems**.
- **`Splitter Logístico` (`1×1`, costo: `4 Fe`, `0 MW`):** Reparto `1 -> 3` con **Filtro de Salida Izquierda** para cualquiera de los 9 ítems industriales.
- **`Minero de Veta Mk.1` (`1×1`, costo: `8 Fe`, `1.5 MW`):** Extrae automáticamente `Mena Fe`, `Mena Cu (Malaquita)` o `Carbón Antracita` según el yacimiento geológico bajo su barrena 3D.
- **`Fundición Industrial Mk.1` (`2×2`, costo: `12 Fe`, `2.5 MW`):** Funde `Mena Fe -> Placa Fe` o `Mena Cu -> Placa Cu` con crisol incandescente diferenciado y selector `Auto / Solo Fe / Solo Cu` por Clic Izquierdo (`[F]`).
- **`Ensambladora CNC Mk.1` (`2×2`, `4.0 MW`, costo: `10 Fe + 6 Cu`) -> Ampliable en sitio a Mk.2 (`3×3`, `7.0 MW`, `+12 Fe + 10 Cu`, `1.5×` velocidad):** Pórtico CNC X-Y animado, admisión multi-insumo y selector interactivo de receta (`Bobina de Cobre`, `Engranaje de Hierro`, `Módulo de Telemetría Mk.1`).
- **`Silo Multi-Recurso` (`1×1`, costo: `15 Fe`, `0 MW`):** Almacena simultáneamente los 9 tipos de ítems; tras investigar **Red Logística de Silos**, abastece directamente cualquier construcción en `Modo Costos [M]`.
- **`Laboratorio Modular` (`2×2`, costo: `12 Fe + 8 Cu`, `4.0 MW`, requiere Tech 1):** Cámara analítica octogonal con núcleo giroscópico luminoso (`60 Mod/min`); admite alimentación por cintas en sus 4 caras y encadenado de módulos Lab-a-Lab con Brazos Insertadores 3D.
- **`Poste Eléctrico 3D` (`1×1`, costo: `2 Fe + 2 Cu` o alternativa temprana `2 Xeno-Madera + 2 Bobina Cu`):** Celosía metálica 3D con aisladores cerámicos luminosos; tiende automáticamente **catenarias parabólicas 3D** hasta `10` celdas y energiza su **zona cuadrada `7×7`**.
- **`Generador Térmico 2×2` (`12 Fe + 6 Cu`, aporta `+15.0 MW`):** Caldera bicombustible que quema **`Carbón Antracita`** (`4.0 s/ud`) o **`Xeno-Madera`** (`2.0 s/ud`) por cintas, Brazos 3D o carga desde Mochila cuando su red tiene demanda activa.
- **`Losa Industrial FICSIT` (`[B]`, `1×1`, costo: `1 Fe`):** Pavimentado estético que otorga **`+35 %` de velocidad de marcha** y despeja flora alienígena automáticamente abonando su madera en la Mochila.
- **Cápsula `EV-07` (`PodDockBay`, `x=0, y=8..11`, Micro-Reactor `+15.0 MW` + Bodega de Emergencia):** Incluye un **Kit de Aterrizaje reclamable (`48` suministros)**, núcleo inicial de `15.0 MW`, investigación Etapa 1 (`40 Mod/min`) y **Transpondedor Orbital**.

---

## 6. Controles Estándar (Escritorio y WebGL2)

| Acción | Atajo / Gesto Principal |
| :--- | :--- |
| **Láser Extractor 3D del Pionero** | Mantener **`[V]`** (Web) / **`[Z]`** (Nativo), o en Cursor **`[Q]`** mantener **Clic Izquierdo** sobre vetas, flora o restos `EV` |
| **Mochila, Taller Portátil y Catálogo** | Tecla **`[I]`** (o clic en `Mochila · Taller [I]` / botón `[I]` de la barra inferior) |
| **Barra Rápida Reasignable (10 ranuras)** | Teclas **`1`..`9`, `0`** (Clic Derecho en una ranura cambia su edificio; en `[I]` pasa el ratón y pulsa `1..0` para asignar) |
| **Abrir Interfaz Interactiva de Máquina** | **Clic Izquierdo** corto sobre cualquier máquina, Poste, Generador o **`EV-07`** |
| **Rearmar Disyuntor Eléctrico** | Tecla **`E`** (cuando hay sobrecarga) / **`K`**, o clic en el banner de alerta / botón `REARMAR DISYUNTOR [E]` |
| **Árbol Tecnológico Interactivo** | Tecla **`T`** (o Clic Izquierdo sobre `EV-07`, un Laboratorio `2×2` o el indicador `Tech [T]`) |
| **Configurar Receta / Filtro / Modo** | Botones del panel abierto con **Clic Izquierdo**, o tecla rápida **`F`** |
| **Recoger Productos / Bodega `EV-07`** | Tecla **`G`** cerca de `EV-07`/Silo/máquina (o botón `★ RECLAMAR BODEGA EV-07` en `[I]` / Inspector) |
| **Losa Rápida / Pipeta / Rotar / Demoler** | **`B`** Losa FICSIT · **`Q`** Cursor/Pipeta · **`R`** Rotar · **`X`** / Clic Derecho Demoler (reembolso `100 %`) |
| **Diagnóstico de Red `7×7` y Puertos** | `Tab` o toque limpio en `Alt` (o clic en el indicador superior `Red MW`) |
| **Cámara 3D, Ciclo Solar y Economía** | `WASD` mover · `Alt+Arrastre`/Rueda/`Z`/`E` orbitar · `P` Enfocar `EV-07` · `Inicio` Vista 47° · `L` Sol · `M` Sandbox/Mochila · `F5`/`F9` Guardar/Cargar |


## 12. v0.8 — Inventario visual y Fase 4A: Camiones de carga

### Experiencia de uso
- **`[I]` → Crear objetos:** nueve iconos SVG reconocibles, nombres cotidianos (*Mineral de Hierro, Placa de Hierro, Mineral de Cobre, Placa de Cobre, Cable, Engranaje, Chip, Carbón, Madera*) y una tarjeta = un clic. No hay fórmulas, selectores desplegables ni botones `+1/+5`.
- **Pasos previos automáticos:** al pedir un Chip, el motor prepara las placas, el cable y el engranaje que falten. Reserva recursos de forma transaccional en `HandCraftState.staging`; cada paso consume su tiempo real. Cancelar una tarea automática cancela las tareas automáticas pendientes y devuelve las existencias reservadas, incluidos los productos intermedios ya terminados. Las tareas antiguas prepagadas siguen siendo compatibles.
- **Arranque accesible:** botón destacado para recoger el kit inicial `EV-07` mientras quede carga. El inventario muestra un solo total por material (mochila, y almacenes si la red está desbloqueada), con avisos simples «Te falta: …».
- **`[I]` → Construir:** tarjetas de un clic; elegir una equipa el edificio y cierra la ventana. Las diez ranuras rápidas siguen siendo reasignables por teclado.

### Transporte autónomo
- **Estación de Camiones (`BuildKind::Depot`):** huella `2×2`; coste de **12 Placas de Hierro y 4 Engranajes**. Capacidad base: **80 materiales**. La estación incluye su camión automático, sin una compra separada.
- **Enlace sencillo:** colocar dos estaciones → seleccionar la de origen → **Enviar carga** → elegir destino. El origen pasa a enviar y el destino a recibir. **Recibir carga** desconecta la ruta saliente de esa estación.
- **Flota:** un `CargoTruck` por estación de envío enlazada. Carga de hasta **24 materiales**, espera breve para agrupar carga, viaja, descarga y vuelve. Si el destino está lleno, espera sin perder materiales.
- **Cintas y brazos:** ambos alimentan las estaciones; los brazos también extraen. Las estaciones receptoras expulsan hacia las dos cintas frontales. Los muelles buscan una plaza exterior libre para no ocupar esas cintas.
- **Rutas:** A* determinista de cuatro vecinos, coste menor en Losas FICSIT; **5.6 celdas/s** en tierra y **8.0** sobre losa. Evita edificios, cápsula y elementos naturales conocidos. La búsqueda está acotada a 50 000 expansiones y margen de 24 celdas alrededor de origen/destino. Si no encuentra paso, espera y reintenta: nunca teletransporta la carga. Recalcula si se bloquea el trayecto.
- **Representación:** dos nuevas mallas CAD (`DepotBase`, `TruckChassis`), cabina, caja abierta, seis ruedas con bujes animados, carga 3D visible, faros nocturnos, marcas de ruta al seleccionar/usar `Alt`, y estaciones/camiones en radar.
- **Alcance de esta entrega:** transporte entre dos estaciones. Ferrocarriles, señales, tráfico con colisiones entre vehículos, rutas de múltiples paradas y planos siguen pendientes.

### Persistencia y verificación
- **`.map v10`**, lector compatible con formatos anteriores: `DEPOT`, `TRUCK`, `CRAFT_STAGING`, `CRAFT_FLAGS`; enlaces por coordenadas, posición/estado/carga del camión y fabricación en curso. Al cargar se reconstruye el camino de los vehículos en marcha. Al quitar una estación o cambiar una ruta se rescata la carga.
- **60 mallas**, cabecera `SCENE3D` de **244 floats**, conteos desde **184**, primer mesh translúcido **57**. Las posiciones anteriores de telemetría se conservan.
- **36 pruebas Rust** (25 core + 11 render), sin advertencias. `node scripts/verify_v08.cjs` verifica el WASM real: creación desde mineral, guardado de reservas, selección por clic, enlace, entrega de 50 materiales y geometría. Verificación adicional en Chromium del HTML autónomo con WebGL2: inventario, 13 tarjetas de construcción y enlace de estaciones sin errores de JavaScript.

## 13. v0.9 — Pulido de HUD, maquinaria, investigación explícita y vetas finitas

Esta sección define el comportamiento vigente y sustituye cualquier mención anterior a investigación automática o vetas ilimitadas. No es una fase de contenido: se mantienen las cuatro tecnologías y la maquinaria de v0.8.

### Referencias y decisiones
Antes de implementar se consultaron las wikis oficiales de Factorio y Satisfactory. Las fuentes y las diferencias se registran en `design/UX_REFERENCES.md`. El agotamiento de minerales sólidos se inspira en Factorio; los nodos principales de Satisfactory son infinitos. La asignación **individual por laboratorio con progreso compartido** es una adaptación propia de Autofact a esta petición, no una regla atribuida a esos juegos.

### Investigación sin automatismos ocultos
- Un laboratorio recién construido y la cápsula de una partida nueva tienen **ningún proyecto**. Recibir Chips o abrir la ventana no selecciona una tecnología ni consume ciencia.
- Clic en laboratorio → ventana amplia de investigación, con iconos, cuatro tarjetas, requisitos, recompensas, progreso compartido y Chips en máquina/mochila. **Seleccionar tarjeta → confirmar «Investigar»**. Las tecnologías bloqueadas se pueden consultar, pero no iniciar.
- Cada laboratorio guarda `Lab.project: Option<TechId>`; la cápsula conserva su proyecto explícito independiente en `ResearchState.active_tech`. Dos laboratorios pueden contribuir al mismo proyecto o a dos ramas distintas disponibles.
- Cambiar/detener un proyecto conserva los puntos terminados; reinicia solamente el ciclo parcial de ese laboratorio. Al completarse una tecnología se libera la asignación de quienes la investigaban, sin gastar Chips adicionales y **sin elegir un proyecto siguiente**.
- Laboratorios: cargar/recoger Chips, detener proyecto, pausar/reanudar, rotar, construir otro y desmontar. Cápsula: investigación y recogida del kit de emergencia; no se desmonta ni tiene pausa individual de máquina.

### Ventanas de maquinaria y HUD web
- Las once clases restantes conservan sus funciones, ahora en una ventana modal coherente con el inventario. Identidad, ubicación, descripción de uso, estado textual además del LED, contenidos reales con iconos y acciones explícitas.
- Cintas, divisores, subterráneas, brazos, extractores, hornos, ensambladoras, generadores y estaciones tienen **pausa individual** y dirección donde corresponde. Almacenes y postes no muestran una pausa sin utilidad.
- Hornos: selección visual automático/hierro/cobre. Ensambladoras: Cable/Engranaje/Chip, ingredientes explicados en lenguaje cotidiano, mejora Mk.2 con su requisito. Brazos/divisores: diez opciones de filtro con nombre e icono. Subterráneas: entrada/salida y diagnóstico del enlace. Postes/generadores: red, combustible y rearme. Estaciones: envío/recepción y elección del destino existente.
- Depósito manual de materiales compatibles en hornos, ensambladoras, generadores, almacenes y estaciones; no se transfieren objetos incompatibles ni se excede la capacidad. La pausa detiene trabajo/transporte, pero no impide cargar manualmente o por puertos que aún tengan espacio.
- Recoger combustible devuelve tanto Madera como Carbón. Cambiar receta devuelve los ingredientes/productos anteriores, como en v0.8.
- HUD: recuento de extractores agotados, laboratorios sin proyecto y máquinas pausadas; la píldora científica reconoce laboratorios con asignación aunque EV-07 no tenga proyecto.
- `Esc` o clic en el fondo cierra. Movimiento, construcción y láser no atraviesan las ventanas. Navegación por Tab en modales, botones con foco visible y disposición desplazable para pantallas estrechas.
- El núcleo y el modelo del inspector nativo usan los proyectos locales; la presentación modal nueva corresponde al HTML/WebGL2. No se afirma una nueva interfaz nativa idéntica al DOM.

### Vetas finitas y exploración
- Hierro, Cobre y Carbón comparten por celda una reserva entre extracción manual y automática. **Una unidad entregada = una unidad descontada**. Un extractor sin salida libre no gasta mineral.
- Zona inicial, distancia Manhattan a `(10,10)` menor de 40: **480–600 unidades por celda**. Fuera de ella: `1200 + min(distancia,1000)×8 + variación(0–120)`. Estos valores son balance inicial, no una estimación de duración garantizada de toda la partida.
- Al agotarse una celda desaparece su mineral y se detiene el extractor. El inspector enseña unidades restantes/agotamiento; el texto bajo el cursor incluye reservas y la geometría mineral se reduce al consumirse.
- El resto del yacimiento puede seguir disponible: el agotamiento es **por celda**, no de todo el parche de golpe. Las estaciones y camiones existentes permiten aprovechar reservas más lejanas.
- El modo técnico sin vetas de `World::new()` mantiene la opción de mineros sintéticos para pruebas; no es el comportamiento del planeta jugable con `require_veins=true`.

### Guardado y compatibilidad
- **`.map v11`** añade `VEIN_STOCK x y cantidad`, `LAB_PROJECT x y tecnología` y `STANDBY x y`. Un stock 0 es una marca persistente de agotamiento: ni recargar ni generar el chunk repone el mineral.
- Guardados antiguos sin reservas reciben cantidades deterministas. Sus progresos, desbloqueos y existencias se conservan, pero la investigación se deja **sin asignación**, también en EV-07: el jugador debe elegir explícitamente al migrar. Los v11 conservan las asignaciones elegidas y las pausas.
- La clave de autoguardado web pasa a `autofact.map.v11` con lectura de la clave anterior; conviene exportar una copia del `.map` antes de migrar.

### Verificación de la entrega
- **44 pruebas Rust**: 32 core + 12 render; todas pasan sin advertencias. Ocho regresiones añadidas: proyectos explícitos/independientes, finalización sin gasto extra, agotamiento/bloqueo, regeneración/migración, depósitos/recogida, pausa y modelo contextual del inspector.
- `node scripts/verify_v09.cjs`: WASM real, selección por clic, asignación local, no auto-siguiente, inventario, pausa y agotamiento guardado. `verify_v08.cjs` sigue pasando, incluida entrega autónoma de 50 materiales.
- `scripts/verify_browser_v09.cjs`: Chromium, once ventanas de máquina + laboratorio + EV-07, confirmación y bloqueo científico, pausa/recogida, Escape, inventario y límites del modal móvil, sin errores JavaScript. Capturas WebGL2 revisadas; `SCREENSHOTS=0` omite draw calls tras los dos fotogramas iniciales para evitar bloqueos de SwiftShader en CI, no la simulación ni el HUD.
- HTML autónomo regenerado: `jugar_autofact.html`; no requiere servidor ni conexión para jugar descargado. Se mantienen 60 mallas y el formato previo de la escena 3D.


## 14. Escritorio nativo — paridad en curso, no certificada

Por decisión posterior a v0.9 se conserva Rust/OpenGL con las bibliotecas existentes, sin navegador embebido ni frameworks nuevos. La web queda como referencia inalterada para reconstruir el cliente nativo. Se comparten las 38 acciones de máquina y sus consultas, y se ha iniciado la reconstrucción de ventanas con assets derivados de la referencia.

**No se declara completada la paridad:** el gate estricto de investigación todavía encuentra discrepancias, faltan detalles del HUD/audio y la verificación interactiva de Windows/macOS. Hay 52 pruebas Rust y un replay de ocho guardados nativo/WASM iguales byte a byte; esto no sustituye la comparación visual. El render OpenGL/EGL y la selección de sombras 2048/4096 se probaron con Mesa llvmpipe.

El estado técnico vigente, comandos reproducibles, medidas de compilación y brechas están en `docs/architecture/NATIVE_DESKTOP.md`. La v0.10 de experiencia/progresión se pospone hasta cerrar esta prioridad; no se añaden contenidos nuevos durante la reconstrucción.
