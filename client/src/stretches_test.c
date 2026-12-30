/* The stretches of a shuttling walk over a made-up one (unit_test.h): a frame counts where the walk stands,
   over its budget when longer than it, and a stretch or a leg left starts another. */

#include "stretches.h"
#include "test_check.h"
#include "unit_test.h"

static void frames_count_in_the_stretch_and_leg_the_walk_stands_in(void)
{
    Stretches stretches = { .over_ns = 1000 };
    Walk walk = { .shuttle_way = { 0.0f, 1.0f } };
    stretches_frame(&stretches, &walk, 5000, 1);
    check(!stretches.open, "a walk that does not shuttle counts nothing");
    walk.shuttling = true;
    walk.along_m = 1.0f;
    stretches_frame(&stretches, &walk, 900, 2);
    stretches_frame(&stretches, &walk, 3000, 3);
    check(stretches.frames == 2 && stretches.over == 1 && stretches.worst_ns == 3000,
          "two frames, one over, the worst kept: %u, %u, %llu", (unsigned)stretches.frames, (unsigned)stretches.over,
          (unsigned long long)stretches.worst_ns);
    walk.along_m = STRETCH_M + 1.0f;
    stretches_frame(&stretches, &walk, 800, 4);
    check(stretches.at == 1 && stretches.frames == 1 && stretches.over == 0, "the next stretch begins anew");
    walk.leg = 1;
    stretches_frame(&stretches, &walk, 800, 5);
    check(stretches.leg == 1 && stretches.frames == 1, "so does the next leg over the same place");
    stretches_end(&stretches);
    check(!stretches.open, "the end closes the last");
}

void stretches_checks(void)
{
    frames_count_in_the_stretch_and_leg_the_walk_stands_in();
}
