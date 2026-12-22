#include "sky.h"
#include "test_check.h"
#include "unit_test.h"

void sky_checks(void)
{
    const MorkViewSettings view = { .fog_start = 0.625f, .fog_to_sky = 0.5f };
    Camera camera = {};
    Fog base = see_to(&view, 128, &camera);
    check(base.fog[0] == 80.0f && base.fog[1] == 128.0f && base.fog[2] == 0.5f && camera.far == 128.0f,
          "at the base's 128 m the fog runs from 80 m to 128 m, where the view ends");
    Fog shortened = see_to(&view, 16, &camera);
    check(shortened.fog[0] == 10.0f && shortened.fog[1] == 16.0f && camera.far == 16.0f,
          "a shortened view shortens the fog and the far plane with it");
}
