flat in vec3 vCargoClip;
in vec2 vCargoWorld;
// Autofact: tierra compactada, hormigón usado, chapa gastada. Procedural original.
in vec3 vWorldPos;
in vec3 vNormal;
in vec3 vBaseColor;
in vec3 vTint;
in float vMat;
in float vGlow;
in vec4 vShadowCoord;
in float vLocalZ;

uniform sampler2D uShadowMap;
uniform float uShadowTexel;
uniform vec3 uEyePos;
uniform vec3 uSunDir;
uniform float uTime;
uniform float uNight;
uniform float uTwilight;
uniform vec3 uFlashPos;
uniform vec4 uFlashDir; // xyz = dirección normalizada del haz, w = intensidad (0 de día, 1 de noche)
uniform int uLightCount;
uniform vec4 uLights[48]; // 24 luces × (pos_rad, col_inten)

out vec4 fragColor;

float hash21(vec2 p) {
    p = fract(p * vec2(127.1, 311.7));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

vec2 hash22(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
}

float noise21(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Value and analytic spatial gradient share the same four corner hashes.
// Avoid re-evaluating the full noise three times for finite-difference normals.
vec3 noise21Gradient(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f*f*(3.0-2.0*f), du = 6.0*f*(1.0-f);
    float a=hash21(i), b=hash21(i+vec2(1.0,0.0));
    float c=hash21(i+vec2(0.0,1.0)), d=hash21(i+vec2(1.0,1.0));
    return vec3(mix(mix(a,b,u.x),mix(c,d,u.x),u.y),
                mix(b-a,d-c,u.y)*du.x, mix(c-a,d-b,u.x)*du.y);
}
vec2 deckGradient(vec2 gp) {
    vec2 uv=fract(gp), edge=min(uv,1.0-uv);
    float e=min(edge.x,edge.y);
    float t=clamp((e-0.009)/(0.035-0.009),0.0,1.0);
    float slope=0.008*6.0*t*(1.0-t)/(0.035-0.009);
    vec2 jointGrad=edge.x<edge.y ? vec2(uv.x<0.5?1.0:-1.0,0.0)
                               : vec2(0.0,uv.y<0.5?1.0:-1.0);
    return slope*jointGrad + noise21Gradient(gp*9.0).yz*(0.003*9.0);
}
vec2 exteriorGradient(vec2 gp) {
    return noise21Gradient(gp*vec2(0.7,1.6)).yz*vec2(0.7,1.6)*0.018
         + noise21Gradient(gp*5.5).yz*(5.5*0.005);
}

// Placas de roca fracturada celular (Voronoi F1/F2): devuelve (grieta_borde, id_placa)
vec2 voronoiRock(vec2 x) {
    vec2 n = floor(x);
    vec2 f = fract(x);
    float md1 = 8.0;
    float md2 = 8.0;
    float cellId = 0.0;
    for (int j = -1; j <= 1; ++j) {
        for (int i = -1; i <= 1; ++i) {
            vec2 g = vec2(float(i), float(j));
            vec2 o = hash22(n + g);
            vec2 r = g + (0.15 + 0.70 * o) - f;
            float d = dot(r, r);
            if (d < md1) {
                md2 = md1;
                md1 = d;
                cellId = hash21(n + g);
            } else if (d < md2) {
                md2 = d;
            }
        }
    }
    float edge = sqrt(max(md2, 0.0001)) - sqrt(max(md1, 0.0001));
    return vec2(edge, cellId);
}

// Patrón de chapa estriada industrial a 45° (diamond-plate antiderrapante estilo Satisfactory)
float diamondTread(vec2 gp) {
    vec2 uv = gp * 11.0;
    vec2 r1 = fract(vec2(uv.x + uv.y, uv.x - uv.y) * 0.7071) - 0.5;
    float lugA = clamp(1.0 - (abs(r1.x) * 3.8 + abs(r1.y) * 9.5), 0.0, 1.0);
    vec2 r2 = fract(vec2(uv.x + uv.y, uv.x - uv.y) * 0.7071 + 0.5) - 0.5;
    float lugB = clamp(1.0 - (abs(r2.y) * 3.8 + abs(r2.x) * 9.5), 0.0, 1.0);
    return max(lugA, lugB);
}

// Relieve a escala material: juntas de losa y árido. Microdetalle filtrado al alejarse.
float sampleShadowPCF(vec4 sc, float ndotl) {
    vec3 proj = sc.xyz / max(sc.w, 0.0001);
    vec2 uv = proj.xy * 0.5 + 0.5;
    float z = proj.z * 0.5 + 0.5;
    if (uv.x <= 0.002 || uv.x >= 0.998 || uv.y <= 0.002 || uv.y >= 0.998 || z > 0.999 || z < 0.001) {
        return 1.0;
    }
    float bias = mix(0.0022, 0.00065, clamp(ndotl, 0.0, 1.0));
    vec2 texel = vec2(max(uShadowTexel, 1.0 / 4096.0));
    float lit = 0.0;
    for (int dy = -1; dy <= 1; ++dy) {
        for (int dx = -1; dx <= 1; ++dx) {
            float d = texture(uShadowMap, uv + vec2(float(dx), float(dy)) * texel).r;
            lit += (d <= 0.0005 || z - bias <= d) ? 1.0 : 0.0;
        }
    }
    return lit / 9.0;
}

float ggxDistribution(float ndoth, float rough) {
    float a = rough * rough;
    float a2 = a * a;
    float d = ndoth * ndoth * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265 * d * d, 0.0001);
}

void main() {
    // Derivadas estrictamente en flujo uniforme al principio de `main()` (100% seguro en GLSL ES 3.00 / Metal / ANGLE)
    vec2 fwWorld = max(fwidth(vWorldPos.xy), vec2(0.0008));
    float geomEdge = clamp((length(dFdx(vNormal)) + length(dFdy(vNormal))) * 0.55, 0.0, 1.0);
    float mipFade = 1.0 / (1.0 + max(fwWorld.x, fwWorld.y) * 26.0);

#ifndef AUTOFACT_NATIVE_CLIP
    // WebGL2 lacks core clip-distance support: portable fragment fallback.
    if(dot(vCargoWorld,vCargoClip.xy)<vCargoClip.z) discard;
#endif

    // 1a) Modo plano técnico CAD 3D de máquina real (`vGlow < -1.0`)
    if (vGlow < -1.0) {
        ivec2 px = ivec2(gl_FragCoord.xy) & 1;
        if (px.x == 1 && px.y == 1) {
            discard;
        }
        vec3 N = normalize(vNormal);
        if (!gl_FrontFacing) {
            N = -N;
        }
        vec3 V = normalize(uEyePos - vWorldPos);
        vec3 L = normalize(uSunDir);
        float ndotl = max(dot(N, L), 0.0) * 0.55 + 0.45;
        float omnv = clamp(1.0 - clamp(dot(N, V), 0.0, 1.0), 0.0, 1.0);
        float rim = omnv * omnv;
        float pulse = 0.92 + 0.08 * sin(uTime * 5.0);
        vec3 cadCol = vTint * (ndotl * 0.78 + rim * 0.62 + geomEdge * 0.35) * pulse;
        fragColor = vec4(clamp(cadCol, 0.0, 1.0), 1.0);
        return;
    }

    // 1b) Marcadores técnicos sobre el suelo (`GhostBox` selección/huella y `PortChevron` E/S)
    if (vGlow < 0.0) {
        float alpha = clamp(-vGlow, 0.14, 0.94);
        float pulse = 0.90 + 0.10 * sin(uTime * 5.5);
        vec3 col = clamp(vTint * (1.06 * pulse), 0.0, 1.0);
        fragColor = vec4(col, alpha);
        return;
    }

    vec3 N = normalize(vNormal);
    if (!gl_FrontFacing) {
        N = -N;
    }
    vec3 V = normalize(uEyePos - vWorldPos);
    vec3 L = normalize(uSunDir);
    float night = clamp(uNight, 0.0, 1.0);

    // IMPORTANTE: `vBaseColor` en `mesh3d.rs` YA está en espacio lineal físico (no aplicar pow 2.2 doble!)
    vec3 albedo = max(vBaseColor, vec3(0.002));
    float deckMetalBoost = 0.0;
    float deckRoughOverride = -1.0;
    float cavityAO = 1.0;

    // Desgaste de superficies opacas; nunca afecta marcadores o emisores de estado.
    float surfaceDirt = 0.0;
    float exposedSteel = 0.0;
    if (N.z > 0.90 && abs(vMat - 0.160) < 0.016) {
        vec2 gp = vWorldPos.xy;
        vec2 cell = floor(gp);
        vec2 uv = fract(gp);
        vec2 edge = min(uv, 1.0 - uv);
        float edgeDist = min(edge.x, edge.y);
        float aa = max(fwWorld.x, fwWorld.y);
        float joint = 1.0 - smoothstep(0.012, 0.012 + max(aa, 0.008), edgeDist);
        float border = 1.0 - smoothstep(0.025, 0.15, edgeDist);
        float slabId = hash21(cell);
        float aggregate = (noise21(gp * 12.0) - 0.5) * mipFade;
        float stains = smoothstep(0.50, 0.78, noise21(gp * 2.2 + vec2(9.0, 13.0)));
        float edgeChips = border * smoothstep(0.50, 0.70, noise21(gp * 21.0)) * mipFade;
        vec3 concrete = mix(vec3(0.068, 0.063, 0.051), vec3(0.105, 0.098, 0.080), slabId);
        concrete *= 1.0 + aggregate * 0.24;
        concrete = mix(concrete, vec3(0.031, 0.026, 0.020), stains * 0.43 + border * 0.20);
        concrete = mix(concrete, vec3(0.135, 0.120, 0.093), edgeChips * 0.45);
        // Juntas maestras de 4x4 y parches de reparación: diseño legible a dos escalas.
        vec2 sec = min(fract(gp * 0.25), 1.0 - fract(gp * 0.25)) * 4.0;
        float expansion = 1.0 - smoothstep(0.018, 0.035 + aa, min(sec.x,sec.y));
        float patch = step(0.86, slabId) * step(0.16,uv.x) * step(uv.x,0.78)
                    * step(0.21,uv.y) * step(uv.y,0.71);
        concrete = mix(concrete,concrete * vec3(0.72,0.73,0.70),patch * 0.55);
        concrete *= 1.0 - expansion * 0.27;
        // Acero antiderrapante solo en el acceso existente a EV-07, no baldosas aleatorias.
        float access = (gp.x > -0.35 && gp.x < 0.55 && gp.y > 8.35 && gp.y < 10.75) ? 1.0 : 0.0;
        float tread = diamondTread(gp) * mipFade;
        vec3 steel = mix(vec3(0.035, 0.036, 0.033), vec3(0.095, 0.093, 0.076), tread);
        albedo = mix(concrete, steel, access);
        albedo = mix(albedo, vec3(0.019, 0.017, 0.014), joint * 0.72);
        cavityAO = 1.0 - joint * 0.20;
        deckMetalBoost = access * 0.65;
        deckRoughOverride = mix(0.91 - stains * 0.10, 0.66, access);
        vec2 gradient=deckGradient(gp);
        N = normalize(vec3(-gradient*(0.40*mipFade),1.0));
        if (access > 0.5) {
            float stripe = step(0.5, fract((gp.x + gp.y) * 4.0));
            float wear = smoothstep(0.30, 0.66, noise21(gp * 16.0));
            albedo = mix(albedo, vec3(0.30, 0.18, 0.030), stripe * wear * 0.85);
        }
    } else if (N.z > 0.70 && vMat >= 0.12 && vMat < 0.144) {
        vec2 gp = vWorldPos.xy;
        float broad = noise21(gp * 0.11);
        float patches = noise21(gp * 0.72 + vec2(2.1, 9.2));
        float grit = noise21(gp * 7.5);
        float gravel = smoothstep(0.60, 0.83, grit);
        float dust = smoothstep(0.40, 0.72, patches);
        vec3 earth = mix(vec3(0.041, 0.032, 0.023), vec3(0.083, 0.063, 0.040), broad);
        earth = mix(earth, vec3(0.107, 0.083, 0.054), dust * 0.38);
        earth = mix(earth, vec3(0.109, 0.102, 0.082), gravel * 0.22 * mipFade);
        float fine = (noise21(gp * 17.0) - 0.5) * mipFade;
        float trenchScorch = (gp.x > -13.0 && gp.x < -1.0)
            ? (1.0 - smoothstep(0.6, 2.4, abs(gp.y - (9.55 - (-2.65 - gp.x) * 0.23)))) : 0.0;
        albedo = mix(earth * (1.0 + fine * 0.18), vec3(0.019, 0.016, 0.014), trenchScorch * 0.70);
        N = normalize(N + vec3(-exteriorGradient(gp),0.0)*mipFade);
        deckRoughOverride = 0.96;
    } else if (vMat >= 0.18 && vMat < 0.94) {
        // Proyección estable por cara: costras en juntas, polvo en apoyos y desgaste irregular.
        vec2 faceUV = abs(N.z) > 0.65 ? vWorldPos.xy
                    : (abs(N.x) > abs(N.y) ? vWorldPos.yz : vWorldPos.xz);
        float scaleNoise = noise21(faceUV * 7.0 + vec2(4.2, 1.9));
        float grime = noise21(faceUV * 2.4);
        float jointDist = abs(fract(vLocalZ * 3.0) - 0.5);
        float seam = 1.0 - smoothstep(0.012, 0.045, jointDist);
        float lowerDust = 1.0 - smoothstep(0.03, 0.35, max(vLocalZ, 0.0));
        surfaceDirt = clamp(lowerDust * (0.14 + grime * 0.30) + seam * grime * 0.30, 0.0, 0.6);
        float paint = 1.0 - step(0.30, vMat);
        float chips = smoothstep(0.71, 0.88, scaleNoise) * (0.25 + seam * 0.75) * mipFade;
        exposedSteel = chips * paint;
        albedo *= 0.90 + noise21(faceUV * 4.0) * 0.15;
        albedo = mix(albedo, vec3(0.065, 0.056, 0.040), surfaceDirt);
        albedo = mix(albedo, vec3(0.048, 0.045, 0.037), exposedSteel * 0.85);
        // Abrasión leve en aristas, no contorno blanco permanente.
        albedo = mix(albedo, max(albedo * 1.10, vec3(0.09)), geomEdge * 0.12 * mipFade);
    }

    // 3) Propiedades físicas PBR por familia de material (`aMat`)
    float metallic = 0.0;
    float roughness = 0.72;
    float wrap = 0.0;

    if (vMat >= 0.94) {
        // Emisores físicos (LEDs de estado, crisol fundido, faros de tungsteno, linterna)
        float glowStrength = max(vGlow, 0.0);
        vec3 emitBase = pow(max(albedo, vec3(0.002)), vec3(1.25));
        // Calor solo en material térmico; el resto de LEDs conserva su comportamiento.
        bool thermal = abs(vMat - 0.955) < 0.004;
        float flame = 0.80 + 0.20 * sin(vWorldPos.z * 19.0 - uTime * 13.0 + vWorldPos.x * 8.0);
        vec3 lit = thermal
            ? emitBase * (0.008 + 2.55 * glowStrength * flame)
            : emitBase * (0.22 + 2.55 * glowStrength);
        vec3 mapped = (lit * (2.51 * lit + 0.03)) / (lit * (2.43 * lit + 0.59) + 0.14);
        fragColor = vec4(pow(max(clamp(mapped, 0.0, 1.0), vec3(0.0005)), vec3(1.0 / 2.2)), 1.0);
        return;
    } else if (vMat < 0.11) {
        // Tejido de chaqueta, mochila y piel humana del ingeniero
        metallic = 0.0;
        roughness = 0.84;
        wrap = 0.20;
    } else if (vMat < 0.18) {
        // Fundación FICSIT y roca fracturada
        metallic = mix(0.04, 0.78, deckMetalBoost);
        roughness = (deckRoughOverride > 0.0) ? deckRoughOverride : mix(0.76, 0.34, deckMetalBoost);
    } else if (vMat < 0.30) {
        // Pintura industrial FICSIT ocre/naranja horneada con satinado nítido
        metallic = 0.14;
        roughness = 0.62;
    } else if (vMat < 0.73) {
        // Chasis de hierro fundido / acero pavonado oscuro
        metallic = 0.76;
        roughness = 0.51;
    } else if (vMat < 0.85) {
        // Acero estructural, mineral ferroso azul-acero y bobinas de cobre
        metallic = 0.85;
        roughness = 0.27;
    } else {
        // Rodillos mecanizados, vástagos hidráulicos y lingotes recién colados
        metallic = 0.92;
        roughness = 0.18;
    }

    roughness = clamp(roughness + surfaceDirt * 0.23, 0.12, 0.97);
    metallic = mix(metallic, 0.66, exposedSteel * 0.65);

    // 4) Iluminación direccional de ALTO CONTRASTE (Día nítido · Noche oscura real estilo Factorio)
    float rawNdotL = dot(N, L);
    float ndotl = clamp((rawNdotL + wrap) / (1.0 + wrap), 0.0, 1.0);
    float shadow = ndotl > 0.0 ? sampleShadowPCF(vShadowCoord, max(rawNdotL, 0.0)) : 1.0;

    vec3 F0 = mix(vec3(0.042), albedo, metallic);
    vec3 diffuseColor = albedo * (1.0 - metallic * 0.58);

    vec3 H = normalize(L + V);
    float ndoth = clamp(dot(N, H), 0.0, 1.0);
    float vdoth = clamp(dot(V, H), 0.0, 1.0);
    float omv = 1.0 - vdoth;
    float omv2 = omv * omv;
    vec3 fresnel = F0 + (1.0 - F0) * (omv2 * omv2 * omv);
    float specD = ggxDistribution(ndoth, roughness);
    vec3 sunSpec = fresnel * (specD * 0.34);

    // Día: sol industrial nítido · Amanecer/Atardecer (`uTwilight`): luz dorada cálida rasante · Noche: oscuridad profunda Factorio
    float twi = clamp(uTwilight, 0.0, 1.0) * (1.0 - night * 0.85);
    vec3 daySun = mix(vec3(3.15, 2.94, 2.62), vec3(3.55, 1.98, 0.92), twi);
    vec3 daySky = mix(vec3(0.24, 0.29, 0.38), vec3(0.24, 0.19, 0.23), twi);
    vec3 dayGnd = mix(vec3(0.11, 0.10, 0.095), vec3(0.12, 0.078, 0.058), twi);

    vec3 sunRadiance = mix(daySun, vec3(0.055, 0.075, 0.125), night);
    vec3 skyAmb = mix(daySky, vec3(0.105, 0.119, 0.145), night);
    vec3 groundAmb = mix(dayGnd, vec3(0.044, 0.047, 0.055), night);
    float hemi = N.z * 0.5 + 0.5;

    // Reflejo de cúpula celeste en aceros, chapas estriadas y lingotes
    vec3 R = reflect(-V, N);
    float skyUp = clamp(R.z * 0.5 + 0.5, 0.0, 1.0);
    vec3 envRefl = mix(groundAmb, skyAmb * mix(1.95, 1.35, night), skyUp) * F0 * (1.0 - roughness * 0.52);
    vec3 ambient = mix(groundAmb, skyAmb, hemi) * diffuseColor + envRefl;

    // Contraluz fría de borde desde el Noroeste para separar planos mecánicos en sombra
    vec3 rimDir = normalize(vec3(-0.65, -0.42, 0.45));
    float rimNdotL = max(dot(N, rimDir), 0.0);
    ambient += mix(vec3(0.14, 0.18, 0.25), vec3(0.036, 0.049, 0.072), night) * rimNdotL * (diffuseColor + F0 * 0.45);

    // Oclusión ambiental de contacto pesada en la base de las máquinas (`z = 0..0.26`)
    float contactAO = (vMat >= 0.18)
        ? mix(0.56, 1.0, smoothstep(0.0, 0.26, abs(vWorldPos.z)))
        : 1.0;
    float shadowFactor = mix(mix(0.25, 0.35, night), 1.0, shadow);
    vec3 color = ambient * cavityAO * contactAO + (diffuseColor + sunSpec) * sunRadiance * ndotl * shadowFactor;

    // 5a) CONO ÓPTICO REAL DE LA LINTERNA DEL INGENIERO (estilo Factorio / Satisfactory `B`)
    if (uFlashDir.w > 0.01) {
        vec3 toFrag = vWorldPos - uFlashPos;
        float fDist = length(toFrag);
        if (fDist > 0.04 && fDist < 19.5) {
            vec3 fRay = toFrag / fDist;
            vec3 aim = normalize(uFlashDir.xyz);
            float spotCos = dot(fRay, aim);
            // Haz halógeno doble: núcleo proyectado largo + penumbra periférica + luz corta en botas
            float innerCone = smoothstep(0.805, 0.955, spotCos);
            float outerSpill = smoothstep(0.580, 0.820, spotCos) * 0.24;
            float bootLantern = smoothstep(2.40, 0.15, fDist) * 0.18;
            float rangeFade = clamp(1.0 - fDist / 19.5, 0.0, 1.0);
            float atten = (rangeFade * rangeFade) / (1.0 + 0.042 * fDist * fDist);

            float fNdotL = max(dot(N, -fRay), 0.0);
            vec3 fH = normalize(-fRay + V);
            float fNdoth = clamp(dot(N, fH), 0.0, 1.0);
            float fSpec = (fNdoth > 0.0005)
                ? pow(fNdoth, mix(18.0, 72.0, 1.0 - roughness)) * (0.35 + 0.65 * metallic)
                : 0.0;
            vec3 halogen = vec3(1.00, 0.94, 0.84);
            float beamPower = ((innerCone + outerSpill) * 14.5 + bootLantern * 3.4) * atten * uFlashDir.w;
            color += (diffuseColor * fNdotL + F0 * fSpec * 1.35) * halogen * beamPower;
        }
    }

    // 5b) Luces puntuales físicas de fábrica (alto horno 2×2, faros de mineros, silos, baliza SOS EV-07)
    float pointBoost = mix(1.05, 2.35, night);
    for (int i = 0; i < 24; ++i) {
        if (i >= uLightCount) {
            break;
        }
        vec4 lp = uLights[i * 2];
        vec4 lc = uLights[i * 2 + 1];
        vec3 toL = lp.xyz - vWorldPos;
        float distanceSquared = dot(toL,toL);
        float rad = max(lp.w, 0.1);
        // Most fragments are outside a point light. Test squared radius first;
        // preserve the exact radial falloff inside, avoid unnecessary roots.
        if (distanceSquared < rad*rad) {
            float dist = sqrt(distanceSquared);
            vec3 lDir = toL / max(dist, 0.001);
            float fall = clamp(1.0 - dist / rad, 0.0, 1.0);
            float atten = fall * fall;
            float pNdotL = max(dot(N, lDir), 0.0);
            vec3 pH = normalize(lDir + V);
            float ndotp = clamp(dot(N, pH), 0.0, 1.0);
            float pSpec = (ndotp > 0.0005)
                ? pow(ndotp, mix(14.0, 56.0, 1.0 - roughness)) * (0.30 + 0.70 * metallic)
                : 0.0;
            color += (diffuseColor * pNdotL + F0 * pSpec) * lc.rgb * (lc.w * atten * pointBoost);
        }
    }

    // Bruma relativa a la cámara: no oscurecer fábricas por alejarse del origen.
    float outDist = length(vWorldPos.xy - uEyePos.xy);
    float fogAmt = smoothstep(38.0, 100.0, outDist) * 0.55;
    vec3 horizonHaze = mix(vec3(0.080, 0.075, 0.063), vec3(0.009, 0.012, 0.018), night);
    color = mix(color, horizonHaze, fogAmt);

    // 7) Tonemapping fílmico ACES con contraste industrial nítido
    color = clamp(color * 1.14, vec3(0.0), vec3(64.0));
    vec3 mapped = (color * (2.51 * color + 0.03)) / (color * (2.43 * color + 0.59) + 0.14);
    fragColor = vec4(pow(max(clamp(mapped, 0.0, 1.0), vec3(0.0005)), vec3(1.0 / 2.2)), 1.0);
}
