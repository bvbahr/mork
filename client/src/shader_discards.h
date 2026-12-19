#ifndef MORK_CLIENT_SHADER_DISCARDS_H
#define MORK_CLIENT_SHADER_DISCARDS_H

/* Whether a GLSL stage, as the client assembles it, can discard: a fragment stage that can keeps the
   GPU from writing depth before it shades, for every fragment it draws, so the terrain keeps the
   discard to the ladders' pipeline alone (terrain.c). Read off the stage's whole text the way its
   compiler reads it, so that the answer is the assembled stage's and not its sources' spelling;
   apart from the GPU, so that it is tested without a display (unit-test). */
typedef enum {
    SHADER_DISCARDS_NEVER,
    SHADER_DISCARDS,
    /* The stage holds a conditional this does not resolve (`#if`, `#elif`), more names or deeper
       conditionals than it keeps, or conditionals that do not close: an answer would be a guess. */
    SHADER_DISCARDS_UNKNOWN,
} ShaderDiscards;

/* Whether `source`, a stage's whole text, keeps a `discard` statement once its `#ifdef`, `#ifndef`,
   `#else` and `#endif` are resolved against the names its own `#define` and `#undef` lines set
   before them. Line comments are passed over. */
ShaderDiscards shader_discards(const char *source);

#endif
