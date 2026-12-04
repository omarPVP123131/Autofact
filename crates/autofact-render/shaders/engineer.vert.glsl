// Vertex shader del Exo-Ingeniero Pionero 3D (`45°`) con profundidad Y-Sort real en Z-buffer.
layout(location = 0) in vec2 aQuad; // [0..1, 0..1]

uniform vec3 uCam;      // cam_x, cam_y, zoom
uniform vec2 uView;     // view_w, view_h
uniform vec4 uEngPose;  // player_x, player_y, angle, walk_phase

out vec2 vLocal; // en unidades de radio corporal alrededor de los pies (0, 0)

float ySortToNdcZ(float ySort) {
    return clamp(0.65 - ySort * 0.00055, -0.92, 0.92);
}

void main() {
    // El ancla de los pies (z=0) se ubica en (0.50, 0.74) dejando amplio margen superior para el casco y antena
    vec2 anchor = vec2(0.50, 0.74);
    vec2 quadSizePx = vec2(62.0, 74.0);
    vec2 worldPos = uEngPose.xy + (aQuad - anchor) * quadSizePx;

    // Coordenada en unidades del modelo (`1.0` = `18 px`)
    vLocal = (aQuad - anchor) * (quadSizePx / 18.0);

    vec2 screenPx = (worldPos - uCam.xy) * uCam.z + uView * 0.5;
    vec2 ndc = vec2(
        (screenPx.x / uView.x) * 2.0 - 1.0,
        1.0 - (screenPx.y / uView.y) * 2.0
    );
    // `player_y + 4.0` corresponde a la suela de las botas sobre el terreno
    gl_Position = vec4(ndc, ySortToNdcZ(uEngPose.y + 4.0), 1.0);
}
