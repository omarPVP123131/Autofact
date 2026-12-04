# Publicar Autofact en GitHub

## Qué está preparado

- Rama local `main` con importación inicial del estado actual; no es el historial perdido.
- Remoto objetivo: `git@github.com:omarPVP123131/Autofact.git`.
- No se han reconstruido ni inventado commits antiguos.
- Autor/committer configurados por solicitud del propietario: **Omar Palomares Velasco**,
  `119919033+omarPVP123131@users.noreply.github.com` (noreply basado en ID/login de GitHub).
  GitHub decide la asociación y muestra el avatar; no se incorpora una imagen artificial al commit.
- Licencia del código original: `MIT OR Apache-2.0`; avisos de terceros conservados.
- `.gitignore`, `.gitattributes`, README y herramientas de higiene.
- CI nativo Linux / Windows MSVC, PowerShell **5.1** y comparación de estados entre
  plataformas actuales. Sin dependencia de Drive, tokens o evidencias históricas.

## Primer commit y push

Crear en tu cuenta/organización un repositorio **vacío**, sin README, licencia ni
`.gitignore` generados por GitHub. Elegir allí si será privado o público.
En una terminal dentro de `autofact` (reemplazar los campos de ejemplo):

```sh
git config user.name "Omar Palomares Velasco"
git config user.email "119919033+omarPVP123131@users.noreply.github.com"
git add .
git diff --cached --stat
python scripts/check_repository.py
git commit -m "Import current Autofact sources; prepare dual licensing and native CI"
git remote add origin git@github.com:omarPVP123131/Autofact.git
git push -u origin main
```

En Linux puede ser necesario usar `python3`. El verificador requiere Python 3.11+.
Autenticarse mediante Git Credential Manager, SSH o el navegador de GitHub CLI.
**No pegar tokens en el chat, scripts, URL del remoto ni archivos del repo.**
Si ya existe `origin`, revisar `git remote -v` y utilizar `git remote set-url origin`
con la URL correcta, en lugar de repetir `remote add`. No usar force-push.

El conector GitHub no está soportado en esta sesión; la publicación se realiza mediante
Git/SSH cuando el propietario autorice la deploy key en GitHub. La clave privada se
guarda fuera del repositorio y nunca debe añadirse a Git, ZIP de fuentes o Drive.
El ZIP de preparación anterior era previo al primer commit y no incluía historia.
El estado autoritativo es ahora este checkout; los futuros respaldos de historia
deben ser bundles verificados, no aquel ZIP previo.
Si tu extractor omite archivos ocultos, ejecutar `git init -b main` antes de los pasos.

## Qué ejecuta CI

El workflow `git-history.yml` genera además un bundle con las referencias Git
descargadas (checkout sin shallow), lo restaura en un repositorio mirror temporal,
ejecuta `git fsck` y compara HEAD. Su artefacto dura hasta 90 días: descargarlo y
respaldarlo en Drive; **no hay subida automática a Drive ni copia permanente implícita**.
Este workflow también está pendiente de su primera ejecución remota.

Los trabajos Linux y Windows son independientes; el fallo Linux no impide
compilar/probar Windows. Al terminar ambos, un tercer trabajo compara sus replays:

- Higiene de publicación, recursos incluidos y metadatos de licencia.
- `cargo fmt --all -- --check`, `cargo test --workspace --locked` y build release.
- Linux: Mesa/Xvfb, ciclo de vida y piloto de codos con entrada del SO.
- Windows 2022: MSVC, Win32 HWND/WM_CLOSE/Alt+F4 y ciclo de vida CPU con
  PowerShell 5.1, datos aislados, handle de proceso cacheado y ExitCode estricto.
- Fixtures actuales generados desde `scripts/functional_cases.py`; compara 186
  estados funcionales y ocho checkpoints de traza. No depende del oráculo web antiguo.
- Artefactos de build/pruebas con retención de 14 días; no son una copia de seguridad permanente.

El CI está **configurado, no ejecutado en GitHub todavía**. Los runners alojados no
certifican tu GPU, OpenGL físico, DPI, rendimiento, paridad visual total ni el A/B r9.
La igualdad de dos plataformas tampoco demuestra ausencia de bugs compartidos.

## Validación local de esta preparación

- Formato Rust y build release Linux correctos.
- Suite Rust Linux: **272 aprobadas, 0 fallidas, 2 ignoradas** (opt-in).
- Replay Linux regenerado: 24 casos / 186 checkpoints; ocho trazas.
- Ciclo de vida Linux: seis casos, cinco ventanas OpenGL + una CPU, aprobado.
- Piloto de codos Linux: 35 comprobaciones, cuatro lanzamientos, aprobado.
- El primer intento del piloto histórico de ciclo de vida falló: sus coordenadas
  suponían un viewport de 1100×820 y el valor por defecto había cambiado. Se corrigió
  solo el harness para fijar su viewport contractual; la repetición pasó. No se
  alteró el juego ni se contabilizó el intento fallido como aprobado.
- No se ejecutó Windows nativo en esta preparación. Queda para la primera ejecución de Actions.

## Fuera del árbol público

Se apartaron 82 archivos originales generados/operativos (36.039.092 bytes): dumps
PPM, capturas, logs, recibos y mantenimiento interno anterior. Se conservaron fuera
del repo con inventario SHA-256, además de las evidencias de esta preparación.
Los fuentes, scripts históricos y recursos necesarios siguen en el árbol.
La limpieza no modifica partidas, jugabilidad, VSync ni el candidato r9.

## Respaldo real del nuevo Git

Después de crear el primer commit y tras cada bloque importante:

```sh
git bundle create ../autofact-history.bundle --all
git bundle verify ../autofact-history.bundle
```

Subir el bundle a almacenamiento externo y verificar su tamaño/checksum mediante
una lectura independiente antes de retirar copias locales. Para comprobar su
restauración en una carpeta nueva:

```sh
git clone ../autofact-history.bundle ../autofact-verificacion
git -C ../autofact-verificacion fsck --full
git -C ../autofact-verificacion log --oneline --all
```

Un ZIP sin `.git` no sustituye un bundle. El primer ZIP de preparación incluía `.git` sin commits. No debe confundirse
con el respaldo de los commits posteriores.
