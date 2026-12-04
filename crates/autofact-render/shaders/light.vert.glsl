// Vertex shader instanciado de volúmenes de luz puntual / cono para iluminación diferida aditiva.
layout(location = 0) in vec2 aQuad;      // [0..1, 0..1]
layout(location = 1) in vec4 iLightPos;  // world_x, world_y, radius_px, z_height_px
layout(location = 2) in vec4 iLightCol;  // r, g, b, intensity
layout(location = 3) in vec4 iLightCone; // dir_x, dir_y, cos_half_angle (-2 = omni), softness

uniform vec3 uCam;
uniform vec2 uView;

out vec2 vWorldPx;
out vec2 vScreenUV;
flat out vec4 vLPos;
flat out vec4 vLCol;
flat out vec4 vLCone;

void main() {
    vec2 worldPos = iLightPos.xy + (aQuad - 0.5) * (iLightPos.z * 2.0);
    vWorldPx = worldPos;
    vLPos = iLightPos;
    vLCol = iLightCol;
    vLCone = iLightCone;

    vec2 screenPx = (worldPos - uCam.xy) * uCam.z + uView * 0.5;
    vScreenUV = vec2(screenPx.x / uView.x, 1.0 - screenPx.y / uView.y);
    vec2 ndc = vScreenUV * 2.0 - 1.0;
    gl_Position = vec4(ndc, 0.0, 1.0);
}
