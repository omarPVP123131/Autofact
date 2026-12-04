// Vertex shader principal de mallas poligonales 3D hard-surface instanciadas (`MeshLibrary`).
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNorm;
layout(location = 2) in vec3 aColor;
layout(location = 3) in float aMat;
layout(location = 4) in vec4 aInst0; // tx, ty, tz, yaw
layout(location = 5) in vec4 aInst1; // sx, sy, sz, pitch
layout(location = 6) in vec4 aInst2; // tr, tg, tb, glow

uniform mat4 uViewProj;
uniform mat4 uSunViewProj;
flat out vec3 vCargoClip;
out vec2 vCargoWorld;

out vec3 vWorldPos;
out vec3 vNormal;
out vec3 vBaseColor;
out vec3 vTint;
out float vMat;
out float vGlow;
out vec4 vShadowCoord;
out float vLocalZ;

// Opaque belt-frame connection code 8..11: bit 0=N local, bit 1=S local.
vec3 connectedBeltPosition(vec3 p) {
    if (aInst2.w >= 8.0 && aInst2.w < 12.0) {
        int mask = int(aInst2.w - 8.0 + 0.1);
        int bit = p.y < 0.0 ? 1 : 2;
        bool inlet = (mask & bit) != 0;
        if (abs(aMat - 0.186) < 0.001) {
            if (!inlet) p = vec3(0.0); // Degenerate hidden apron, no extra draw.
        } else if (inlet && abs(p.y) > 0.28 && p.z > 0.065 && p.z < 0.22) {
            p.z = min(p.z, 0.078); // Lower the side rail so incoming cargo isn't walled off.
        }
    } else if (abs(aMat - 0.186) < 0.001) {
        p = vec3(0.0);
    }
    return p;
}

void main() {
    vec3 sc = max(abs(aInst1.xyz), vec3(0.02));
    vec3 p0 = connectedBeltPosition(aPos) * aInst1.xyz;
    vec3 n0 = aNorm / sc;

    // Giro local en eje Y (`pitch`: rodillos de cinta, engranajes, ventiladores, piernas/brazos)
    bool cargo=aInst2.w>=64.0 && aInst2.w<68.0;
    float cp = cos(cargo?0.0:aInst1.w);
    float sp = sin(cargo?0.0:aInst1.w);
    vec3 p1 = vec3(p0.x * cp + p0.z * sp, p0.y, -p0.x * sp + p0.z * cp);
    vec3 n1 = vec3(n0.x * cp + n0.z * sp, n0.y, -n0.x * sp + n0.z * cp);

    // Orientación global en eje Z (`yaw`) + traslación en unidades de celda (`1.0 = 32 px`)
    float cy = cos(aInst0.w);
    float sy = sin(aInst0.w);
    vec3 wp = vec3(p1.x * cy - p1.y * sy, p1.x * sy + p1.y * cy, p1.z) + aInst0.xyz;
    vec3 wn = normalize(vec3(n1.x * cy - n1.y * sy, n1.x * sy + n1.y * cy, n1.z));

    vWorldPos = wp;
    vNormal = wn;
    vBaseColor = aColor * aInst2.rgb;
    vTint = aInst2.rgb;
    vMat = aMat;
    vGlow = cargo?0.0:aInst2.w;
    vLocalZ = p1.z;

    // Desplazamiento a lo largo de la normal para evitar shadow-acne sin despegar el contacto en el suelo
    vec3 shadowSamplePos = wp + wn * 0.024;
    vShadowCoord = uSunViewProj * vec4(shadowSamplePos, 1.0);
    vCargoClip=vec3(0.0,0.0,-1.0);
#ifdef AUTOFACT_NATIVE_CLIP
    gl_ClipDistance[0]=1.0;
#endif
    vCargoWorld=wp.xy;
    if(cargo) {
        int side=int(aInst2.w-64.0+0.1);
        vec2 n=side==0?vec2(1,0):side==1?vec2(0,1):side==2?vec2(-1,0):vec2(0,-1);
        vCargoClip=vec3(n,aInst1.w);
#ifdef AUTOFACT_NATIVE_CLIP
        gl_ClipDistance[0]=dot(wp.xy,n)-aInst1.w;
#endif
    }
    gl_Position = uViewProj * vec4(wp, 1.0);
}
