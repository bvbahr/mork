#ifndef MORK_CLIENT_SETTLE_H
#define MORK_CLIENT_SETTLE_H

#include "mork_core.h"

/* Whether a visit's view has settled so a scripted builder may begin building and a settled
   window may open. Coarse meshing drains the join's worker backlog and is untouched by edits
   at reach, `near_meshed` latches once so edit remeshes do not hold the gate shut, `playable`
   holds a set with no coarse chunks until every chunk is held, and a live replay avoids opening
   inside a join fallback. */
bool settle_view_settled(const MorkView *view, bool near_meshed, bool playable);

#endif
