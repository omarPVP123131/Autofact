// Terreno PBR 3D: Superficie alienígena fronteriza + Trinchera de impacto de la Cápsula EV-07
// + Plataforma de Cimentación Modular Pionera (30×20) con bisel, rejillas y retícula táctica.
layout(location = 0) out vec4 gAlbedo;
layout(location = 1) out vec4 gNormal;

in vec2 vUV;
uniform sampler2DArray uAlbedoArr;
uniform sampler2DArray uNormalArr;
uniform vec3 uCam;        // x, y, zoom
uniform vec2 uView;       // width, height
uniform vec3 uPlat;       // w_cells, h_cells, cell_px
uniform vec4 uHoverTool;  // hover_gx, hover_gy, tool_idx, time

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

void main() {
    vec2 screenPx = vec2(vUV.x * uView.x, (1.0 - vUV.y) * uView.y);
    vec2 worldPx = uCam.xy + (screenPx - uView * 0.5) / uCam.z;
    vec2 cellCoord = worldPx / uPlat.z;
    vec2 cellUV = fract(cellCoord);
    vec2 tileGradX = dFdx(cellCoord);
    vec2 tileGradY = dFdy(cellCoord);

    bool onPlat = cellCoord.x >= 0.0 && cellCoord.x < uPlat.x &&
                  cellCoord.y >= 0.0 && cellCoord.y < uPlat.y;

    vec3 alb;
    vec3 nrm = vec3(0.0, 0.0, 1.0);
    float mat = 0.16;

    if (onPlat) {
        vec4 tA = textureGrad(uAlbedoArr, vec3(cellUV, 0.0), tileGradX, tileGradY);
        vec4 tN = textureGrad(uNormalArr, vec3(cellUV, 0.0), tileGradX, tileGradY);
        alb = tA.rgb;
        nrm = normalize(tN.xyz * 2.0 - 1.0);
        mat = tN.a;

        // Variación sutil por losa para sensación de placas modulares ensambladas
        vec2 cid = floor(cellCoord);
        float hv = hash21(cid);
        alb *= 0.95 + 0.09 * hv;

        // Líneas guía tácticas anti-aliased cada celda y acento cian/ámbar cada 5 celdas
        float pxCell = uPlat.z * uCam.z;
        float gridFade = smoothstep(10.0, 24.0, pxCell);
        vec2 distEdge = min(cellUV, 1.0 - cellUV) * pxCell;
        float line1 = 1.0 - smoothstep(0.0, 1.25, min(distEdge.x, distEdge.y));

        vec2 mod5 = abs(fract(cellCoord / 5.0 + 0.0001));
        vec2 dist5 = min(mod5, 1.0 - mod5) * (pxCell * 5.0);
        float line5 = 1.0 - smoothstep(0.0, 1.45, min(dist5.x, dist5.y));

        alb = mix(alb, alb * 0.72, line1 * 0.35 * gridFade);
        alb = mix(alb, vec3(0.22, 0.44, 0.58), line5 * 0.24 * gridFade);

        // Bordillo perimetral naranja/acero con bisel 3D en la orilla de la plataforma
        vec2 edgeCells = min(cellCoord, uPlat.xy - cellCoord);
        float minEdge = min(edgeCells.x, edgeCells.y);
        if (minEdge < 0.24) {
            float st = step(0.5, fract((cellCoord.x + cellCoord.y) * 2.0));
            vec3 hazard = mix(vec3(0.11, 0.13, 0.16), vec3(0.86, 0.48, 0.12), st);
            alb = mix(alb, hazard, 0.68);
            mat = 0.36;
            vec2 bDir = vec2(
                (edgeCells.x < 0.24) ? ((cellCoord.x < 1.0) ? -1.0 : 1.0) : 0.0,
                (edgeCells.y < 0.24) ? ((cellCoord.y < 1.0) ? -1.0 : 1.0) : 0.0
            );
            nrm = normalize(vec3(bDir * 0.48, 0.88));
        }
    } else {
        // Superficie basáltica y regolito del planeta desconocido donde cayó la cápsula
        vec2 rockCoord = cellCoord * 0.45;
        vec4 rA = textureGrad(uAlbedoArr, vec3(fract(rockCoord), 1.0), tileGradX * 0.45, tileGradY * 0.45);
        vec4 rN = textureGrad(uNormalArr, vec3(fract(rockCoord), 1.0), tileGradX * 0.45, tileGradY * 0.45);
        float macro = hash21(floor(cellCoord * 0.25));
        alb = rA.rgb * (0.90 + 0.22 * macro);
        nrm = normalize(rN.xyz * 2.0 - 1.0);
        mat = 0.12;

        // Surco de arrastre carbonizado dejado por la Cápsula EV-07 al estrellarse (de Oeste a Este hacia (-2.65, 9.55))
        vec2 podPos = vec2(-2.65, 9.55);
        vec2 segA = vec2(-9.5, 7.6);
        vec2 pa = cellCoord - segA;
        vec2 ba = podPos - segA;
        float h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
        float dTrench = length(pa - ba * h);
        if (dTrench < 1.35) {
            float tr = 1.0 - dTrench / 1.35;
            float scorch = smoothstep(0.0, 0.75, tr);
            alb = mix(alb, vec3(0.055, 0.050, 0.058), scorch * 0.78);
            // Brasas residuales tenues en el surco reciente
            float ember = smoothstep(0.68, 1.0, tr) * (0.5 + 0.5 * sin(uHoverTool.w * 3.2 + cellCoord.x * 5.0));
            alb += vec3(0.45, 0.14, 0.02) * ember * h * 0.35;
            vec2 perp = normalize(pa - ba * h + vec2(1e-4));
            nrm = normalize(vec3(-perp * sin(tr * 3.14159) * 0.55, 0.84));
        }

        // Muro/talud 3D de cimentación bajo el borde Sur y Este/Oeste de la plataforma elevada
        vec2 clamped = clamp(cellCoord, vec2(0.0), uPlat.xy);
        vec2 diff = cellCoord - clamped;
        float distOut = length(diff);

        // Falda frontal 3D de hormigón armado visible bajo el borde Sur (`y ∈ [20.0 .. 20.55]`)
        if (cellCoord.x >= -0.08 && cellCoord.x <= uPlat.x + 0.08 &&
            cellCoord.y >= uPlat.y && cellCoord.y < uPlat.y + 0.52) {
            float wy = (cellCoord.y - uPlat.y) / 0.52;
            float buttress = step(0.76, fract(cellCoord.x * 0.5));
            alb = mix(vec3(0.13, 0.16, 0.20), vec3(0.20, 0.24, 0.30), buttress) * (1.0 - wy * 0.35);
            nrm = normalize(vec3(0.0, 0.82, 0.57));
            mat = 0.30;
        } else {
            float dropShadow = exp(-distOut * 1.45) * 0.62;
            alb *= (1.0 - dropShadow);
        }
    }

    // Retícula holográfica cuando la herramienta activa es Inspeccionar (`tool == 0`)
    if (uHoverTool.z < 0.5 && uHoverTool.x > -900.0) {
        vec2 c = floor(cellCoord);
        if (c.x == uHoverTool.x && c.y == uHoverTool.y) {
            vec2 b = min(cellUV, 1.0 - cellUV);
            float rim = 1.0 - smoothstep(0.03, 0.08, min(b.x, b.y));
            float pulse = 0.65 + 0.35 * sin(uHoverTool.w * 5.0);
            alb = mix(alb, vec3(0.22, 0.90, 0.98), rim * 0.72 * pulse);
            if (rim > 0.25) mat = 0.82;
        }
    }

    gAlbedo = vec4(alb, 1.0);
    gNormal = vec4(nrm * 0.5 + 0.5, mat);
}
