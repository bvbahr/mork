#include "admission.h"
#include "mork_core.h"
#include "test_check.h"
#include "unit_test.h"

static void check_stage(void)
{
    for (int held = 0; held <= 1; held++) {
        Admission over = admission_for_stage(257, 256, held);
        check(over == ADMISSION_REFUSE_ACTORS, "a server past the most is refused, whether or not its content is held");
        check(admission_for_stage(1000000, 1, held) == ADMISSION_REFUSE_ACTORS, "far past the most is refused");
        check(admission_for_stage(0, 0, held) == (held ? ADMISSION_JOIN : ADMISSION_HOLD_CONTENT),
              "a server announcing no actor is joined");
    }
    check(admission_for_stage(256, 256, true) == ADMISSION_JOIN, "a server at the most is joined");
    check(admission_for_stage(256, 256, false) == ADMISSION_HOLD_CONTENT, "at the most, its content is held first");
    check(admission_for_stage(255, 256, true) == ADMISSION_JOIN, "a server under the most is joined");
    check(admission_for_stage(56, 256, false) == ADMISSION_HOLD_CONTENT, "under the most, its content is held first");
    check(admission_for_stage(1, 0, false) == ADMISSION_HOLD_CONTENT, "a client that draws none is never refused");
    check(admission_for_stage(UINT32_MAX, 0, true) == ADMISSION_JOIN, "however many the server announces");
}

static void check_table(void)
{
    check(admission_table_fits(0, 0), "no actor fits");
    check(admission_table_fits(3840, 256), "the crowd and the most at the limit fit");
    check(!admission_table_fits(3841, 256), "one past the limit is refused");
    check(admission_table_fits(MORK_MAX_DRAWN_ACTORS, 0), "a crowd alone at the limit fits");
    check(!admission_table_fits(MORK_MAX_DRAWN_ACTORS + 1, 0), "a crowd alone past it is refused");
    check(!admission_table_fits(UINT32_MAX, 1), "an overflowing sum is refused");
}

void admission_checks(void)
{
    check_stage();
    check_table();
}
