// Evaluación PBR Blinn-Phong sobre G-Buffer 3D para cada fuente de luz dinámica.
out vec4 fragLight;

in vec2 vWorldPx;
in vec2 vScreenUV;
flat in vec4 vLPos;
flat in vec4 vLCol;
flat in vec4 vLCone;

uniform sampler2D uGAlbedo;
uniform sampler2D uGNormal;

void main() {
    vec2 delta = vLPos.xy - vWorldPx;
    float dist2D = length(delta);
    if (dist2D >= vLPos.z) discard;

    float coneAtt = 1.0;
    if (vLCone.z > -1.5) {
        vec2 fromLight = normalize(vWorldPx - vLPos.xy + vec2(1e-5));
        float cd = dot(fromLight, vLCone.xy);
        coneAtt = smoothstep(vLCone.z, min(0.999, vLCone.z + vLCone.w), cd);
        if (coneAtt <= 0.002) discard;
    }

    vec4 alb = texture(uGAlbedo, vScreenUV);
    vec4 nrmM = texture(uGNormal, vScreenUV);
    vec3 N = normalize(nrmM.xyz * 2.0 - 1.0);
    float mat = nrmM.a;

    vec3 L = normalize(vec3(delta.x, -delta.y, vLPos.w));
    float ndotl = max(0.0, dot(N, L));

    // Visor inclinado 45° hacia el Sur-Cielo
    vec3 V = normalize(vec3(0.0, 0.52, 0.85));
    vec3 H = normalize(L + V);
    float metallic = clamp(mat * 2.0, 0.0, 1.0);
    float shininess = mix(16.0, 56.0, metallic);
    float spec = pow(max(0.0, dot(N, H)), shininess) * mix(0.14, 0.95, metallic);

    float x = dist2D / vLPos.z;
    float falloff = pow(max(0.0, 1.0 - x * x), 2.0);
    float att = falloff * coneAtt * vLCol.a;

    vec3 contrib = (alb.rgb * (0.28 + 0.88 * ndotl) + vec3(spec)) * vLCol.rgb * att;
    fragLight = vec4(contrib, 1.0);
}
