/* What shader_discards finds of a stage's text: a discard in live code, none where a conditional
   leaves it out, the stage's own definitions deciding which branch is live, and no answer where the
   conditionals are past what it resolves (unit_test.h). */

#include "shader_discards.h"
#include "test_check.h"
#include "unit_test.h"

static const char *const NAMES[] = { "never", "discards", "unknown" };

/* Fails unless `source` is found `expected`. */
static void check_stage(const char *what, const char *source, ShaderDiscards expected)
{
    ShaderDiscards found = shader_discards(source);
    check(found == expected, "%s: %s, not %s", what, NAMES[found], NAMES[expected]);
}

void shader_discards_checks(void)
{
    check_stage("no discard", "#version 430\nvoid main() {\n  frag = vec4(1.0);\n}\n", SHADER_DISCARDS_NEVER);
    check_stage("a discard", "void main() {\n  if (cut()) {\n    discard;\n  }\n}", SHADER_DISCARDS);
    check_stage("a discard under a name never defined",
                "#ifdef LADDERS\n  discard;\n#endif\n", SHADER_DISCARDS_NEVER);
    check_stage("a discard under a name defined first",
                "#version 430\n#define LADDERS\n#ifdef LADDERS\n  discard;\n#endif\n", SHADER_DISCARDS);
    check_stage("a name defined only after the discard's conditional",
                "#ifdef LADDERS\n  discard;\n#endif\n#define LADDERS\n", SHADER_DISCARDS_NEVER);
    check_stage("a stray definition among a stage's own lines",
                "#version 430\nconst float OPEN = 3.0;\n  #  define LADDERS\n#ifdef LADDERS\n  discard;\n#endif\n",
                SHADER_DISCARDS);
    check_stage("a discard in the other branch",
                "#ifdef LADDERS\n  return 1;\n#else\n  discard;\n#endif\n", SHADER_DISCARDS);
    check_stage("a discard under #ifndef of a defined name",
                "#define LADDERS\n#ifndef LADDERS\n  discard;\n#endif\n", SHADER_DISCARDS_NEVER);
    check_stage("a definition inside a branch left out",
                "#ifdef CHECK_LIGHT\n#define LADDERS\n#endif\n#ifdef LADDERS\n  discard;\n#endif\n",
                SHADER_DISCARDS_NEVER);
    check_stage("an undefined name",
                "#define LADDERS\n#undef LADDERS\n#ifdef LADDERS\n  discard;\n#endif\n", SHADER_DISCARDS_NEVER);
    check_stage("nested conditionals, the outer left out",
                "#ifdef A\n#ifndef B\n  discard;\n#else\n  discard;\n#endif\n#endif\n", SHADER_DISCARDS_NEVER);
    check_stage("nested conditionals, the inner's other branch live",
                "#define A\n#define B\n#ifdef A\n#ifndef B\n  x;\n#else\n  discard;\n#endif\n#endif\n",
                SHADER_DISCARDS);
    check_stage("a word that only holds discard", "  bool discarded = false;\n  undiscard();\n",
                SHADER_DISCARDS_NEVER);
    check_stage("a discard in a line comment", "  x = 1.0; // discard here\n", SHADER_DISCARDS_NEVER);
    check_stage("an #if", "#if LADDERS > 0\n  discard;\n#endif\n", SHADER_DISCARDS_UNKNOWN);
    check_stage("an #elif", "#ifdef A\n  x;\n#elif B\n  discard;\n#endif\n", SHADER_DISCARDS_UNKNOWN);
    check_stage("an unclosed conditional", "#ifdef A\n  discard;\n", SHADER_DISCARDS_UNKNOWN);
    check_stage("an #endif with none open", "  x;\n#endif\n", SHADER_DISCARDS_UNKNOWN);
    check_stage("a second #else", "#ifdef A\n#else\n#else\n#endif\n", SHADER_DISCARDS_UNKNOWN);
}
