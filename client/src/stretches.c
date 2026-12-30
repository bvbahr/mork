#include "stretches.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>

void stretches_end(Stretches *stretches)
{
    if (!stretches->open) {
        return;
    }
    stretches->open = false;
    int32_t from_m = stretches->at * (int32_t)STRETCH_M;
    printf("stretch: leg %" PRIu32 " along %" PRId32 " to %" PRId32 " m, z %.1f m, at %.1f s: %" PRIu32
           " frames, %" PRIu32 " over %" PRIu64 " us, worst %" PRIu64 " us",
           stretches->leg, from_m, from_m + (int32_t)STRETCH_M, (double)stretches->z_m,
           (double)(stretches->entered_ns - stretches->began_ns) / 1e9, stretches->frames, stretches->over,
           stretches->over_ns / 1000, stretches->worst_ns / 1000);
    if (stretches->marked) {
        printf("; a square made in %" PRIu32 " frames, %" PRIu64 " chunks let go", stretches->made, stretches->let_go);
    }
    printf("\n");
}

void stretches_mark(Stretches *stretches, bool making, uint64_t let_go)
{
    if (!stretches->open) {
        return;
    }
    stretches->marked = true;
    stretches->made += making ? 1 : 0;
    stretches->let_go += let_go;
}

void stretches_frame(Stretches *stretches, const Walk *walk, uint64_t interval_ns, uint64_t now_ns)
{
    if (stretches->over_ns == 0 || !walk->shuttling) {
        return;
    }
    int32_t at = (int32_t)floorf(walk->along_m / STRETCH_M);
    if (!stretches->open || at != stretches->at || walk->leg != stretches->leg) {
        stretches_end(stretches);
        if (stretches->began_ns == 0) {
            stretches->began_ns = now_ns;
        }
        float from_z_m = (float)(walk->shuttle_from.chunk[2] * 8) + walk->shuttle_from.offset[2];
        stretches->open = true;
        stretches->leg = walk->leg;
        stretches->at = at;
        stretches->entered_ns = now_ns;
        stretches->z_m = from_z_m + walk->along_m * walk->shuttle_way[1];
        stretches->frames = 0;
        stretches->over = 0;
        stretches->worst_ns = 0;
        stretches->made = 0;
        stretches->let_go = 0;
    }
    stretches->frames++;
    stretches->over += interval_ns > stretches->over_ns ? 1 : 0;
    stretches->worst_ns = interval_ns > stretches->worst_ns ? interval_ns : stretches->worst_ns;
}
