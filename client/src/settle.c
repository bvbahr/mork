#include "settle.h"

bool settle_view_settled(const MorkView *view, bool near_meshed, bool playable)
{
    if (view == nullptr || !playable || !near_meshed) {
        return false;
    }
    const MorkWorldStats *world = &view->world;
    if (world->view_distance_meshed < world->near_meshed || world->view_distance_chunks < world->near_chunks) {
        return false;
    }
    uint32_t coarse_meshed = world->view_distance_meshed - world->near_meshed;
    uint32_t coarse_chunks = world->view_distance_chunks - world->near_chunks;
    return coarse_meshed >= coarse_chunks && view->prediction.live == 1;
}
