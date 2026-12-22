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
    float sky_floor = (float)sky->floor_thousandths / LEVEL_THOUSANDTHS;
    return (SkyUniforms){
        .sky = { colour[0], colour[1], colour[2], share },
        .sky_light = { light[0], light[1], light[2], sky_floor },
    };
}

LightCurve light_curve(const MorkViewSettings *view, float own)
{
    return (LightCurve){ { view->light_exponent, own, (float)view->max_light, 0.0f } };
}

Fog see_to(const MorkViewSettings *view, uint32_t seen_m, float fog_start_m, Camera *camera)
{
    float end_m = (float)seen_m;
    camera->far = end_m;
    return (Fog){ { fog_start_m, end_m, view->fog_to_sky, 0.0f } };
}
