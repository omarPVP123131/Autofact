// Billboards 3D orientados a cámara para humo de chimeneas (`z = 2.0+`), pavesas, chispas y arco de soldadura.
layout(location = 0) in vec4 aPart0; // px, py, pz, size_cells
layout(location = 1) in vec4 aPart1; // r, g, b, alpha

uniform mat4 uViewProj;
uniform vec3 uCamRight;
uniform vec3 uCamUp;

out vec2 vUV;
out vec4 vCol;

void main() {
    vec2 quad[6] = vec2[6](
        vec2(-1.0, -1.0), vec2( 1.0, -1.0), vec2( 1.0,  1.0),
        vec2(-1.0, -1.0), vec2( 1.0,  1.0), vec2(-1.0,  1.0)
    );
    vec2 q = quad[gl_VertexID];
    vUV = q;
    vCol = aPart1;
    vec3 wp = aPart0.xyz + (uCamRight * q.x + uCamUp * q.y) * aPart0.w;
    gl_Position = uViewProj * vec4(wp, 1.0);
}
