// Vertex shader instanciado 3D Dimétrico (`45°`) con ordenamiento por profundidad Y-Sort en hardware.
layout(location = 0) in vec2 aQuad;      // [0..1, 0..1]
layout(location = 1) in vec4 iRect;      // center_x, center_y, w_px, h_px (centro de la huella en el suelo!)
layout(location = 2) in vec4 iSprite;    // layer, rot_quarters, kind, sub_param
layout(location = 3) in vec4 iTint;      // r, g, b, alpha
layout(location = 4) in vec2 iExtra;     // belt_phase_or_ysort, emissive_boost

uniform vec3 uCam;   // cam_x, cam_y, zoom
uniform vec2 uView;  // view_w, view_h

out vec2 vUV;
out vec2 vLocalCentered;
flat out float vLayer;
flat out float vRot;
flat out float vKind;
flat out float vSub;
out vec4 vTint;
flat out float vPhase;
flat out float vEmitBoost;

// Mapea `y_sort` de mundo a NDC Z `[-0.92, +0.92]` (mayor Y = más al Sur = más cerca = menor Z).
float ySortToNdcZ(float ySort) {
    return clamp(0.65 - ySort * 0.00055, -0.92, 0.92);
}

void main() {
    // El ancla (0.50, 0.62) del quad corresponde exactamente a `iRect.xy` sobre el suelo z=0
    vec2 anchor = (iSprite.z > 2.5 && iSprite.z < 3.5) ? vec2(0.50, 0.50) : vec2(0.50, 0.62);
    vec2 worldPos;
    float ySort = iRect.y;

    if (iSprite.z > 2.5 && iSprite.z < 3.5) {
        // Sombra proyectada 45° hacia el Sureste desde la base de la máquina
        vec2 p = aQuad - vec2(0.50, 0.55);
        p.x += max(0.0, -p.y) * 0.42;
        p.y *= 0.88;
        worldPos = iRect.xy + p * iRect.zw;
        vUV = aQuad;
        ySort = -2000.0;
    } else {
        vec2 rel = aQuad - anchor;
        worldPos = iRect.xy + rel * iRect.zw;
        vUV = aQuad;
        // `iExtra.x` almacena `ySort` para máquinas/ítems o `belt_phase` para cintas (`kind == 1`)
        if (iSprite.z > 1.5) {
            ySort = iExtra.x;
        }
    }

    vLocalCentered = aQuad - anchor;
    vLayer = iSprite.x;
    vRot = iSprite.y;
    vKind = iSprite.z;
    vSub = iSprite.w;
    vTint = iTint;
    vPhase = iExtra.x;
    vEmitBoost = iExtra.y;

    vec2 screenPx = (worldPos - uCam.xy) * uCam.z + uView * 0.5;
    vec2 ndc = vec2(
        (screenPx.x / uView.x) * 2.0 - 1.0,
        1.0 - (screenPx.y / uView.y) * 2.0
    );
    gl_Position = vec4(ndc, ySortToNdcZ(ySort), 1.0);
}
