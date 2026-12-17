#ifndef MORK_CLIENT_ADMISSION_H
#define MORK_CLIENT_ADMISSION_H

#include "mork_core.h"

/* What the client does at a join's content stage with the server it is joining, judged on the actor slots the server
   announces against the most the client draws (the spec's `remote_actors`). */
typedef enum {
    /* Decline the join for the slots, before any content is held. */
    ADMISSION_REFUSE_ACTORS,
    /* Load the server's content in place of the client's own. */
    ADMISSION_HOLD_CONTENT,
    /* Ask for a seat: the content held is the server's. */
    ADMISSION_JOIN,
} Admission;

/* The stage's decision. A client that draws none of the server's actors (`most` 0: headless, no assets) is never
   refused for them; one that draws up to `most` refuses a server announcing more, whatever content it holds, so that
   no actor the server tells of is left undrawn. `content_held` is whether the client holds the content the server
   announces. */
Admission admission_for_stage(uint32_t announced, uint32_t most, bool content_held);

/* Whether a crowd of `crowd` beside `most` of the server's actors is a table the core takes (MORK_MAX_DRAWN_ACTORS). */
bool admission_table_fits(uint32_t crowd, uint32_t most);

#endif
