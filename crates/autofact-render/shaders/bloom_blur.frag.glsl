// Desenfoque Gaussiano/Kawase separable de 9 muestras para el halo HDR.
out vec4 fragBlur;
in vec2 vUV;

uniform sampler2D uTex;
uniform vec2 uDir; // (1/w, 0) o (0, 1/h)

void main() {
    vec3 sum = texture(uTex, vUV).rgb * 0.227027;
    vec2 off1 = uDir * 1.384615;
    vec2 off2 = uDir * 3.230769;
    sum += texture(uTex, vUV + off1).rgb * 0.316216;
    sum += texture(uTex, vUV - off1).rgb * 0.316216;
    sum += texture(uTex, vUV + off2).rgb * 0.070270;
    sum += texture(uTex, vUV - off2).rgb * 0.070270;
    fragBlur = vec4(sum, 1.0);
}
