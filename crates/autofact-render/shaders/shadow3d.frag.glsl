flat in vec3 vCargoClip;
in vec2 vCargoWorld;
// Fragment shader mínimo para shadow-map de profundidad (compatible OpenGL 3.3 Core y WebGL2).
void main() {
#ifndef AUTOFACT_NATIVE_CLIP
    // WebGL2 lacks core clip-distance support: portable fragment fallback.
    if(dot(vCargoWorld,vCargoClip.xy)<vCargoClip.z) discard;
#endif
}
