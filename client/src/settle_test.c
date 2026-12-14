#include "settle.h"
#include "test_check.h"
#include "unit_test.h"

static MorkView settled_view(void)
{
    MorkView view = {};
    view.world.near_chunks = 64;
    view.world.near_meshed = 64;
    view.world.view_distance_chunks = 564;
    view.world.view_distance_meshed = 564;
    view.prediction.live = 1;
    return view;
}

void settle_checks(void)
{
    MorkView view = settled_view();
    check(settle_view_settled(&view, true, true), "settled when every condition holds");

    MorkView coarse_pending = settled_view();
    coarse_pending.world.view_distance_meshed = 563;
    check(!settle_view_settled(&coarse_pending, true, true), "not settled while coarse chunks remain unmeshed");

    MorkView not_live = settled_view();
    not_live.prediction.live = 0;
    check(!settle_view_settled(&not_live, true, true), "not settled while prediction replay is not live");

    check(!settle_view_settled(&view, false, true), "not settled before near_meshed latches");
    check(!settle_view_settled(&view, true, false), "not settled before playable latches");

    MorkView underflow_guard = settled_view();
    underflow_guard.world.near_meshed = 70;
    underflow_guard.world.view_distance_meshed = 60;
    check(!settle_view_settled(&underflow_guard, true, true),
          "not settled (and no wrap) when view_distance_meshed < near_meshed");

    MorkView near_edited = settled_view();
    near_edited.world.near_meshed = 50;
    near_edited.world.view_distance_meshed = 550;
    check(settle_view_settled(&near_edited, true, true),
          "settled when near chunks are un-meshed by edits after near_meshed latched");
}
