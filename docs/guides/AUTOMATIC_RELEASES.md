# Releases automáticas de desarrollo

Cada push a `main` dispara el workflow **Native desktop**. Una release pública de
**prelanzamiento**, `dev-<SHA completo>`, solo se publica si aprueban Linux, Windows,
macOS Intel y Apple Silicon, paridad Linux/Windows y empaquetado. Los pushes nuevos
pueden cancelar el workflow anterior; una actualización fallida/cancelada no publica
binarios como válidos. No se publican PR ni ramas ajenas. `workflow_dispatch` valida
pero no publica. No cambia el canal estable ni promociona r9.

Cada release contiene cuatro paquetes con el SHA en el nombre, `SHA256SUMS` y un
manifiesto de plataforma/commit. La publicación se prepara como borrador; se vuelven
a descargar todos los assets y se verifican hashes antes de hacerla visible.
Reejecutar no reemplaza silenciosamente una release ya publicada. Los permisos de
escritura pertenecen solo al job de publicación; los builds no reciben credenciales
personales ni requieren PAT. El token efímero de Actions debe tener permiso de
crear releases en la configuración del repositorio/organización.

## Descarga y ejecución

- **Windows x86_64:** extraer ZIP y ejecutar `Autofact/autofact.exe`. Binario MSVC
  sin firma de editor: SmartScreen puede advertir. No hay instalador ni actualización
  del juego en segundo plano.
- **Linux x86_64:** extraer `tar.gz` y ejecutar `./Autofact/autofact`. Compilado en
  Ubuntu 22.04: requiere sistema compatible con glibc 2.35+, X11/Wayland, OpenGL
  compatible y ALSA para audio. No se promete un AppImage universal. `--cpu` permite
  diagnóstico si no hay contexto GL; no certifica rendimiento.
- **macOS Apple Silicon / Intel:** elegir la arquitectura correspondiente, extraer
  ZIP y abrir `Autofact/Autofact.app`. La app tiene firma **ad-hoc**, no Developer ID
  ni notarización de Apple: Gatekeeper puede bloquearla. No desactives globalmente
  las protecciones del sistema; revisa el origen y las opciones de apertura permitidas
  por macOS. Se necesita una sesión gráfica y OpenGL 3.3 compatible (Apple usa CGL).
  No es un binario universal. Los runners prueban contratos y comandos sin ventana;
  esto no certifica interacción gráfica, audio ni GPU de un Mac físico.

`BUILD.json` dentro de cada paquete identifica el commit y hash del ejecutable.
Los datos locales se mantienen fuera del directorio del programa. No se incluyen
partidas, claves, logs personales ni configuración de Git. Las licencias y la guía
LAN acompañan los binarios. Comprueba los hashes descargados contra `SHA256SUMS`.

Las firmas de editor y notarización requerirían certificados/cuenta de Apple y
secretos autorizados: no se inventan ni se incluyen claves privadas en el repo.
