// CSS backdrop blur reconstructed natively: separable Gaussian in sRGB.
// Sigma is 3 px for inventory, 5 px for machine/research (DPR 1 reference).
// No UI geometry is blurred: source is world + underlying HUD only.
in vec2 vUV;
out vec4 fragColor;
uniform sampler2D uTex;
uniform vec2 uStep;
uniform float uSigma;
void main() {
    vec3 sum = vec3(0.0);
    float weightSum = 0.0;
#ifdef AUTOFACT_FIXED_RADIUS
    for (int i = -AUTOFACT_FIXED_RADIUS; i <= AUTOFACT_FIXED_RADIUS; ++i) {
#else
    for (int i = -15; i <= 15; ++i) {
#endif
        float x = float(i);
#ifndef AUTOFACT_FIXED_RADIUS
        if (abs(x) > ceil(3.0 * uSigma)) continue;
#endif
        float weight = exp(-0.5 * x * x / (uSigma * uSigma));
        sum += texture(uTex, vUV + uStep * x).rgb * weight;
        weightSum += weight;
    }
    fragColor = vec4(sum / weightSum, 1.0);
}
