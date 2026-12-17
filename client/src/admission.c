#include "admission.h"

#include <stdckdint.h>

#include "mork_core.h"

Admission admission_for_stage(uint32_t announced, uint32_t most, bool content_held)
{
    if (most > 0 && announced > most) {
        return ADMISSION_REFUSE_ACTORS;
    }
    return content_held ? ADMISSION_JOIN : ADMISSION_HOLD_CONTENT;
}

bool admission_table_fits(uint32_t crowd, uint32_t most)
{
    uint32_t declared;
    return !ckd_add(&declared, crowd, most) && declared <= MORK_MAX_DRAWN_ACTORS;
}
