/* What a visit's walk report reads of the server's words: nothing moving until one tells the player at a speed, the
   path from then, the replays counted before and after. */

#include <math.h>
#include <string.h>

#include "test_check.h"
#include "unit_test.h"
#include "walk_report.h"

static MorkView word(uint64_t tick, float z, float speed)
{
    MorkView view = { .state = MorkConnState_Connected, .session = MorkSessionState_Open };
    view.player = (MorkPlayer){ .tick = tick, .grounded = 1, .velocity = { 0.0f, 0.0f, speed } };
    view.player.told_position = (MorkPosition){ .chunk = { 0, 0, 1 }, .offset = { 1.0f, 2.0f, z } };
    return view;
}

static bool says(const char *text, const char *wanted)
{
    return strstr(text, wanted) != nullptr;
}

void walk_report_checks(void)
{
    WalkReport report = {};
    MorkView view = word(1, 1.0f, 0.0f);
    view.prediction.counts = (MorkPredictionCounts){ .eligible = 4, .comparable = 3, .seeds = 1, .steps = 10 };
    walk_report_observe(&report, &view);
    walk_report_observe(&report, &view);
    check(!report.moving && report.path_metres == 0.0, "a player at rest is not moving, whatever words come");

    /* A word of an older tick, or of none, is read as none. */
    MorkView none = word(0, 5.0f, 9.0f);
    walk_report_observe(&report, &none);
    check(!report.moving, "no word of the player is no movement");

    /* The first moving word starts the path, and the counts from before it are the stationary part's. */
    view = word(2, 1.2f, 5.0f);
    view.prediction.counts = (MorkPredictionCounts){ .eligible = 5, .comparable = 4, .seeds = 1, .steps = 12 };
    walk_report_observe(&report, &view);
    check(report.moving && report.moving_from_tick == 1 && report.before.eligible == 4,
          "the first moving word starts the moving part from the word and counts before it");
    check(fabs(report.path_metres - 0.2) < 1e-6, "its own step is the first of the path: %f m", report.path_metres);

    /* The same tick twice is one word; the next adds its step, across a chunk edge too. */
    walk_report_observe(&report, &view);
    view = word(3, 1.5f, 5.0f);
    view.prediction.counts = (MorkPredictionCounts){ .eligible = 9, .comparable = 7, .corrections = 2, .seeds = 1, .steps = 30,
                                                     .steps_high_water = 6, .distance_max = 0.25f };
    view.prediction.rtt_ns = 104000000;
    view.prediction.lead_ticks = 4;
    walk_report_observe(&report, &view);
    MorkView across = word(4, 0.5f, 5.0f);
    across.player.told_position.chunk[2] = 2;
    across.prediction = view.prediction;
    walk_report_observe(&report, &across);
    check(fabs(report.path_metres - (0.2 + 0.3 + 7.0)) < 1e-4 && report.moving_words == 3,
          "each new word's step is added, across a chunk: %f m, %llu words", report.path_metres,
          (unsigned long long)report.moving_words);

    char text[WALK_REPORT_TEXT];
    size_t length = walk_report_text(&report, text, sizeof text);
    check(length == strlen(text) && length > 0, "the text fits and says how long it is");
    check(says(text, "walk moving: path 7.500 m over 3 ticks (3 words), eligible 5, comparable 4, corrected 2"),
          "the moving part is what was counted from the first moving word on:\n%s", text);
    check(says(text, "steps 20, steps at most 6 for one base, the visit's largest correction 0.250000 m, round trip 104 ms, "
                     "inputs 4 ticks ahead (0 clipped)"),
          "its steps and the visit's own figures follow:\n%s", text);
    check(says(text, "walk stationary: eligible 4, comparable 3, corrected 0"), "the stationary part is what was counted before:\n%s", text);

    /* The world session and connection end: the core zeroes prediction while keeping the last heard
       player tick. Neither a closed connection nor an absent/ending session overwrites what was read. */
    MorkView ending = word(4, 0.5f, 5.0f);
    ending.session = MorkSessionState_Ending;
    walk_report_observe(&report, &ending);
    MorkView closed = word(4, 0.5f, 5.0f);
    closed.state = MorkConnState_Closed;
    closed.session = MorkSessionState_Absent;
    walk_report_observe(&report, &closed);
    MorkView ended = { .state = MorkConnState_Connected, .session = MorkSessionState_Open };
    walk_report_observe(&report, &ended);
    check(walk_report_text(&report, text, sizeof text) > 0 && says(text, "eligible 5, comparable 4, corrected 2")
              && says(text, "steps 20, steps at most 6"),
          "the report keeps the last the walk was read in the open world for:\n%s", text);

    /* A run that never moved reports the whole count as stationary and no moving figure but zeroes. */
    WalkReport idle = {};
    MorkView stood = word(1, 1.0f, 0.0f);
    stood.prediction.counts = (MorkPredictionCounts){ .eligible = 8, .comparable = 6 };
    walk_report_observe(&idle, &stood);
    length = walk_report_text(&idle, text, sizeof text);
    check(length > 0 && says(text, "walk moving: path 0.000 m over 0 ticks (0 words), eligible 0, comparable 0")
              && says(text, "walk stationary: eligible 8, comparable 6"),
          "a player that never moved has no moving counts:\n%s", text);

    char small[16];
    check(walk_report_text(&idle, small, sizeof small) == 0, "text that does not fit is none, not a part");

    MorkBuildCounts builds = {
        .sent = 14,
        .judged_landed = 10,
        .judged_denied = { 1, 2 },
        .unjudged_crowded = 1,
        .outcomes_landed = 9,
        .outcomes_denied = { 1, 1, 1 },
        .outcomes_unstored = 1,
        .outcomes_dropped = 0,
        .outcomes_refused = 1,
        .mispredicted_denied = { 0, 1 },
        .mispredicted_landed = 1,
        .rollbacks = 2,
        .missed = 0,
        .shown_slots_high_water = 3,
        .shown_slot_waits = 4,
        .shown_slot_wait_ns_total = 1250000,
        .shown_slot_wait_ns_max = 500000,
        .overlay_jobs = 11,
        .shown_remeshes = 29,
    };
    char builds_text[WALK_REPORT_BUILDS_TEXT];
    length = walk_report_builds_text(&builds, builds_text, sizeof builds_text);
    check(length == strlen(builds_text) && length > 0, "the builds summary fits and says how long it is");
    check(says(builds_text, "builds predicted: sent 14, judged 10 landed / 3 denied / 1 unjudged, "
                            "outcomes 9 landed / 3 denied / 1 unstored / 0 dropped / 1 refused, "
                            "rollbacks 2, mispredicted 2, missed 0, overlays 11, remeshes 29, "
                            "slots peak 3, waits 4 (total 1250 us, max 500 us)\n"),
          "the builds summary prints every predicted-build counter:\n%s", builds_text);
    check(walk_report_builds_text(&builds, small, sizeof small) == 0,
          "builds summary that does not fit is none, not a part");

    /* Worst-case UINT64_MAX / UINT32_MAX values fit in WALK_REPORT_BUILDS_TEXT and saturate sums. */
    MorkBuildCounts maxed = {
        .sent = UINT64_MAX,
        .judged_landed = UINT64_MAX,
        .judged_denied = { UINT64_MAX, UINT64_MAX },
        .unjudged_fallback = UINT64_MAX,
        .unjudged_unready = UINT64_MAX,
        .outcomes_landed = UINT64_MAX,
        .outcomes_denied = { UINT64_MAX, UINT64_MAX },
        .outcomes_unstored = UINT64_MAX,
        .outcomes_dropped = UINT64_MAX,
        .outcomes_refused = UINT64_MAX,
        .mispredicted_denied = { UINT64_MAX, UINT64_MAX },
        .mispredicted_landed = UINT64_MAX,
        .rollbacks = UINT64_MAX,
        .missed = UINT64_MAX,
        .shown_slots_high_water = UINT32_MAX,
        .shown_slot_waits = UINT64_MAX,
        .shown_slot_wait_ns_total = UINT64_MAX,
        .shown_slot_wait_ns_max = UINT64_MAX,
        .overlay_jobs = UINT64_MAX,
        .shown_remeshes = UINT64_MAX,
    };
    length = walk_report_builds_text(&maxed, builds_text, sizeof builds_text);
    check(length == strlen(builds_text) && length > 0 && length < sizeof builds_text,
          "worst-case builds summary fits in WALK_REPORT_BUILDS_TEXT (length %zu)", length);
    check(says(builds_text, "judged 18446744073709551615 landed / 18446744073709551615 denied / "
                            "18446744073709551615 unjudged")
              && says(builds_text, "mispredicted 18446744073709551615"),
          "worst-case builds summary saturates sums instead of wrapping:\n%s", builds_text);
}
