# Mantenimiento del repositorio

El árbol de Git contiene fuentes, scripts, documentación y recursos de compilación.
Las evidencias, recibos operativos y volcados GPU se conservan fuera del árbol;
no son prerrequisitos para compilar ni ejecutar la batería básica de CI.
Los scripts históricos de informes o comparación contra entregas antiguas pueden
requerir restaurar sus evidencias desde los respaldos originales.

- No borrar partidas personales ni sustituirlas por fixtures.
- No versionar `target`, cachés, credenciales o binarios de distribución.
- No excluir `Cargo.lock`, `vendor/minifb`, shaders o atlas incluidos con `include_bytes!`.
- El nuevo Git arranca desde el estado actual: no es recuperación del historial anterior.
- Tras crear commits, mantener copias Git verificables fuera de este entorno:
  `git bundle create ../autofact-history.bundle --all` y
  `git bundle verify ../autofact-history.bundle`, además del remoto GitHub.
- Antes de retirar copias locales, subir y verificar por separado tamaño/checksum
  del respaldo remoto. Nunca tratar un ZIP de fuentes sin `.git` como respaldo Git.

Publicación y CI: [docs/GITHUB.md](docs/GITHUB.md).
