> **Entrega actual: alpha.4 — HUD y orientación.** Consulta [docs/history/alpha/LEEME_HUD_ALPHA4.md](../alpha/LEEME_HUD_ALPHA4.md). Este documento conserva el estado de la entrega alpha.3; sus conteos no son los de alpha.4.

# Autofact · Windows x64 · alfa nativa 0.9-alpha.3

## Estado: primera entrega Windows, paridad total en construcción

Esta entrega contiene un **ejecutable Windows PE x64 real**, compilado desde el mismo juego Rust y el mismo renderer OpenGL, no una página web empaquetada. El objetivo es llevar a Windows la lógica, contenido, controles e interfaz del juego completo.

**Todavía no se certifica paridad total ni Windows 10/11 real.** Las pruebas ejecutadas aquí usan Wine 10 sobre Linux/X11 virtual y Mesa por software. Se ha preparado un job MSVC en Windows 2022 y una prueba de ventana Win32 para ejecutarlos en un host Windows; ese job remoto **no se ha ejecutado desde esta sesión**. Wine no sustituye una prueba del sistema operativo, sus drivers, DPI y escritorio reales.

## Ejecutar

1. Extrae todo el ZIP en una carpeta.
2. Abre **`Autofact.exe`**.
3. Elige **Continuar**, **Nueva partida** o **Fábrica de prueba**.

El ejecutable usa el subsistema GUI: no abre una consola adicional al hacer doble clic. Los errores fatales del arranque gráfico se muestran en un mensaje nativo. Texturas, fuentes y shaders del juego van embebidos; no se necesita navegador, servidor, Wine ni compilador en un Windows real.

**Objetivo de plataforma:** Windows 10/11 x64 con controlador que admita OpenGL 3.3. No hay prueba de esos sistemas ni requisitos de rendimiento certificados todavía. Se compila con el target GNU; la dependencia PE se limita a DLL del sistema de Windows, incluida OpenGL. No se incluyen DLL ajenas descargadas ni runtimes de Wine. El respaldo **`Iniciar-CPU.cmd`** abre el diagnóstico 2D, que no es visualmente equivalente al 3D.

Es una alfa portable **sin firma digital ni instalador**. Verifica `SHA256SUMS.txt` y el origen del ZIP; no se recomienda desactivar antivirus ni políticas de seguridad. No hay descarga automática ni actualización en segundo plano.

## Controles y partidas

- **F5:** guardar. **F9:** cargar.
- **I:** inventario. **T:** investigación. **V:** láser.
- **Esc:** cerrar interfaz / cancelar salida.
- **Tab / Enter:** navegar y confirmar en las pantallas de inicio y salida.
- **X de la ventana / Alt+F4 / Sistema → Salir:** solicitan salir, sin destruir la ventana antes de la decisión.

Si hay cambios del mundo serializado, aparecen **Guardar y salir / Salir sin guardar / Cancelar**. Si falla el guardado, se conserva la sesión y el error se muestra en el diálogo. Mientras decides, la simulación se detiene. Enter sin selección explícita cancela la salida: no descarta por defecto.

Nueva partida desde el inicio no cambia el archivo anterior hasta que guardes. No hay autoguardado. Cámara y posición del jugador no se serializan. Los reinicios Nueva partida / Restaurar demo del menú durante una sesión todavía no tienen confirmación de reemplazo en memoria: guarda antes de utilizarlos.

### Ubicación estable

Por defecto:

```text
%LOCALAPPDATA%\Autofact\autofact.map
%LOCALAPPDATA%\Autofact\autofact-ui.cfg
```

Se utiliza `%APPDATA%\Autofact` como alternativa si no existe una ruta LOCALAPPDATA absoluta válida. El ejecutable no depende de su carpeta de lanzamiento y no guarda junto al ZIP. Puedes elegir una ubicación portable absoluta antes de abrirlo:

```powershell
$env:AUTOFACT_DATA_DIR = 'D:\Mis partidas\Autofact'
Start-Process .\Autofact.exe
```

Para consultar rutas o importar una partida, la aplicación GUI conserva sus diagnósticos por salida redirigida. Ejemplo en PowerShell, desde la carpeta extraída:

```powershell
$p = Start-Process .\Autofact.exe -ArgumentList '--paths' -Wait -PassThru `
  -RedirectStandardOutput .\rutas.txt -RedirectStandardError .\errores.txt
Get-Content .\rutas.txt
Get-Content .\errores.txt
```

Importación explícita de una partida anterior:

```powershell
$p = Start-Process .\Autofact.exe `
  -ArgumentList '--import-legacy "C:\Mis archivos\autofact.map"' `
  -Wait -PassThru -RedirectStandardOutput .\importacion.txt `
  -RedirectStandardError .\errores.txt
$p.ExitCode
Get-Content .\importacion.txt
Get-Content .\errores.txt
```

La importación conserva el original, valida antes de publicar y se niega a reemplazar un destino existente. Si ya hay una partida, conserva una copia segura y decide cuál utilizar, o selecciona otra carpeta con AUTOFACT_DATA_DIR. Después abre el juego y elige Continuar. Las preferencias antiguas no se migran automáticamente.

El guardado conserva temporal+sync+rename e integridad de longitud/CRC32/cierre. CRC32 detecta errores accidentales, no autentica archivos ni garantiza detectar cualquier daño. Los mapas antiguos sin marcas admiten registros completos parciales; no se puede probar su integridad. No hay copia rotatoria, recuperación automática ni garantía frente a cortes eléctricos. La publicación crear-sin-reemplazar de una importación requiere enlaces duros en su sistema de archivos; falla de forma segura si no se admiten. NTFS real y carpetas de red todavía requieren pruebas.

## Correcciones Windows de esta fase

1. **HWND:** se eliminó una desreferencia inválida de un identificador opaco que hacía caer el arranque gráfico.
2. **HINSTANCE:** la creación de la ventana ahora recibe el módulo correcto, requerido por WGL. Se eliminó también la desreferencia inválida de ese identificador.
3. **WM_CLOSE:** deja de llegar a DefWindowProc antes de la confirmación, evitando que Windows destruya la ventana mientras la aplicación ofrece Cancelar.
4. **Alt+F4:** se notifica como petición de cierre y pasa por la misma confirmación.
5. **Rutas y pruebas:** se separaron los ensayos específicos Unix y se añadieron seis pruebas de rutas Windows, incluidas unidades, UNC, nombres con espacios y Unicode.

Los cambios a minifb se conservan en `vendor/minifb` con sus licencias y explicación. La sonda `windows_window_probe` comprueba los valores opacos frente a Win32, exige HINSTANCE no nulo y verifica WM_CLOSE y Alt+F4 repetibles sin destruir HWND.

## Qué está verificado aquí

| Área | Evidencia ejecutada | Límite |
|---|---|---|
| Ejecutable Windows x64 | PE GUI compilado y lanzado | Cross-compilado GNU; no MSVC ejecutado aquí |
| Pruebas Rust del binario Windows | **112 aprobadas: 32 core + 78 render + 2 CLI** | Ejecutadas bajo Wine |
| Regresión Linux | **109 pruebas Rust + 6 procesos de ventana aprobados** | OpenGL/Mesa y CPU en X11 virtual, no GPU física |
| Inicio, guardado, cancelación, errores y cierre | **6 procesos Windows: 5 OpenGL 3.3 + 1 CPU** | Ventanas del PE bajo Wine/Mesa; no GPU física |
| Lógica y controles del harness | **24 escenarios, 186 estados/observaciones iguales a Linux** | 180 acciones ejercitadas y 6 controles ausentes no ejercitados; sin ventana OS en este harness |
| Traza de simulación | **8/8 checkpoints idénticos Windows/Linux** | Traza acotada, no prueba de todo el juego |
| Referencia web conservada | **186 mapas/observaciones coinciden con la evidencia histórica** | No se volvió a ejecutar el navegador; referencia HTML sin modificar |
| HWND, HINSTANCE y cierre Win32 | Sonda ejecutada y aprobada | Bajo Wine; debe repetirse en Windows real |

Los conteos entre plataformas difieren por pruebas condicionadas: Windows añade seis ensayos de rutas y no compila dos pruebas Unix ni una prueba EGL exclusiva de Unix. No se desactivaron pruebas generales del juego para ocultar fallos. El primer intento Windows dejó dos pruebas Unix mal planteadas en rojo; se conservaron los logs y se corrigió su alcance por plataforma.

La matriz detallada y los hashes viven en `pruebas-windows/`. El ZIP incluye `ESTADO.json` con la evidencia resumida. **No se convierten estos conteos en un porcentaje de funcionalidad ni en una declaración de paridad total.**

## Falta para la paridad total en Windows

- Ejecutar y revisar la batería en **Windows 10/11 real**, además de MSVC/Windows 2022 en CI.
- Recorrido de inventario, crafteo, construcción, máquinas e investigación mediante controles OS en Windows real; el harness lógico ya cubre parte, no reemplaza ese recorrido.
- Comparación visual del renderer Windows, hardware/drivers NVIDIA/AMD/Intel y rendimiento sostenido. No se aprueba el antiguo gate estricto HTML.
- Resoluciones pequeñas, maximizar/restaurar, DPI 100/125/150/200 %, varios monitores, foco, distribución española del teclado y accesibilidad.
- Partidas largas, migración de versiones, permisos/archivos bloqueados/OneDrive/redes, copia de seguridad y recuperación.
- Audio y el resto de controles/contenido no cubiertos por los escenarios actuales.
- Firma, icono/metadata de distribución, instalador y actualización cuando el producto sea estable.

## Compilar y reproducir

En un Windows con Rust/MSVC y herramientas de Visual Studio:

```powershell
cargo test --workspace --locked
cargo run -p autofact-render --example windows_window_probe --locked
cargo build --release -p autofact-game --locked
.\scripts\test_windows_native.ps1 -Executable target/release/autofact.exe
```

La prueba PowerShell está preparada para un host Windows y usa solo carpetas temporales; **aún no fue ejecutada aquí**. Su recorrido gráfico es CPU de diagnóstico, no certificación OpenGL/DPI. El job Windows del workflow también compara el replay con el artefacto de referencia generado por Linux. Un workflow configurado no equivale a una ejecución remota aprobada.

Cross-build y verificación bajo compatibilidad, como en esta entrega:

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release -p autofact-game --target x86_64-pc-windows-gnu --locked
# Requiere MinGW y, para ejecutar las pruebas, Wine 64 bits y pantalla X11 aislada.
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=/usr/lib/wine/wine64 \
  cargo test --workspace --target x86_64-pc-windows-gnu --locked
```

No es necesario instalar Wine para utilizar el juego en Windows. Los scripts de entrada y la matriz de paridad permiten ampliar la cobertura sin reescribir la lógica del juego ni alterar la web para hacer coincidir resultados.
