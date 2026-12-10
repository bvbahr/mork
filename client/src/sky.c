#include "sky.h"

#include <math.h>

/* Thousandths of a level, as the core gives the sky's (MorkSky::level_thousandths). */
constexpr float LEVEL_THOUSANDTHS = 1000.0f;

float linear(float colour)
{
    return powf(colour, SKY_GAMMA);
}

SkyUniforms sky_uniforms(const MorkSky *sky, uint32_t max_light)
{
    const float *colour = sky->sky_colour, *light = sky->light_colour;
    float share = (float)sky->level_thousandths / (LEVEL_THOUSANDTHS * (float)max_light);
    return (SkyUniforms){
        .sky = { colour[0], colour[1], colour[2], share },
        .sky_light = { linear(light[0]), linear(light[1]), linear(light[2]), 0.0f },
    };
}

LightCurve light_curve(const MorkViewSettings *view, float own)
{
    return (LightCurve){ { log2f(view->light_falloff), view->light_floor, own, (float)view->max_light } };
}
