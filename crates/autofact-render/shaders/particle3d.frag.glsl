// Fragment shader suave circular para humo industrial 3D, pavesas de fragua y chispas de soldadura.
in vec2 vUV;
in vec4 vCol;

out vec4 fragColor;

void main() {
    float r2 = dot(vUV, vUV);
    if (r2 > 1.0) {
        discard;
    }
    float falloff = pow(1.0 - r2, 1.65);
    fragColor = vec4(vCol.rgb, vCol.a * falloff);
}
