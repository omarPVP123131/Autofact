// Superposición nítida del HUD vectorial RGBA (`0xAARRGGBB` little-endian -> BGRA) sobre la escena 3D OpenGL.
out vec4 fragColor;
in vec2 vUV;

uniform sampler2D uHudTex;

void main() {
    // `vUV.y = 1.0` es el borde superior de pantalla, que corresponde a `row 0` del buffer CPU
    vec4 bgra = texture(uHudTex, vec2(vUV.x, 1.0 - vUV.y));
    // En little-endian `u32 = 0xAARRGGBB`, los bytes en memoria son `[B, G, R, A]`,
    // por lo que `GL_RGBA` lee `(r=B, g=G, b=R, a=A)` -> intercambiamos `.bgr`!
    fragColor = vec4(bgra.bgr, bgra.a);
}
