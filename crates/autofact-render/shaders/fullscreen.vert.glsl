// Cuadrilátero de pantalla completa sin VBO (`gl_VertexID`: 0..5)
out vec2 vUV;
void main() {
    vec2 p[6] = vec2[6](
        vec2(-1.0, -1.0), vec2( 1.0, -1.0), vec2( 1.0,  1.0),
        vec2(-1.0, -1.0), vec2( 1.0,  1.0), vec2(-1.0,  1.0)
    );
    vec2 pos = p[gl_VertexID];
    vUV = pos * 0.5 + 0.5;
    gl_Position = vec4(pos, 0.999, 1.0);
}
