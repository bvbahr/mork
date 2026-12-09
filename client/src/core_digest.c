#include "core_digest.h"

#include <stdio.h>

#include "mork_core.h"

bool core_agrees(void)
{
    MorkResult agreed = mork_core_check_digest(MORK_API_DIGEST);
    if (agreed != MorkResult_Ok) {
        fprintf(stderr, "the core's header carries a different digest from this program's (result %u)\n",
                (unsigned)agreed);
        return false;
    }
    return true;
}
