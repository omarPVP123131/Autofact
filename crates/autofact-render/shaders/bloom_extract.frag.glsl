// Extracción de altas luces y núcleos auto-emisivos para el pase HDR Kawase Bloom.
out vec4 fragBloom;
in vec2 vUV;

uniform sampler2D uGAlbedo;
uniform sampler2D uGNormal;
uniform sampler2D uLightAccum;

void main() {
    vec3 alb = texture(uGAlbedo, vUV).rgb;
    float mat = texture(uGNormal, vUV).a;
    vec3 dynL = texture(uLightAccum, vUV).rgb;

    float emitFactor = smoothstep(0.52, 0.95, mat);
    vec3 emissive = alb * emitFactor * 2.15;
    vec3 bright = max(vec3(0.0), dynL - vec3(0.68)) * 0.60;
    fragBloom = vec4(emissive + bright, 1.0);
}
