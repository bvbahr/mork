#include "sky.h"

/* Thousandths of a level, as the core gives the sky's (MorkSky::level_thousandths). */
constexpr float LEVEL_THOUSANDTHS = 1000.0f;

SkyUniforms sky_uniforms(const MorkSky *sky, uint32_t max_light)
{
    const float *colour = sky->sky_colour, *light = sky->light_colour;
    float share = (float)sky->level_thousandths / (LEVEL_THOUSANDTHS * (float)max_light);
    return (SkyUniforms){
        .sky = { colour[0], colour[1], colour[2], share },
        .sky_light = { light[0], light[1], light[2], 0.0f },
    };
}
