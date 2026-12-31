/* The client's unit tests, headless, in every build (unit_test.h):
     unit-test
   each subject's checks in turn, then one summary line. */

#include "test_check.h"
#include "unit_test.h"

int main(void)
{
    display_line_checks();
    visit_log_checks();
    admission_checks();
    kit_keys_checks();
    panels_checks();
    figures_checks();
    mouse_checks();
    press_hold_checks();
    walk_checks();
    stretches_checks();
    squares_watch_checks();
    dig_checks();
    terrain_cull_checks();
    actors_cull_checks();
    actors_scene_checks();
    beam_exposure_checks();
    settle_checks();
    shader_discards_checks();
    gl_needs_checks();
    budget_checks();
    sky_checks();
    daylight_checks();
    dome_checks();
    haze_checks();
    tone_checks();
    block_mark_checks();
    gpu_errors_checks();
    visit_checks();
    crack_pattern_checks();
    plants_scene_checks();
    return check_summary("unit-test", "");
}
