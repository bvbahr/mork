/* The squares' watch over made-up figures (unit_test.h): a frame is filed by what the core said of it, and a
   border crossed is told once. */

#include "squares_watch.h"
#include "test_check.h"
#include "unit_test.h"

static void a_frame_is_filed_by_what_it_was_and_a_crossing_told_once(void)
{
    static SquaresWatch watch;
    watch = (SquaresWatch){};
    MorkPosition player = { .chunk = { -6, 0, -1 } };
    MorkSquareStats stats = {};
    check(squares_watch_frame(&watch, &stats, &player), "the first square is told");
    squares_watch_interval(&watch, 2'050'000);
    stats.making = 1;
    check(!squares_watch_frame(&watch, &stats, &player), "the same square is not");
    squares_watch_interval(&watch, 8'000'000);
    stats.making = 0;
    stats.let_go = 3;
    player.chunk[2] = 0;
    check(squares_watch_frame(&watch, &stats, &player) && watch.square[1] == 0 && watch.square[0] == -1,
          "the border is crossed: %d, %d", (int)watch.square[0], (int)watch.square[1]);
    check(watch.making && watch.letting && watch.let_go == 3, "the pump a making ends in is of it too");
    squares_watch_interval(&watch, 300'000'000);
    squares_watch_frame(&watch, &stats, &player);
    check(!watch.making && !watch.letting, "and the next is of neither");
    check(watch.other.frames == 1 && watch.made.frames == 2 && watch.let.frames == 1 && watch.both == 1,
          "filed: %u, %u, %u, %u", (unsigned)watch.other.frames, (unsigned)watch.made.frames,
          (unsigned)watch.let.frames, (unsigned)watch.both);
    bool past = true;
    check(spread_at(&watch.other, 990, &past) == 2100 && !past && spread_at(&watch.made, 500, &past) == 8100,
          "to a step: %llu, %llu", (unsigned long long)spread_at(&watch.other, 990, &past),
          (unsigned long long)spread_at(&watch.made, 500, &past));
    check(spread_at(&watch.made, 990, &past) == 99900 && past,
          "past the last step only where it begins is told: %llu",
          (unsigned long long)spread_at(&watch.made, 990, &past));
}

static void a_frame_in_the_step_before_the_last_is_not_past_it(void)
{
    static SquaresWatch watch;
    watch = (SquaresWatch){};
    squares_watch_interval(&watch, 99'850'000);
    bool past = true;
    uint64_t at = spread_at(&watch.other, 990, &past);
    check(at == 99900 && !past, "%llu, past %d", (unsigned long long)at, (int)past);
}

void squares_watch_checks(void)
{
    a_frame_is_filed_by_what_it_was_and_a_crossing_told_once();
    a_frame_in_the_step_before_the_last_is_not_past_it();
}
