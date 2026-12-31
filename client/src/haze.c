#include "haze.h"

#include <stddef.h>
#include <string.h>

/* The air of a state: how many metres off it begins, how many more thin what is behind it to a share of 1/e, and how
   steeply. */
typedef struct Air {
    float from;
    float thickness;
    float power;
} Air;

static const Air AIRS[DAYLIGHT_STATES] = {
    [DAYLIGHT_WARM] = { 6.0f, 240.0f, 1.25f },
    [DAYLIGHT_HALFWAY] = { 5.0f, 200.0f, 1.2f },
    [DAYLIGHT_COLD] = { 4.0f, 160.0f, 1.15f },
    /* The look study's (task/look-ground, client/src/look_tune.h). */
    [DAYLIGHT_STUDY] = { 6.0f, 120.0f, 1.25f },
};

/* The share of the view at which the fog begins under the haze. */
constexpr float FOG_FROM = 0.75f;

void haze_put(SkyUniforms *sky, const DaylightLook *look, const DomeUniforms *dome)
{
    static_assert(sizeof sky->dome == sizeof *dome, "the block has room for the dome's colours");
    memcpy(sky->dome, dome, sizeof sky->dome);
    Air air = AIRS[daylight_haze_state(look)];
    sky->air[0] = air.from;
    sky->air[1] = look->clear_air ? 0.0f : 1.0f / air.thickness;
    sky->air[2] = air.power;
    sky->hazed = true;
}

float haze_fog_start(const DaylightLook *look, uint32_t seen_m, float fog_start_m)
{
    return look->haze && daylight_haze_state(look) != DAYLIGHT_STUDY ? FOG_FROM * (float)seen_m : fog_start_m;
}

sg_shader_uniform_block sky_block(bool hazed)
{
    sg_shader_uniform_block block = {
        .stage = SG_SHADERSTAGE_FRAGMENT,
        .size = offsetof(SkyUniforms, dome),
        .glsl_uniforms = {
            [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky" },
            [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky_light" },
        },
    };
    if (hazed) {
        block.size = offsetof(SkyUniforms, hazed);
        block.glsl_uniforms[2] = (sg_glsl_shader_uniform)DOME_UNIFORMS;
        block.glsl_uniforms[3] = (sg_glsl_shader_uniform){ .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "air" };
    }
    return block;
}

sg_range sky_range(const SkyUniforms *sky)
{
    return (sg_range){ sky, sky->hazed ? offsetof(SkyUniforms, hazed) : offsetof(SkyUniforms, dome) };
}
