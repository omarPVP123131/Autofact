// Composición final PBR Diferida + Luz Solar Orbital 45° + Hemisferio + Bloom HDR + ACES Filmic Tonemap.
out vec4 fragColor;
in vec2 vUV;

uniform sampler2D uGAlbedo;
uniform sampler2D uGNormal;
uniform sampler2D uLightAccum;
uniform sampler2D uBloom;

vec3 acesFilm(vec3 x) {
    float a = 2.51;
    float b = 0.03;
    float c = 2.43;
    float d = 0.59;
    float e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

void main() {
    vec3 alb = texture(uGAlbedo, vUV).rgb;
    vec4 nrmM = texture(uGNormal, vUV);
    vec3 N = normalize(nrmM.xyz * 2.0 - 1.0);
    float mat = nrmM.a;

    vec3 dynLight = texture(uLightAccum, vUV).rgb;
    vec3 bloom = texture(uBloom, vUV).rgb;

    // Sol orbital del planeta fronterizo entrando desde el Noroeste-Alto
    vec3 sunDir = normalize(vec3(-0.42, 0.52, 0.74));
    float sunNdotL = max(0.0, dot(N, sunDir));
    vec3 V = normalize(vec3(0.0, 0.52, 0.85));
    vec3 H = normalize(sunDir + V);
    float metallic = clamp(mat * 2.0, 0.0, 1.0);
    float sunSpec = pow(max(0.0, dot(N, H)), mix(16.0, 48.0, metallic)) * mix(0.08, 0.46, metallic);

    vec3 skyAmb = mix(vec3(0.18, 0.22, 0.30), vec3(0.32, 0.40, 0.52), N.z * 0.5 + 0.5);
    vec3 keyCol = vec3(1.04, 0.97, 0.88) * 0.68;

    float emitMask = smoothstep(0.52, 0.92, mat);
    vec3 baseLit = alb * (skyAmb + keyCol * sunNdotL) + vec3(sunSpec * 0.45);
    vec3 hdr = mix(baseLit + dynLight, alb * 1.68 + dynLight * 0.35, emitMask) + bloom * 0.84;

    vec2 vigUV = vUV * (1.0 - vUV.yx);
    float vig = pow(clamp(vigUV.x * vigUV.y * 16.0, 0.0, 1.0), 0.12);
    hdr *= mix(0.82, 1.03, vig);

    vec3 ldr = pow(acesFilm(hdr), vec3(1.0 / 2.2));
    fragColor = vec4(ldr, 1.0);
}
