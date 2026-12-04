// Fragment shader procedural de VFX post-tonemap con mezcla híbrida premultiplicada `ONE, ONE_MINUS_SRC_ALPHA`:
// - Humo/polvo (`vKind == 1`): atenúa suavemente el fondo `(rgb * a, a)`
// - Chispas, anillos y láser (`vKind == 0, 2, 3`): brillo energético aditivo puro `(rgb * a, 0.0)`
out vec4 fragColor;

in vec2 vUV;
flat in vec4 vColor;
flat in float vKind;

uniform float uTime;

void main() {
    vec2 p = (vUV - 0.5) * 2.0;
    float r = length(p);

    if (vKind < 0.5) {
        if (r > 1.0) discard;
        float core = exp(-r * r * 5.5);
        vec3 col = mix(vColor.rgb, vec3(1.0, 0.98, 0.90), core * 0.65);
        float a = core * vColor.a;
        fragColor = vec4(col * a, 0.0);
    } else if (vKind < 1.5) {
        if (r > 1.0) discard;
        float a = pow(1.0 - r, 1.8) * vColor.a * 0.58;
        fragColor = vec4(vColor.rgb * a, a);
    } else if (vKind < 2.5) {
        if (r > 1.0 || r < 0.55) discard;
        float ring = clamp(1.0 - abs(r - 0.80) / 0.20, 0.0, 1.0);
        float a = ring * ring * vColor.a;
        fragColor = vec4(vColor.rgb * a, 0.0);
    } else {
        float beamY = abs(p.y);
        if (beamY > 1.0) discard;
        float wave = sin(vUV.x * 34.0 - uTime * 28.0) * 0.14;
        float d = abs(p.y - wave * (1.0 - abs(p.x)));
        float core = exp(-d * d * 24.0);
        float halo = exp(-beamY * beamY * 4.2) * 0.58;
        float endFade = smoothstep(0.0, 0.08, vUV.x) * smoothstep(1.0, 0.92, vUV.x);
        vec3 col = mix(vColor.rgb, vec3(1.0), core * 0.78);
        float a = clamp(core + halo, 0.0, 1.0) * vColor.a * endFade;
        fragColor = vec4(col * a, 0.0);
    }
}
