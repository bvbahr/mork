#include "budget.h"

uint64_t budget_bytes(const MorkMemoryBudget *policy, uint64_t system_bytes)
{
    uint64_t floor = (uint64_t)policy->floor_mib << 20;
    uint64_t share = (uint64_t)((double)system_bytes * (double)policy->system_share);
    return share > floor ? share : floor;
}

uint64_t budget_left(const Budget *budget)
{
    return budget->bytes > budget->frozen_bytes ? budget->bytes - budget->frozen_bytes : 0;
}
