#include "budget.h"
#include "platform.h"
#include "test_check.h"
#include "unit_test.h"

void budget_checks(void)
{
    constexpr uint64_t GIB = (uint64_t)1 << 30;
    MorkMemoryBudget policy = { .floor_mib = 2048, .system_share = 0.125f };
    check(budget_bytes(&policy, 8 * GIB) == 2 * GIB, "a small machine has the floor");
    check(budget_bytes(&policy, 16 * GIB) == 2 * GIB, "where the share is the floor");
    check(budget_bytes(&policy, 64 * GIB) == 8 * GIB, "a large machine has its share");
    check(budget_bytes(&policy, 0) == 2 * GIB, "an unknown memory leaves the floor");

    Budget budget = { .bytes = 100, .frozen_bytes = 40 };
    check(budget_left(&budget) == 60, "what is frozen is not left");
    budget.frozen_bytes = 101;
    check(budget_left(&budget) == 0, "nothing is left past the budget");

    uint64_t system = 0;
    check(system_memory_bytes(&system) && system > 0, "the system says how much memory it has");
}
