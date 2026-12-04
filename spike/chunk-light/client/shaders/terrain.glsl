// Terrain: chunk quads pulled from one storage buffer of pages, drawn in one call per pass.
// The client prepends `#version 430` and one of VERTEX, FRAGMENT (the camera pass) or
// SHADOW_VERTEX, SHADOW_FRAGMENT (the flashlight's depth pass).
//
// Positions are camera-relative (D-NSOU4ADVCOQXUYOB): a page's chunk minus the camera's chunk
// is an exact integer, then one float step adds the corner and subtracts the camera's offset.
//
// The light level drawn is never below the sim's at the same point: the corner light is the
// brightest open voxel around the corner (so at least the voxel in front, which the sim reads),
// sky scales by the same level without rounding down, and the flashlight term is the sim's
// formula without rounding down, its shadow test leaning towards lit.

#define EDGE 16
#define PAGE_QUADS 32

const vec3 NORMALS[6] = vec3[6](vec3(-1, 0, 0), vec3(1, 0, 0), vec3(0, -1, 0), vec3(0, 1, 0), vec3(0, 0, -1), vec3(0, 0, 1));

#if defined(VERTEX) || defined(SHADOW_VERTEX)

// Each page's chunk (xyz) and how many of its quads are live (w).
layout(std430, binding = 0) readonly buffer Vertices { uvec2 vertices[]; };
layout(std430, binding = 1) readonly buffer Pages { ivec4 pages[]; };
// The pages this pass draws, culled by the client.
layout(std430, binding = 2) readonly buffer Visible { uint visible[]; };

// Corners of a quad's two triangles.
const int CORNERS[6] = int[6](0, 1, 2, 0, 2, 3);

uniform mat4 view_proj;
uniform ivec4 camera_chunk;
// xyz: the camera's offset in its chunk; w: where this pass's list starts in `visible`.
uniform vec4 camera_offset;

#ifdef VERTEX
out vec3 v_rel;
out vec2 v_light;
out float v_ao;
flat out uint v_face;
flat out uint v_block;
#endif

void main() {
    int quad = gl_VertexID / 6;
    uint page = visible[uint(camera_offset.w) + uint(quad / PAGE_QUADS)];
    ivec4 cq = pages[page];
    int in_page = quad % PAGE_QUADS;
    if (in_page >= cq.w) {
        // Past the page's live quads: off screen, so the triangle is dropped.
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }
    uvec2 v = vertices[(page * PAGE_QUADS + uint(in_page)) * 4u + uint(CORNERS[gl_VertexID % 6])];
    vec3 local = vec3(v.x & 0xffu, (v.x >> 8) & 0xffu, (v.x >> 16) & 0xffu);
    vec3 rel = vec3((cq.xyz - camera_chunk.xyz) * EDGE) + local - camera_offset.xyz;
    gl_Position = view_proj * vec4(rel, 1.0);
#ifdef VERTEX
    v_rel = rel;
    v_face = v.x >> 24;
    v_block = v.y & 0xffffu;
    uint light = (v.y >> 16) & 0xffu;
    v_light = vec2(float(light >> 4), float(light & 15u));
    v_ao = float(v.y >> 24);
#endif
}

#endif

#ifdef FRAGMENT

uniform mat4 light_view_proj;
// rgb: sky light's colour; a: sky level 0..15.
uniform vec4 sky;
// rgb: fog colour in open sky; a: the distance fog hides all, where streaming ends.
uniform vec4 fog;
// xyz: flashlight origin, camera-relative; w: range in voxels.
uniform vec4 cone_origin;
// xyz: flashlight direction; w: cosine of the sim's half angle.
uniform vec4 cone_dir;
// x: flashlight level (0 when off); y: shadow map texel size; z: 1 for the light check output.
uniform vec4 params;
// rgb: albedo per block id; a: 1 for blocks that glow.
uniform vec4 looks[16];

uniform sampler2DShadow shadow_map;

in vec3 v_rel;
in vec2 v_light;
in float v_ao;
flat in uint v_face;
flat in uint v_block;

layout(location = 0) out vec4 out_colour;
// The light check: the shading point, camera-relative, and the face + 1 (0 where nothing is).
layout(location = 1) out vec4 out_point;

const float FACE_SHADE[6] = float[6](0.8, 0.8, 0.55, 1.0, 0.9, 0.9);
const vec3 BLOCK_LIGHT = vec3(1.0, 0.78, 0.5);
const vec3 FLASHLIGHT = vec3(1.0, 0.96, 0.88);
// Past the sim's cone the beam fades over this much cosine, brighter than the sim, never darker.
const float CONE_SOFT_EDGE = 0.04;
// Fog sets in at this fraction of its full distance.
const float FOG_START = 0.55;

// Light level to linear intensity: zero stays black, so a cave with no source is pitch black.
float intensity(float level) {
    return pow(clamp(level / 15.0, 0.0, 1.0), 1.6);
}

// Whether the flashlight reaches `p`: lit if any of the 3x3 neighbouring shadow-map samples says
// so, so a texel straddling an occluder's edge never darkens what the sim's ray finds clear.
float flashlight_visibility(vec3 p) {
    vec4 clip = light_view_proj * vec4(p, 1.0);
    vec3 ndc = clip.xyz / clip.w;
    if (clip.w <= 0.0 || any(greaterThan(abs(ndc), vec3(1.0)))) {
        return 1.0;
    }
    vec3 uvz = ndc * 0.5 + 0.5;
    float lit = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            vec2 uv = uvz.xy + vec2(x, y) * params.y;
            lit = max(lit, texture(shadow_map, vec3(uv, uvz.z - 0.0005)));
        }
    }
    return lit > 0.0 ? 1.0 : 0.0;
}

// The flashlight level at `p`: the sim's linear falloff, unrounded, within its cone.
float flashlight_level(vec3 p) {
    if (params.x <= 0.0) {
        return 0.0;
    }
    vec3 d = p - cone_origin.xyz;
    float distance = length(d);
    if (distance >= cone_origin.w) {
        return 0.0;
    }
    float along = dot(d, cone_dir.xyz) / max(distance, 1e-4);
    float inside = smoothstep(cone_dir.w - CONE_SOFT_EDGE, cone_dir.w, along);
    if (inside <= 0.0) {
        return 0.0;
    }
    return (params.x * (1.0 - distance / cone_origin.w) + 0.5) * inside * flashlight_visibility(p);
}

void main() {
    vec3 normal = NORMALS[v_face];
    // The middle of the open voxel in front of the face: where the sim reads this face's light.
    vec3 p = v_rel + 0.5 * normal;
    float sky_level = v_light.x * sky.a / 15.0;
    float block_level = v_light.y;
    float cone_level = flashlight_level(p);
    out_point = vec4(p, float(v_face) + 1.0);

    if (params.z > 0.0) {
        out_colour = vec4(max(max(sky_level, block_level), cone_level), sky_level, block_level, cone_level);
        return;
    }
    vec4 look = looks[v_block];
    vec3 light = sky.rgb * intensity(sky_level) + BLOCK_LIGHT * intensity(block_level) + FLASHLIGHT * intensity(cone_level);
    float shade = FACE_SHADE[v_face] * (0.55 + 0.15 * v_ao);
    vec3 colour = look.rgb * light * shade + look.rgb * look.a;
    // Fog takes the sky's colour where the sky reaches, and black where it does not.
    float f = smoothstep(FOG_START * fog.a, fog.a, length(v_rel));
    colour = mix(colour, fog.rgb * intensity(sky_level), f);
    out_colour = vec4(pow(colour, vec3(1.0 / 2.2)), 1.0);
}

#endif

#ifdef SHADOW_FRAGMENT

void main() {}

#endif
