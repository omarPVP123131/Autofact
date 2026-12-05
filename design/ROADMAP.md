# Roadmap Técnico — Autofact v0.9 (MVP → Planeta Abierto Completo)

> **Nombre:** **Autofact**  
> **Identidad:** **50 % *Satisfactory*** (arquitectura industrial 3D hard-surface, puertos directos, hitos físicos en `EV-07`) + **50 % *Factorio*** (logística híbrida con brazos/subterráneos, mundo abierto procedural por semilla, laboratorios automatizados con proyecto explícito y noche profunda).  
> **Diferenciador de medio/largo plazo:** **Red logística inter-cuencas estilo *OpenTTD*** (vehículos y trenes con rutas y señalización) sobre simulación determinista en Rust.

## Prioridad vigente — Escritorio nativo fiel a la web (EN CURSO)
- [x] Conservar Rust, minifb/glutin/glow y núcleo sin dependencias; ningún navegador embebido ni nueva dependencia de ejecución.
- [x] Compartir comandos y consultas de máquinas entre FFI web y cliente nativo.
- [x] Primeras ventanas nativas de inventario, catálogo, investigación y maquinaria, con iconos procedentes de la referencia.
- [x] 52 pruebas Rust; replay nativo/WASM de ocho guardados idénticos byte a byte; OpenGL/EGL real y sombras opcionales 4096.
- [x] Herramientas de captura de referencia y gate de píxeles estricto, actualmente **fallido**, no relajado para declarar éxito.
- [x] Diagnóstico térmico: carbón/madera/brasa, espera de demanda, pausa y disyuntor; alertas e inspector nativos sin cambiar reglas. Alcance y pruebas: `docs/architecture/THERMAL_DIAGNOSIS.md`.
- [ ] Igualdad visual y de todos los estados/interacciones de HUD, ventanas, radar y menús.
- [x] Primera corrección de frontera de entrada nativa: atajos tras paneles, captura de gestos y hit-test durante resize; véase `docs/architecture/NATIVE_INPUT_BOUNDARY.md`. No cierra la auditoría general de cámara/atajos.
- [ ] Audio, diagnósticos de archivos y auditoría de cámara/redimensionado/atajos.
- [ ] Ejecutar y probar interactivamente Windows, Linux y macOS; workflow preparado, no equivale a plataformas certificadas.
- [ ] Empaquetado de distribución y rendimiento en hardware real.

**No completado.** Véase `docs/architecture/NATIVE_DESKTOP.md`. Esta prioridad va antes de v0.10 y antes de trenes/planos.

────────────────────────────────────────────────────────
## Principios Innegociables de Ingeniería
────────────────────────────────────────────────────────
- **Núcleo puro (`autofact-core`) SIN dependencias externas**, timestep fijo determinista (`20 TPS`) desacoplado al 100 % del render.
- **Paridad 1:1 Escritorio (`OpenGL 3.3 Core`) y Web (`WebGL2 + WASM`)** compartiendo la misma `MeshLibrary` procedural en Rust y los mismos shaders `.glsl`.
- **Escalabilidad desde la base (Cero Deuda Técnica):** diseño orientado a datos (*SoA / Chunks `32×32`*), *frustum culling* espacial y guardado incremental por deltas para soportar planetas abiertos por semilla a `60 FPS`.
- **Ergonomía primero:** *Clic Izquierdo* universal para abrir y configurar cualquier máquina en vivo, *Pipeta `Q`*, *Smart Belt Overwrite* y reembolso íntegro al rediseñar.

────────────────────────────────────────────────────────
## Fase 0 & Fase 1 — Cimientos + MVP Metalúrgico 3D ✓ (COMPLETADAS)
────────────────────────────────────────────────────────
- [x] Workspace modular en Rust: `autofact-core`, `autofact-assets`, `autofact-render`, `autofact-game` y `autofact-web`.
- [x] ECS generacional determinista (`EntityAllocator` + `ComponentStore<T>`), huellas multi-celda (`Footprint`), `belt_system` *downstream-first* inmune al orden de construcción y persistencia retrocompatible.
- [x] Cadena base completa: `Veta Fe -> Minero -> Cinta -> Fundición 2×2 -> Splitter -> Silo`, economía dual (`Sandbox` / `Costos`) y meta de `30 placas/min` vinculada a la cápsula estrellada **`EV-07`**.
- [x] **Fase 1.5 (Pulido de Tacto y Atmósfera 3D):**
  - [x] Motor 3D Hard-Surface (`MeshLibrary` + PBR lineal + sombras solares `2048×2048` PCF + partículas 3D).
  - [x] Pipeta contextual (`Q` / clic central), *Smart Belt Overwrite* con chispas de soldadura y sintetizador de audio industrial.
  - [x] Ciclo solar dinámico continuo (`L` para alternar Auto / Día / Noche), linterna cónica del ingeniero y geología exterior continua sin costuras.

────────────────────────────────────────────────────────
## Fase 2 — Logística Híbrida, Ensamblaje e Investigación
────────────────────────────────────────────────────────
*(Dividida estratégicamente en **2A** y **2B** para pulir la logística y la UI antes de multiplicar recetas).*

### Fase 2A — Logística Híbrida 3D + Interfaz Interactiva por Clic Izquierdo ✓ (HECHO)
- [x] **Cinta Subterránea (`UndergroundBelt`, `1×1`):** entrada/salida con alcance máximo de `5` celdas (`4` celdas subterráneas libres), auto-emparejamiento inteligente al colocar aguas abajo, capota blindada 3D y visualización de tramo subterráneo.
- [x] **Brazo Insertador Articulado 3D (`Inserter`, `1×1`):** pedestal octogonal + brazo mecánico con contrapeso y pinza animada `180°`, extracción desde cintas/Silos/Fundiciones, carga lateral a Fundiciones/cintas/Silos y **Filtro Selectivo de Ítem**.
- [x] **Splitter con Filtro Selectivo (`Splitter.filter_left`):** desvío estricto del ítem filtrado por la salida izquierda y balanceo *round-robin* del resto del flujo para separar líneas mixtas.
- [x] **Interfaz Interactiva de Maquinaria por Clic Izquierdo:** hacer clic izquierdo sobre cualquier máquina abre su panel de control en vivo (incluso con herramienta de construcción seleccionada), con selectores clicables de filtro (`Todo` / `Mena Fe` / `Placa Fe`), modo subterráneo (`Entrada` / `Salida`), rotación en sitio, clonado y demolición + atajo `F` y persistencia `.map` **v4**.

### Fase 2B — Cobre, Ensambladora Multi-Receta y Núcleo de Investigación
*(Acordada en 2 entregas pulidas: **2B.1** Cobre + Ensambladora CNC + Mochila -> **2B.2** Investigación en `EV-07`, Árbol Tecnológico y Laboratorios `2×2`).*

#### Fase 2B.1 — Metalurgia del Cobre, Ensambladora CNC Mk.1 (`2×2`) y Mochila Progresiva ✓ (HECHO)
- [x] **Metalurgia del Cobre + Fundición Auto/Bloqueable:** vetas cristalinas 3D de Malaquita/Azurita (`CopperVein`), fundición `Mena Cu -> Placa Cu` en la misma Fundición `2×2` con modo `Auto` (detecta según mineral entrante cuando está vacía) o bloqueo explícito `Solo Fe` / `Solo Cu` en la Interfaz de Clic Izquierdo.
- [x] **Catálogo de Recetas Data-Driven (`RECIPES`) + 7 Ítems 3D:** `Mena Fe`, `Placa Fe`, `Mena Cu`, `Placa Cu`, `Bobina de Cobre` (`1 Placa Cu -> 2 Bobinas`), `Engranaje de Hierro` (`2 Placas Fe -> 1 Engranaje`) y `Módulo de Telemetría Mk.1` (`1 Engranaje + 2 Bobinas -> 1 Módulo`), cada uno con su malla 3D CAD dedicada sobre cintas, túneles y pinzas robóticas.
- [x] **Ensambladora CNC Escalable (`Mk.1 = 2×2`, arquitectura preparada para `Mk.2 = 3×3` y `Mk.3 = 4×4`):** admisión multi-ingrediente por puertos traseros directos y Brazos Insertadores 3D, cabezal de soldadura CNC X-Y animado con chispas eléctricas cian, selector de receta por Clic Izquierdo (`[F]`) y costo dual (`10 Placas Fe + 6 Placas Cu`).
- [x] **Economía Progresiva con Mochila (`[G]`) -> Red de Almacenes:** al activar Costos (`M`), las construcciones consumen desde la **Mochila del Pionero** (`backpack`); el jugador recoge materiales de Silos o máquinas con **`[G]`** o el botón `RECOGER A MOCHILA [G]` del inspector, dejando preparada la bandera `logistic_network_unlocked` para que una tecnología en **Fase 2B.2** conecte automáticamente la Red Global de Silos. Persistencia `.map` **v5** retrocompatible.

#### Fase 2B.2 — Investigación en `EV-07`, Árbol Tecnológico y Laboratorios `2×2` ✓ (HECHO)
- [x] **Investigación Etapa 1 en `EV-07` (`PodDockBay`):** bahía física de acoplamiento al Este de **`EV-07`** (`x=0, y=8..=11`) que absorbe `Módulos de Telemetría Mk.1` directamente por cintas o Brazos Insertadores 3D (`40 Mod/min`), más carga manual desde la Mochila.
- [x] **Árbol Tecnológico Interactivo (`[T]` + Clic Izquierdo):** desbloqueo progresivo de **(1) Laboratorios Modulares `2×2`** (`8 Mod`), **(2) Red Logística de Silos** (`15 Mod`, `logistic_network_unlocked = true`), **(3) Ensamblaje Pesado Mk.2 (`3×3 · 1.5×`)** (`25 Mod`, ampliación en el sitio) y **(4) Transpondedor Orbital `EV-07`** (`40 Mod`, haz de enlace orbital al cielo).
- [x] **Laboratorios Modulares `2×2` (`BuildKind::Lab`):** cámara octogonal aeroespacial con núcleo giroscópico luminoso (`60 Mod/min`), alimentación en paralelo y encadenado de módulos de laboratorio a laboratorio mediante Brazos Insertadores 3D (*daisy-chaining* estilo *Factorio*). Persistencia `.map` **v6** sin pérdida.

────────────────────────────────────────────────────────
## Fase 3 — Planeta Abierto por Semilla (`Chunks 32×32`) + Red Eléctrica 3D
────────────────────────────────────────────────────────
*(Dividida estratégicamente en **3A** y **3B** para consolidar primero el mundo abierto, Carbón y rendimiento por chunks, y levantar encima la red eléctrica 3D).*

### Fase 3A — Planeta Abierto Procedural `32×32` por Semilla + Carbón + Losas FICSIT ✓ (HECHO)
- [x] **Particionado del Mundo en Chunks `32×32` (`planet.rs` + `Seed u64`):**
  - [x] Generación procedural determinista de 3 biomas geológicos (*Estepa Basáltica*, *Meseta Ocre*, *Cuenca Carbonífera*), afloramientos rocosos y vetas de **Hierro**, **Cobre** y **Carbón Antracita (`ItemType::Coal`)** a medida que el ingeniero o la cámara exploran en cualquier dirección sin muros invisibles.
  - [x] Selector de **Semilla Planetaria** (`[N]` aleatoria o semilla alfanumérica/hexadecimal personalizada desde el HUD).
  - [x] **Construcción libre sobre terreno natural + Losas Industriales FICSIT opcionales (`[B]`, `1 Placa Fe`):** pavimentado estético estilo *Satisfactory* que otorga **`+35 %` de velocidad de marcha** al ingeniero (puede colocarse incluso bajo cintas o máquinas existentes y retirarse con Clic Derecho con reembolso íntegro).
  - [x] **Frustum Culling 3D (`aabb_in_frustum`) + Radar Planetario Exploratorio (`64×44` a paso `2`, `128×88` celdas):** descarte en `O(1)` de chunks `32×32` y entidades fuera del frustum solar/cámara, más radar dinámico con niebla de guerra, fronteras de chunk, clic para desplazar cámara y brújula de retorno a **`EV-07`**.
  - [x] **Persistencia incremental por *delta-chunks* en formato `.map` v7** (retrocompatible con v1–v6).

### Fase 3B — Red Eléctrica Industrial 3D ✓ (HECHO)
- [x] **Micro-Reactor de Emergencia en `EV-07` (`15.0 MW`):** arranque eléctrico limpio para las primeras máquinas en la Zona Cero (`16×16` alrededor de `EV-07`) y mástil superior de alta tensión conectado al tendido de postes.
- [x] **Postes de Distribución Eléctrica 3D (`[0]`, `1×1`, `2 Fe + 2 Cu`) + Catenarias Colgantes:** tendido automático por componentes conexas (`Union-Find` determinista) con **cables parabólicos 3D instanciados (`MeshId::PowerCable`)** hasta `10` celdas, previsualización en vivo de cables y zonas **`7×7`** al construir o activar `Alt`/`Tab`, y diagnóstico eléctrico por Clic Izquierdo.
- [x] **Generadores Térmicos de Carbón (`[V]`, `2×2`, `12 Fe + 6 Cu`, `+15.0 MW`):** admisión omnidireccional de **Carbón Antracita** por cintas, Brazos Insertadores 3D o carga desde Mochila, consumo proporcional bajo carga (`4.0 s/carbón = 15/min`), doble chimenea con humo/pavesas 3D y rueda volante lateral giratoria (`MeshId::CoalGenRotor`).
- [x] **Disyuntor por Red estilo *Satisfactory* (`FuseTripped` + `[E]`):** cuando el consumo activo supera la capacidad (`MW`) de una red, salta el disyuntor con efecto sonoro de caída de turbina, balizas rojas 3D y banner interactivo; las cintas mecánicas (`0 MW`) continúan operando para permitir cebar calderas y rearmar con **`[E]`**. Persistencia `.map` **v8** retrocompatible con v1–v7.

### Fase 3.5 — Ecosistema Xeno-Industrial, Láser Extractor 3D, Taller Manual `[I]` y HUD Descongestionado ✓ (HECHO)
- [x] **Ecosistema Planetario Vivo por Bioma (`PropKind` + `SurfaceProp` + `cleared_props`):**
  - [x] Generación determinista por semilla de bosques de **Xeno-Árboles Bioluminiscentes** (`+4 Xeno-Madera`, balanceo orgánico al viento y luminiscencia turquesa/coral), **Matorrales Alienígenas** (`+2 Xeno-Madera`), **Peñascos Polimetálicos** (`+3 Mena Fe, +2 Mena Cu, +2 Carbón`, bloquean construcción hasta despejarse) y **Restos Orbitales `EV`** con baliza ámbar parpadeante y columnas de humo 3D (`+Placas, +Engranajes, +Bobinas y +Módulo`).
  - [x] Auto-despeje ergonómico: construir máquinas o pavimentar Losas FICSIT sobre vegetación ligera la tala al instante y abona su madera en la Mochila.
- [x] **Arranque Híbrido *Satisfactory × Factorio* + Combustión de Biomasa (`ItemType::Wood`):**
  - [x] **Bodega de Emergencia en `EV-07` (`pod_cargo`, `48` suministros):** kit de aterrizaje reclamable desde `EV-07`, con `[G]` o desde `[I]` para evitar grindeo tedioso al iniciar un planeta nuevo.
  - [x] **Láser Extractor 3D del Pionero (`[Q]+Clic` o `[V]`/`[Z]`):** haz de plasma 3D (`MeshId::LaserBeam`) desde el brazo derecho articulado del ingeniero hasta el objetivo (`<= 11.5` celdas) con luz puntual cian, chispas de corte y popups flotantes `+Recurso` proyectados de 3D a pantalla.
  - [x] **Taller Portátil en Cola (`HandCraftState`, `6` recetas):** fundición manual de emergencia (`Fe`/`Cu`), carbonización de biomasa (`2 Xeno-Madera -> 1 Carbón`), bobinado, forja de engranajes y ensamblaje de módulos con cola cancelable (`100 %` reembolso); además, `Xeno-Madera` alimenta **Generadores Térmicos** (`2.0 s/ud`) y permite construir **Postes Eléctricos** tempranos (`2 Madera + 2 Bobina Cu`).
- [x] **HUD Descongestionado + Terminal Unificada `[I]` + Barra Rápida Reasignable (`1..9, 0`):**
  - [x] Barra superior limpia con mini-barras de carga eléctrica (`MW`) y progreso tecnológico, ventana unificada **`[I]`** (*Mochila 3×3 + Taller Portátil + Catálogo Categorizado de 12 Edificios*) y **10 ranuras rápidas `1..0` reasignables** con persistencia en `localStorage`. Formato `.map` **v9** retrocompatible con v1–v8.

────────────────────────────────────────────────────────
## Fase 4 — Logística Inter-Cuencas (Diferenciador OpenTTD) y Planos
────────────────────────────────────────────────────────
### Fase 4A — Camiones y Rutas de Carga + UX de un clic ✓ (HECHO)
- [x] Inventario `[I]` visual: iconos SVG grandes, nombres cotidianos, un total por material y kit inicial destacado.
- [x] Creación de un clic con pasos previos automáticos, reservas transaccionales, tiempos reales y cancelación con devolución de recursos.
- [x] Construcción de un clic, sin desplegables ni fórmulas en inventario.
- [x] Estación `2×2` (12 Placas de Hierro + 4 Engranajes, capacidad 80); envío/recepción y destino por botones simples.
- [x] Un camión 6×6 automático por estación enlazada; capacidad 24, carga/descarga por cintas y brazos.
- [x] A* determinista acotado: obstáculos, preferencia por losas, 5.6 celdas/s en tierra y 8.0 en carretera; reintento sin teletransporte cuando no hay paso.
- [x] Estación y camión CAD 3D, carga visible, ruedas, faros nocturnos, rutas con `Alt`/selección y radar.
- [x] `.map v10`: estaciones, enlaces, flota/carga y tareas automáticas; compatibilidad previa y rescate de carga al demoler/reconfigurar.
- [x] 36 pruebas Rust sin advertencias, verificación WASM con `node scripts/verify_v08.cjs` y recorrido de interfaz en Chromium/WebGL2.

### Pulido v0.9 — Maquinaria existente, HUD y exploración ✓ (HECHO)
- [x] Investigación previa de Factorio/Satisfactory, diferencias y adaptación documentadas en `design/UX_REFERENCES.md`.
- [x] Ventanas web coherentes para todas las clases de máquina existentes; iconos, estados explicados, orientación, filtros, recetas, materiales compatibles y pausa donde tiene sentido.
- [x] Laboratorio como inventario de investigaciones: tarjetas/requisitos/recompensas, selección y confirmación, progreso compartido y Chips visibles.
- [x] Proyecto explícito **por laboratorio**, cápsula inicialmente sin proyecto, conservación de progreso y **ningún auto-siguiente**. Migración de partidas antiguas sin asignaciones implícitas.
- [x] Hierro/Cobre/Carbón finitos por celda: reserva común láser/extractor, sin consumo si la salida está bloqueada, agotamiento legible y reservas remotas más ricas.
- [x] `.map v11`: reservas/tombstones, proyectos locales y standby; guardado anterior compatible. No reaparece mineral agotado al cargar/regenerar.
- [x] HUD de incidencias; recoger combustible mixto, ingredientes compatibles y controles que no actúan a través de un modal.
- [x] **44 pruebas Rust** (32 core + 12 render), verificadores WASM v0.8/v0.9 y recorrido Chromium de 11 máquinas + laboratorio + EV-07 y modal móvil, sin errores JS.
- [x] HTML autónomo reconstruido; GDD actualizado. No se añaden tecnologías, trenes, planos ni materiales en esta entrega.

### Fase 4B — Expansión de la logística (SIGUIENTE)
- [ ] **Trenes Industriales:** vías, estaciones ferroviarias, programación de rutas y señalización determinista.
- [ ] Tráfico avanzado de camiones con colisiones/señales, rutas de varias paradas y búsquedas jerárquicas para redes muy grandes.
- [ ] **Planos (*Blueprints*):** copiar, rotar, guardar y estampar bloques modulares completos de fundición y ensamblaje.
- [ ] **Contacto con Cápsulas Aliadas (`EV-03`, `EV-11`):** expediciones logísticas de larga distancia en el planeta abierto.

────────────────────────────────────────────────────────
## Fase 5 — Fluidos, Procesamiento Avanzado y Defensa Opcional
────────────────────────────────────────────────────────
- [ ] Red de tuberías con presión simplificada determinista, bombas, tanques y refinerías químicas.
- [ ] Cintas rápidas Mk.2/Mk.3, Brazos de Alta Capacidad (*Stack Inserters*) y Acero / Circuitos Avanzados.
- [ ] Amenazas ambientales / defensa perimetral configurable por semilla (modo Pacífico Industrial vs. Supervivencia Activa).

────────────────────────────────────────────────────────
## Fase 6 & 7 — Multijugador Determinista, Modding y Lanzamiento
────────────────────────────────────────────────────────
- [ ] Multijugador cooperativo *lockstep / rollback* aprovechando el determinismo estricto de `autofact-core`.
- [ ] API de Modding sobre el registro data-driven de recetas, ítems y mallas.
- [ ] Empaquetado nativo multiplataforma (Linux / Windows / macOS) + suite de benchmarks de megafábrica (`100k` ítems activos).
