// Pase de sombras direccionales 3D instanciado (`MeshLibrary` -> `uShadowMap`).
layout(location = 0) in vec3 aPos;
layout(location = 3) in float aMat;
layout(location = 4) in vec4 aInst0; // tx, ty, tz, yaw
layout(location = 5) in vec4 aInst1; // sx, sy, sz, pitch
layout(location = 6) in vec4 aInst2; // tr, tg, tb, glow (<0 = fantasma translúcido, omitir sombra)

uniform mat4 uSunViewProj;
flat out vec3 vCargoClip;
out vec2 vCargoWorld;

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
    if (aInst2.w < 0.0) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }
    vec3 p0 = connectedBeltPosition(aPos) * aInst1.xyz;
    bool cargo=aInst2.w>=64.0 && aInst2.w<68.0;
    float cp = cos(cargo?0.0:aInst1.w);
    float sp = sin(cargo?0.0:aInst1.w);
    vec3 p1 = vec3(p0.x * cp + p0.z * sp, p0.y, -p0.x * sp + p0.z * cp);

    float cy = cos(aInst0.w);
    float sy = sin(aInst0.w);
    vec3 wp = vec3(p1.x * cy - p1.y * sy, p1.x * sy + p1.y * cy, p1.z) + aInst0.xyz;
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
    gl_Position = uSunViewProj * vec4(wp, 1.0);
}
