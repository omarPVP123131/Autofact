// Vertex shader instanciado de VFX (humo volumétrico de chimeneas, chispas, haz láser constructor y pulsos).
layout(location = 0) in vec2 aQuad;     // [0..1, 0..1]
layout(location = 1) in vec4 iVfxPos;   // x, y, size_w, size_h
layout(location = 2) in vec4 iVfxColor; // r, g, b, alpha
layout(location = 3) in vec2 iVfxKind;  // kind (0=spark, 1=smoke, 2=ring, 3=beam), rot_angle

uniform vec3 uCam;
uniform vec2 uView;

out vec2 vUV;
flat out vec4 vColor;
flat out float vKind;

void main() {
    vec2 p = (aQuad - 0.5) * iVfxPos.zw;
    float c = cos(iVfxKind.y);
    float s = sin(iVfxKind.y);
    vec2 rp = vec2(p.x * c - p.y * s, p.x * s + p.y * c);
    vec2 worldPos = iVfxPos.xy + rp;

    vUV = aQuad;
    vColor = iVfxColor;
    vKind = iVfxKind.x;

    vec2 screenPx = (worldPos - uCam.xy) * uCam.z + uView * 0.5;
    vec2 ndc = vec2(
        (screenPx.x / uView.x) * 2.0 - 1.0,
        1.0 - (screenPx.y / uView.y) * 2.0
    );
    gl_Position = vec4(ndc, 0.0, 1.0);
}
