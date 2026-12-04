// Ray-Tracer 3D Dimétrico (`45°`) en Tiempo Real del Exo-Ingeniero Pionero de Autofact:
// Traje espacial de frontera estilo Satisfactory/Factorio con 18 piezas 3D articuladas:
// botas magnéticas, grebas, muslos, cinturón, peto naranja pionero con arnés, mochila de soporte vital
// con doble tanque + antena oscilante, hombreras, brazos articulados, rifle constructor de plasma y casco con visor dorado-cian.
layout(location = 0) out vec4 gAlbedo;
layout(location = 1) out vec4 gNormal;

in vec2 vLocal;
uniform vec4 uEngPose;  // x, y, angle, walk_phase
uniform vec2 uEngExtra; // speed_norm, sim_time

float hitSphere(vec3 ro, vec3 rd, vec3 c, float r, out vec3 nrm) {
    vec3 oc = ro - c;
    float b = dot(oc, rd);
    float det = b * b - dot(oc, oc) + r * r;
    if (det < 0.0) { nrm = vec3(0.0); return 1e9; }
    float t = -b - sqrt(det);
    if (t < 0.0) { nrm = vec3(0.0); return 1e9; }
    nrm = normalize((ro + rd * t) - c);
    return t;
}

float hitCapsule(vec3 ro, vec3 rd, vec3 pa, vec3 pb, float r, out vec3 nrm) {
    vec3 ba = pb - pa;
    vec3 oa = ro - pa;
    float baba = dot(ba, ba);
    float bard = dot(ba, rd);
    float baoa = dot(ba, oa);
    float rdoa = dot(rd, oa);
    float oaoa = dot(oa, oa);
    float a = baba - bard * bard;
    float b = baba * rdoa - baoa * bard;
    float c = baba * oaoa - baoa * baoa - r * r * baba;
    float h = b * b - a * c;
    if (h >= 0.0) {
        float t = (-b - sqrt(h)) / max(a, 1e-6);
        float y = baoa + t * bard;
        if (y > 0.0 && y < baba && t > 0.0) {
            vec3 hp = ro + rd * t;
            vec3 proj = pa + ba * (y / baba);
            nrm = normalize(hp - proj);
            return t;
        }
        vec3 oc = (y <= 0.0) ? oa : (ro - pb);
        b = dot(rd, oc);
        c = dot(oc, oc) - r * r;
        h = b * b - c;
        if (h > 0.0) {
            t = -b - sqrt(h);
            if (t > 0.0) {
                vec3 capC = (y <= 0.0) ? pa : pb;
                nrm = normalize((ro + rd * t) - capC);
                return t;
            }
        }
    }
    nrm = vec3(0.0);
    return 1e9;
}

void addPart(
    float t, vec3 n, vec3 col, float mat,
    inout float bestT, inout vec3 bestN, inout vec3 bestCol, inout float bestMat
) {
    if (t < bestT) {
        bestT = t;
        bestN = n;
        bestCol = col;
        bestMat = mat;
    }
}

void main() {
    float ang = uEngPose.z;
    float phase = uEngPose.w;
    float spd = uEngExtra.x;
    float time = uEngExtra.y;

    vec2 fwd = vec2(cos(ang), sin(ang));
    vec2 right = vec2(-fwd.y, fwd.x);
    vec3 F = vec3(fwd, 0.0);
    vec3 R = vec3(right, 0.0);
    vec3 U = vec3(0.0, 0.0, 1.0);

    // Mismo rayo dimétrico 45° (`OBLIQUE_K = 0.62`) que el horneador 3D de máquinas!
    float obliqueK = 0.62;
    float zStart = 3.2;
    vec3 ro = vec3(vLocal.x, vLocal.y + obliqueK * zStart, zStart);
    vec3 rd = normalize(vec3(0.0, -obliqueK, -1.0));

    float stride = sin(phase) * 0.34 * spd;
    float liftL = max(0.0, cos(phase)) * 0.14 * spd;
    float liftR = max(0.0, -cos(phase)) * 0.14 * spd;
    float bob = abs(sin(phase)) * 0.065 * spd + sin(time * 2.6) * 0.018 * (1.0 - spd);
    float lean = 0.11 * spd;

    float bestT = 1e9;
    vec3 bestN = vec3(0.0, 0.0, 1.0);
    vec3 bestCol = vec3(0.0);
    float bestMat = 0.25;
    vec3 n;
    float t;

    vec3 cDarkSuit = vec3(0.14, 0.17, 0.22);
    vec3 cSteel    = vec3(0.38, 0.44, 0.52);
    vec3 cOrange   = vec3(0.90, 0.46, 0.11);
    vec3 cWhite    = vec3(0.84, 0.88, 0.92);
    vec3 cCopper   = vec3(0.80, 0.45, 0.24);
    vec3 cVisor    = vec3(0.95, 0.72, 0.22);
    vec3 cCyan     = vec3(0.22, 0.95, 1.00);

    // 1) Pierna y bota magnética izquierda
    vec3 hipL  = -R * 0.20 + U * (0.78 + bob);
    vec3 kneeL = -R * 0.21 + F * (stride * 0.55 + 0.05) + U * (0.44 + liftL * 0.6);
    vec3 footL = -R * 0.20 + F * stride + U * (0.11 + liftL);
    t = hitCapsule(ro, rd, hipL, kneeL, 0.125, n);
    addPart(t, n, cDarkSuit, 0.24, bestT, bestN, bestCol, bestMat);
    t = hitCapsule(ro, rd, kneeL, footL, 0.115, n);
    addPart(t, n, cOrange, 0.30, bestT, bestN, bestCol, bestMat);
    t = hitCapsule(ro, rd, footL - F * 0.04, footL + F * 0.13, 0.125, n);
    addPart(t, n, cSteel, 0.42, bestT, bestN, bestCol, bestMat);

    // 2) Pierna y bota magnética derecha
    vec3 hipR  = R * 0.20 + U * (0.78 + bob);
    vec3 kneeR = R * 0.21 + F * (-stride * 0.55 + 0.05) + U * (0.44 + liftR * 0.6);
    vec3 footR = R * 0.20 - F * stride + U * (0.11 + liftR);
    t = hitCapsule(ro, rd, hipR, kneeR, 0.125, n);
    addPart(t, n, cDarkSuit, 0.24, bestT, bestN, bestCol, bestMat);
    t = hitCapsule(ro, rd, kneeR, footR, 0.115, n);
    addPart(t, n, cOrange, 0.30, bestT, bestN, bestCol, bestMat);
    t = hitCapsule(ro, rd, footR - F * 0.04, footR + F * 0.13, 0.125, n);
    addPart(t, n, cSteel, 0.42, bestT, bestN, bestCol, bestMat);

    // 3) Cinturón táctico + Pelvis + Peto blindado Pionero
    vec3 pelvis = U * (0.84 + bob) + F * (lean * 0.3);
    vec3 chest  = U * (1.24 + bob) + F * lean;
    t = hitCapsule(ro, rd, pelvis - R * 0.10, pelvis + R * 0.10, 0.24, n);
    addPart(t, n, cDarkSuit, 0.28, bestT, bestN, bestCol, bestMat);
    // Hebilla/bolsas de cobre en el cinturón
    t = hitSphere(ro, rd, pelvis + R * 0.24, 0.09, n);
    addPart(t, n, cCopper, 0.45, bestT, bestN, bestCol, bestMat);

    // Torso blindado naranja pionero + núcleo pectoral cian
    t = hitCapsule(ro, rd, pelvis + U * 0.10, chest, 0.275, n);
    addPart(t, n, cOrange, 0.30, bestT, bestN, bestCol, bestMat);
    t = hitSphere(ro, rd, chest + F * 0.23 - U * 0.03, 0.085, n);
    addPart(t, n, cCyan, 0.94, bestT, bestN, bestCol, bestMat);

    // 4) Mochila dorsal de soporte vital con doble cilindro criogénico + antena de socorro
    vec3 packBase = chest - F * 0.26 - U * 0.16;
    vec3 packTop  = chest - F * 0.24 + U * 0.14;
    t = hitCapsule(ro, rd, packBase - R * 0.12, packTop - R * 0.12, 0.115, n);
    addPart(t, n, cWhite, 0.36, bestT, bestN, bestCol, bestMat);
    t = hitCapsule(ro, rd, packBase + R * 0.12, packTop + R * 0.12, 0.115, n);
    addPart(t, n, cWhite, 0.36, bestT, bestN, bestCol, bestMat);
    t = hitSphere(ro, rd, packTop + U * 0.03, 0.065, n);
    addPart(t, n, cCyan, 0.92, bestT, bestN, bestCol, bestMat);

    // Antena flexible oscilando con la carrera
    vec3 antBase = packTop - R * 0.13 + U * 0.08;
    vec3 antTip  = antBase + U * 0.52 - F * (0.14 * spd + sin(time * 6.0) * 0.04);
    t = hitCapsule(ro, rd, antBase, antTip, 0.024, n);
    addPart(t, n, cSteel, 0.45, bestT, bestN, bestCol, bestMat);
    t = hitSphere(ro, rd, antTip, 0.042, n);
    addPart(t, n, vec3(1.0, 0.68, 0.16), 0.95, bestT, bestN, bestCol, bestMat);

    // 5) Hombreras + Brazos articulados sosteniendo el Rifle Constructor de Plasma
    float armSwing = -stride * 0.35;
    vec3 shL = chest - R * 0.31 + U * 0.04;
    vec3 shR = chest + R * 0.31 + U * 0.04;
    t = hitSphere(ro, rd, shL, 0.135, n);
    addPart(t, n, cWhite, 0.34, bestT, bestN, bestCol, bestMat);
    t = hitSphere(ro, rd, shR, 0.135, n);
    addPart(t, n, cWhite, 0.34, bestT, bestN, bestCol, bestMat);

    vec3 handR = chest + R * 0.24 + F * (0.34 + armSwing * 0.4) - U * 0.12;
    vec3 handL = chest + R * 0.04 + F * (0.48 + armSwing * 0.4) - U * 0.10;
    t = hitCapsule(ro, rd, shR, handR, 0.095, n);
    addPart(t, n, cDarkSuit, 0.26, bestT, bestN, bestCol, bestMat);
    t = hitCapsule(ro, rd, shL, handL, 0.092, n);
    addPart(t, n, cDarkSuit, 0.26, bestT, bestN, bestCol, bestMat);

    // Rifle Constructor de Plasma (culata + bobina de cobre + boca emisora cian)
    vec3 gunBack = handR - F * 0.08;
    vec3 gunMuz  = handR + F * 0.56 - R * 0.05;
    t = hitCapsule(ro, rd, gunBack, gunMuz, 0.082, n);
    addPart(t, n, cSteel, 0.46, bestT, bestN, bestCol, bestMat);
    t = hitCapsule(ro, rd, gunBack + F * 0.18, gunBack + F * 0.36, 0.096, n);
    addPart(t, n, cCopper, 0.48, bestT, bestN, bestCol, bestMat);
    t = hitSphere(ro, rd, gunMuz + F * 0.04, 0.072, n);
    addPart(t, n, cCyan, 0.96, bestT, bestN, bestCol, bestMat);

    // 6) Casco aeroespacial completo con anillo de cuello y gran visor reflectante dorado-cian
    vec3 headC = chest + U * 0.36 + F * 0.04;
    t = hitCapsule(ro, rd, chest + U * 0.16, headC, 0.18, n);
    addPart(t, n, cSteel, 0.42, bestT, bestN, bestCol, bestMat);
    t = hitSphere(ro, rd, headC, 0.265, n);
    addPart(t, n, cWhite, 0.36, bestT, bestN, bestCol, bestMat);
    // Cresta naranja pionera sobre el casco
    t = hitCapsule(ro, rd, headC - F * 0.12 + U * 0.20, headC + F * 0.10 + U * 0.21, 0.075, n);
    addPart(t, n, cOrange, 0.32, bestT, bestN, bestCol, bestMat);
    // Visor panorámico curvo dicroico (oro espacial con destello cian en los bordes)
    t = hitCapsule(ro, rd, headC + F * 0.14 - R * 0.10, headC + F * 0.14 + R * 0.10, 0.145, n);
    if (t < bestT) {
        bestT = t;
        bestN = n;
        float fres = pow(1.0 - max(0.0, n.z), 2.0);
        bestCol = mix(cVisor, cCyan, fres * 0.55);
        bestMat = 0.62;
    }

    if (bestT < 1e8) {
        vec3 hitP = ro + rd * bestT;
        // Oclusión suave en partes bajas cercanas a las botas
        float ao = mix(0.68, 1.0, clamp(hitP.z / 0.9, 0.0, 1.0));
        gAlbedo = vec4(bestCol * ao, 1.0);
        gNormal = vec4(bestN * 0.5 + 0.5, bestMat);
        return;
    }

    discard;
}
