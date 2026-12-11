#ifndef MORK_CLIENT_CORE_DIGEST_H
#define MORK_CLIENT_CORE_DIGEST_H

/* Whether the core this program is linked with was built beside a header that carries the digest the
   program's own carries. A call that passes a struct the header lays out is sound only then, so every
   program on the core (both clients and ui-test) asks it before any other call; the core refuses
   those calls until it has agreed. False, after saying why on stderr, when they differ. */
bool core_agrees(void);

#endif
