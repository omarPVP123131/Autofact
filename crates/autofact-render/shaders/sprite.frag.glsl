// Fragment shader G-Buffer 3D Dimétrico:
// - Anima chevrons de caucho 3D a 60/144 FPS exclusivamente sobre `Mat::Rubber` (`mat == 0.14`)
// - Preserva las normales 3D horneadas exactas para sombreado diferido dinámico
// - Holograma de planos (`kind == 4`) con líneas de escaneo cian/rojo
layout(location = 0) out vec4 gAlbedo;
layout(location = 1) out vec4 gNormal;

in vec2 vUV;
in vec2 vLocalCentered;
flat in float vLayer;
flat in float vRot;
flat in float vKind;
flat in float vSub;
in vec4 vTint;
flat in float vPhase;
flat in float vEmitBoost;

uniform sampler2DArray uAlbedoArr;
uniform sampler2DArray uNormalArr;
uniform float uTime;

vec2 worldToBeltLocal(vec2 pw, int rotQ) {
    if (rotQ == 0) return pw;
    if (rotQ == 1) return vec2(pw.y, -pw.x);
    if (rotQ == 2) return vec2(-pw.x, -pw.y);
    return vec2(-pw.y, pw.x);
}

vec2 beltLocalToWorld(vec2 pl, int rotQ) {
    if (rotQ == 0) return pl;
    if (rotQ == 1) return vec2(-pl.y, pl.x);
    if (rotQ == 2) return vec2(-pl.x, -pl.y);
    return vec2(pl.y, -pl.x);
}

void main() {
    // `vKind == 3`: Sombra proyectada 45° suave
    if (vKind > 2.5 && vKind < 3.5) {
        vec4 sA = texture(uAlbedoArr, vec3(vUV, vLayer));
        if (sA.a < 0.08) discard;
        gAlbedo = vec4(0.0, 0.0, 0.0, sA.a * vTint.a);
        gNormal = vec4(0.5, 0.5, 1.0, 0.0);
        return;
    }

    vec4 alb = texture(uAlbedoArr, vec3(vUV, vLayer));
    // En la pasada con Z-buffer (`vKind == 2` máquinas e ítems), recortar limpiamente el borde supersampleado
    float alphaCut = (vKind > 1.5 && vKind < 2.5) ? 0.42 : 0.06;
    if (alb.a < alphaCut) discard;

    vec4 nrmTex = texture(uNormalArr, vec3(vUV, vLayer));
    vec3 N = normalize(nrmTex.xyz * 2.0 - 1.0);
    float mat = nrmTex.a;

    // `vKind == 1`: Cinta transportadora 3D — animar tacos/chevrons de caucho sobre `Mat::Rubber` (`mat ≈ 0.14`)
    if (vKind > 0.5 && vKind < 1.5 && mat > 0.11 && mat < 0.175) {
        // Reconstruir coordenada de mundo `(uw, vw)` sobre el plano superior de la banda `z = 0.154`
        vec2 pw = vec2(
            (vUV.x - 0.50) * 1.35,
            (vUV.y - 0.62) * 1.65 + 0.62 * 0.154
        );
        int rq = int(floor(vRot + 0.5)) & 3;
        vec2 pl = worldToBeltLocal(pw, rq);

        float flowU = 0.0;
        vec2 flowTangentLocal = vec2(1.0, 0.0);
        if (vSub < 0.5) {
            // Tramo recto Oeste -> Este
            flowU = pl.x - vPhase + abs(pl.y) * 1.35;
        } else {
            // Curva polar de 90° (`1` = Norte->Este, `2` = Sur->Este)
            float dx = 0.5 - pl.x;
            float dy = (vSub < 1.5) ? (pl.y + 0.5) : (0.5 - pl.y);
            float theta = atan(dy, dx);
            float rOff = abs(length(vec2(dx, dy)) - 0.5);
            flowU = (theta / 1.5707963) - vPhase + rOff * 1.35;
            flowTangentLocal = (vSub < 1.5)
                ? normalize(vec2(dy, dx) + vec2(1e-4))
                : normalize(vec2(dy, -dx) + vec2(1e-4));
        }

        float wave = sin(flowU * 6.2831853 * 3.0);
        float cleat = smoothstep(0.35, 0.78, wave);
        float bevelSlope = cos(flowU * 6.2831853 * 3.0) * 0.28;
        alb.rgb += vec3(0.068, 0.082, 0.104) * cleat;
        vec2 worldTang = beltLocalToWorld(flowTangentLocal, rq);
        N = normalize(vec3(N.xy - worldTang * bevelSlope, N.z));
    }

    // `vKind == 4`: Fantasma holográfico de construcción / demolición
    if (vKind > 3.5) {
        float scan = 0.72 + 0.28 * sin(vUV.y * 56.0 - uTime * 9.0);
        float lum = dot(alb.rgb, vec3(0.30, 0.59, 0.11));
        vec3 holo = mix(vec3(lum), vTint.rgb, 0.76) * scan;
        float rim = smoothstep(0.35, 0.95, 1.0 - N.z);
        holo += vTint.rgb * rim * 0.48;
        gAlbedo = vec4(holo, alb.a * vTint.a);
        gNormal = vec4(N * 0.5 + 0.5, 0.88);
        return;
    }

    vec3 outRgb = alb.rgb * vTint.rgb;
    float outMat = clamp(mat + vEmitBoost, 0.0, 1.0);
    float outA = (vKind > 1.5 && vKind < 2.5) ? 1.0 : (alb.a * vTint.a);
    gAlbedo = vec4(outRgb, outA);
    gNormal = vec4(N * 0.5 + 0.5, outMat);
}
