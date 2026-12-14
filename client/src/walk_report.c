#include "walk_report.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>

#include "platform.h"

/* The metres between two words of where the player is, along the server's own coordinates: chunks of
   MORK_CHUNK_EDGE_METRES apart, then the offsets in them. */
static double metres_between(const MorkPosition *from, const MorkPosition *to)
{
    double sum = 0.0;
    for (int axis = 0; axis < 3; axis++) {
        double along = ((double)to->chunk[axis] - (double)from->chunk[axis]) * (double)MORK_CHUNK_EDGE_METRES
                     + ((double)to->offset[axis] - (double)from->offset[axis]);
        sum += along * along;
    }
    return sqrt(sum);
}

static bool moves(const MorkPlayer *player)
{
    float across = sqrtf(player->velocity[0] * player->velocity[0] + player->velocity[2] * player->velocity[2]);
    return across > MORK_WALK_MOVING_SPEED;
}

static uint64_t sub_sat(uint64_t now, uint64_t before)
{
    return now > before ? now - before : 0;
}

static uint64_t add_sat(uint64_t a, uint64_t b)
{
    return a > UINT64_MAX - b ? UINT64_MAX : a + b;
}

void walk_report_observe(WalkReport *report, const MorkView *view)
{
    const MorkPlayer *player = &view->player;
    /* Only while connected to an open world session with a placed player: ending the session or
       closing the link zeroes `view->prediction` while keeping the last heard `player->tick`. */
    if (view->state != MorkConnState_Connected || view->session != MorkSessionState_Open || player->tick == 0) {
        return;
    }
    if (player->tick <= report->told_tick) {
        report->last = view->prediction;
        return;
    }
    if (!report->moving && moves(player)) {
        report->moving = true;
        report->moving_from_tick = report->told_tick != 0 ? report->told_tick : player->tick;
        report->before = report->last.counts;
    }
    report->last = view->prediction;
    if (report->moving) {
        report->moving_words++;
        if (report->told_tick != 0) {
            report->path_metres += metres_between(&report->told_at, &player->told_position);
        }
    }
    report->told_tick = player->tick;
    report->told_at = player->told_position;
}

/* The counts a part of the visit came to: every counter of `now` less `before`'s. The two that are not
   counts, the largest correction and the most steps one base took, are the visit's. */
static MorkPredictionCounts counted_since(const MorkPredictionCounts *now, const MorkPredictionCounts *before)
{
    MorkPredictionCounts part = *now;
    part.eligible = sub_sat(part.eligible, before->eligible);
    part.seeds = sub_sat(part.seeds, before->seeds);
    part.resets = sub_sat(part.resets, before->resets);
    part.comparable = sub_sat(part.comparable, before->comparable);
    part.corrections = sub_sat(part.corrections, before->corrections);
    part.corrections_on_wire = sub_sat(part.corrections_on_wire, before->corrections_on_wire);
    part.state_corrections = sub_sat(part.state_corrections, before->state_corrections);
    part.unmatched_unshown = sub_sat(part.unmatched_unshown, before->unmatched_unshown);
    part.unmatched_overtaken = sub_sat(part.unmatched_overtaken, before->unmatched_overtaken);
    part.stalls = sub_sat(part.stalls, before->stalls);
    part.fallbacks_entered = sub_sat(part.fallbacks_entered, before->fallbacks_entered);
    part.fallbacks_exited = sub_sat(part.fallbacks_exited, before->fallbacks_exited);
    part.fallback_jumps = sub_sat(part.fallback_jumps, before->fallback_jumps);
    part.ring_overflows = sub_sat(part.ring_overflows, before->ring_overflows);
    part.holes = sub_sat(part.holes, before->holes);
    part.fenced = sub_sat(part.fenced, before->fenced);
    part.too_far = sub_sat(part.too_far, before->too_far);
    part.refusals = sub_sat(part.refusals, before->refusals);
    part.steps = sub_sat(part.steps, before->steps);
    return part;
}

/* Appends one part's counts as a line's body; the length written, which a full buffer cuts short. */
static int counts_text(char *out, size_t capacity, const MorkPredictionCounts *part)
{
    return snprintf(out, capacity,
                    "eligible %" PRIu64 ", comparable %" PRIu64 ", corrected %" PRIu64 " (%" PRIu64
                    " on the wire, %" PRIu64 " state only), unmatched %" PRIu64 " unshown and %" PRIu64
                    " overtaken, stalls %" PRIu64 ", fallbacks %" PRIu64 " entered and %" PRIu64 " left (%" PRIu64
                    " jumps), ring overflows %" PRIu64 ", holes %" PRIu64 ", fenced %" PRIu64 ", too far %" PRIu64
                    ", refusals %" PRIu64 ", seeds %" PRIu64 ", resets %" PRIu64 ", steps %" PRIu64,
                    part->eligible, part->comparable, part->corrections, part->corrections_on_wire,
                    part->state_corrections, part->unmatched_unshown, part->unmatched_overtaken, part->stalls,
                    part->fallbacks_entered, part->fallbacks_exited, part->fallback_jumps, part->ring_overflows,
                    part->holes, part->fenced, part->too_far, part->refusals, part->seeds, part->resets, part->steps);
}

size_t walk_report_text(const WalkReport *report, char *out, size_t capacity)
{
    const MorkPrediction *walk = &report->last;
    MorkPredictionCounts none = {};
    MorkPredictionCounts moving = report->moving ? counted_since(&walk->counts, &report->before) : none;
    MorkPredictionCounts still = report->moving ? report->before : walk->counts;
    uint64_t ticks = report->moving ? sub_sat(report->told_tick, report->moving_from_tick) : 0;
    size_t length = 0;
    int wrote = snprintf(out, capacity, "walk moving: path %.3f m over %" PRIu64 " ticks (%" PRIu64 " words), ",
                         report->path_metres, ticks, report->moving_words);
    if (wrote < 0 || (size_t)wrote >= capacity) {
        return 0;
    }
    length += (size_t)wrote;
    wrote = counts_text(out + length, capacity - length, &moving);
    if (wrote < 0 || (size_t)wrote >= capacity - length) {
        return 0;
    }
    length += (size_t)wrote;
    wrote = snprintf(out + length, capacity - length,
                     ", steps at most %" PRIu32 " for one base, the visit's largest correction %.6f m, round trip %" PRIu64
                     " ms, inputs %" PRIu32 " ticks ahead (%" PRIu64 " clipped)\nwalk stationary: ",
                     walk->counts.steps_high_water, (double)walk->counts.distance_max,
                     walk->rtt_ns / NANOS_PER_MILLI, walk->lead_ticks, walk->clipped);
    if (wrote < 0 || (size_t)wrote >= capacity - length) {
        return 0;
    }
    length += (size_t)wrote;
    wrote = counts_text(out + length, capacity - length, &still);
    if (wrote < 0 || (size_t)wrote >= capacity - length) {
        return 0;
    }
    length += (size_t)wrote;
    wrote = snprintf(out + length, capacity - length, "\n");
    if (wrote < 0 || (size_t)wrote >= capacity - length) {
        return 0;
    }
    return length + (size_t)wrote;
}

size_t walk_report_builds_text(const MorkBuildCounts *builds, char *out, size_t capacity)
{
    uint64_t unjudged = add_sat(
        add_sat(add_sat(builds->unjudged_fallback, builds->unjudged_unready),
                add_sat(builds->unjudged_crowded, builds->unjudged_full_frame)),
        add_sat(builds->unjudged_no_slot, builds->unjudged_table_full));
    uint64_t judged_denied = 0;
    uint64_t outcomes_denied = 0;
    uint64_t mispredicted = builds->mispredicted_landed;
    for (size_t i = 0; i < sizeof builds->judged_denied / sizeof builds->judged_denied[0]; i++) {
        judged_denied = add_sat(judged_denied, builds->judged_denied[i]);
        outcomes_denied = add_sat(outcomes_denied, builds->outcomes_denied[i]);
        mispredicted = add_sat(mispredicted, builds->mispredicted_denied[i]);
    }
    int wrote = snprintf(
        out, capacity,
        "builds predicted: sent %" PRIu64 ", judged %" PRIu64 " landed / %" PRIu64 " denied / %" PRIu64
        " unjudged, outcomes %" PRIu64 " landed / %" PRIu64 " denied / %" PRIu64 " unstored / %" PRIu64
        " dropped / %" PRIu64 " refused, rollbacks %" PRIu64 ", mispredicted %" PRIu64 ", missed %" PRIu64
        ", overlays %" PRIu64 ", remeshes %" PRIu64 ", slots peak %" PRIu32 ", waits %" PRIu64
        " (total %" PRIu64 " us, max %" PRIu64 " us)\n",
        builds->sent, builds->judged_landed, judged_denied, unjudged, builds->outcomes_landed, outcomes_denied,
        builds->outcomes_unstored, builds->outcomes_dropped, builds->outcomes_refused, builds->rollbacks,
        mispredicted, builds->missed, builds->overlay_jobs, builds->shown_remeshes, builds->shown_slots_high_water,
        builds->shown_slot_waits, builds->shown_slot_wait_ns_total / NANOS_PER_MICRO,
        builds->shown_slot_wait_ns_max / NANOS_PER_MICRO);
    if (wrote < 0 || (size_t)wrote >= capacity) {
        return 0;
    }
    return (size_t)wrote;
}
