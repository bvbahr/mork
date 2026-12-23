#ifndef MORK_CLIENT_BUDGET_H
#define MORK_CLIENT_BUDGET_H

#include <stdint.h>

#include "mork_core.h"

/* The client's memory budget (D-CBCY4M2MH23FPM7A), held over the blocks it lends the core and the UI host and its
   own arrays of the actors: of its memory that grows with what it is asked to see, all but the terrain's arrays,
   which a session's plan counts beside its block. report.h keeps the ledger of them. */
typedef struct Budget {
    uint64_t bytes;
    /* What the blocks frozen now take of it. */
    uint64_t frozen_bytes;
} Budget;

/* The larger of `policy`'s floor and its share of `system_bytes` of memory: the floor when the system's memory is
   unknown, given as 0. */
uint64_t budget_bytes(const MorkMemoryBudget *policy, uint64_t system_bytes);

/* What the blocks frozen leave of the budget: the most the next one may take. */
uint64_t budget_left(const Budget *budget);

#endif
