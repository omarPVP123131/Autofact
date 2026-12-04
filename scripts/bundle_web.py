#!/usr/bin/env python3
"""Empaqueta los shaders 3D unificados (.glsl) y wasm2js en index.html y jugar_autofact.html (0 PNGs horneados)."""

import json
import os
import pathlib
import shutil
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
SHADERS_DIR = ROOT / "crates" / "autofact-render" / "shaders"
STATIC_DIR = ROOT / "crates" / "autofact-web" / "static"
TPL_PATH = STATIC_DIR / "index.template.html"
LIVE_HTML = STATIC_DIR / "index.html"
BUILT_WASM_PATH = ROOT / "target" / "wasm32-unknown-unknown" / "release" / "autofact_web.wasm"
WASM_PATH = STATIC_DIR / "autofact_web.wasm"
STANDALONE_HTML = ROOT / "jugar_autofact.html"

WEBGL2_HEADER = (
    "#version 300 es\n"
    "precision highp float;\n"
    "precision highp int;\n"
    "precision highp sampler2D;\n"
)

SHADER_KEYS = [
    ("shadow3d_vert", "shadow3d.vert.glsl"),
    ("shadow3d_frag", "shadow3d.frag.glsl"),
    ("mesh3d_vert", "mesh3d.vert.glsl"),
    ("mesh3d_frag", "mesh3d.frag.glsl"),
    ("particle3d_vert", "particle3d.vert.glsl"),
    ("particle3d_frag", "particle3d.frag.glsl"),
]


def main() -> None:
    # 0) Compilar y sincronizar SIEMPRE el binario WASM actualizado a `static/autofact_web.wasm`
    cargo_env = os.environ.copy()
    if pathlib.Path("/tmp/.cargo/bin/cargo").exists():
        cargo_env.setdefault("CARGO_HOME", "/tmp/.cargo")
        cargo_env.setdefault("RUSTUP_HOME", "/tmp/.rustup")
        cargo_env["PATH"] = "/tmp/.cargo/bin:" + cargo_env.get("PATH", "")
    subprocess.run(
        [
            "cargo",
            "build",
            "--lib",
            "-p",
            "autofact-web",
            "--target",
            "wasm32-unknown-unknown",
            "--release",
        ],
        cwd=ROOT,
        env=cargo_env,
        check=True,
    )
    shutil.copy2(BUILT_WASM_PATH, WASM_PATH)
    print(f"[ok] {WASM_PATH.relative_to(ROOT)} sincronizado ({WASM_PATH.stat().st_size / 1024:.1f} KB)")

    # 1) Cargar exactamente los mismos shaders 3D .glsl que usa el ejecutable nativo OpenGL 3.3 Core
    shader_map = {}
    for key, filename in SHADER_KEYS:
        body = (SHADERS_DIR / filename).read_text(encoding="utf-8")
        shader_map[key] = WEBGL2_HEADER + body

    shaders_script = (
        "<script>window.__AUTOFACT_SHADERS = "
        + json.dumps(shader_map, separators=(",", ":"))
        + ";</script>"
    )

    tpl = TPL_PATH.read_text(encoding="utf-8")

    live_html = tpl.replace("<!--__INLINE_SHADERS_SLOT__-->", shaders_script)
    LIVE_HTML.write_text(live_html, encoding="utf-8")
    print(f"[ok] {LIVE_HTML.relative_to(ROOT)} ({LIVE_HTML.stat().st_size / 1024:.1f} KB)")

    env = os.environ.copy()
    env["PATH"] = "/tmp/binaryen/root/usr/bin:" + env.get("PATH", "")
    env["LD_LIBRARY_PATH"] = (
        "/tmp/binaryen/root/usr/lib:/tmp/binaryen/root/usr/lib/x86_64-linux-gnu"
    )
    res = subprocess.run(
        [
            "wasm2js",
            "--enable-bulk-memory",
            "--enable-nontrapping-float-to-int",
            "--enable-sign-ext",
            "--enable-mutable-globals",
            "-O3",
            "--pedantic",
            str(WASM_PATH),
        ],
        check=True,
        stdout=subprocess.PIPE,
        text=True,
        env=env,
    )

    mjs = res.stdout
    idx = mjs.rfind("var retasmFunc = asmFunc(")
    if idx < 0:
        raise RuntimeError("No se encontró epílogo asmFunc en salida de wasm2js")
    core_js = (
        mjs[:idx]
        + "var retasmFunc = asmFunc({});\nwindow.__ASM_WASM_EXPORTS = retasmFunc;\n"
    )
    wrapped_js = "<script>\n(function(){\n" + core_js + "\n})();\n</script>"

    standalone = (
        tpl.replace("<!--__INLINE_SHADERS_SLOT__-->", shaders_script)
        .replace(
            "const { instance } = await WebAssembly.instantiate(bytes, {});",
            "throw new Error('offline');",
        )
        .replace("<!--__INLINE_WASM_SLOT__-->", wrapped_js)
    )

    STANDALONE_HTML.write_text(standalone, encoding="utf-8")
    print(
        f"[ok] {STANDALONE_HTML.relative_to(ROOT)} "
        f"({STANDALONE_HTML.stat().st_size / 1024:.1f} KB)"
    )


if __name__ == "__main__":
    main()
