#include "shader_discards.h"

#include <string.h>

/* More than any stage the client assembles defines or nests: the look study names each row of its tune
   (look_tune.h). */
enum { MOST_NAMES = 160, NAME_BYTES = 64, DEEPEST = 8 };

typedef struct {
    char names[MOST_NAMES][NAME_BYTES];
    int count;
} Defined;

/* Whether `byte` may be part of a GLSL name, whose letters are ASCII. */
static bool in_name(char byte)
{
    return (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z') || (byte >= '0' && byte <= '9')
        || byte == '_';
}

/* The GLSL name at `at`, `*length` bytes long. */
static const char *name_at(const char *at, const char *end, size_t *length)
{
    while (at < end && (*at == ' ' || *at == '\t')) {
        at++;
    }
    const char *start = at;
    while (at < end && in_name(*at)) {
        at++;
    }
    *length = (size_t)(at - start);
    return start;
}

static int find(const Defined *defined, const char *name, size_t length)
{
    for (int i = 0; i < defined->count; i++) {
        if (strlen(defined->names[i]) == length && memcmp(defined->names[i], name, length) == 0) {
            return i;
        }
    }
    return -1;
}

/* Whether the directive at `line` is `word`, followed by its operands. */
static bool directive_is(const char *line, const char *end, const char *word, const char **operands)
{
    size_t length = strlen(word);
    if ((size_t)(end - line) < length || memcmp(line, word, length) != 0) {
        return false;
    }
    const char *after = line + length;
    if (after < end && in_name(*after)) {
        return false;
    }
    *operands = after;
    return true;
}

/* Whether the code `line` to `end` holds `discard` as a word, before any line comment. */
static bool holds_discard(const char *line, const char *end)
{
    const char *comment = line;
    while (comment + 1 < end && !(comment[0] == '/' && comment[1] == '/')) {
        comment++;
    }
    if (comment + 1 < end) {
        end = comment;
    }
    const char *word = "discard";
    size_t length = strlen(word);
    for (const char *at = line; (size_t)(end - at) >= length; at++) {
        bool starts = at == line || !in_name(at[-1]);
        bool ends = at + length == end || !in_name(at[length]);
        if (starts && ends && memcmp(at, word, length) == 0) {
            return true;
        }
    }
    return false;
}

ShaderDiscards shader_discards(const char *source)
{
    Defined defined = { .count = 0 };
    /* Each open conditional's branch: whether it is taken, and whether its `#else` is seen. */
    bool taken[DEEPEST], in_else[DEEPEST];
    int depth = 0;
    /* How many of the open conditionals are taken, from the outermost: all, while code is live. */
    int live = 0;
    bool discards = false;
    for (const char *line = source; *line != '\0';) {
        const char *end = strchr(line, '\n');
        if (end == nullptr) {
            end = line + strlen(line);
        }
        const char *at = line;
        while (at < end && (*at == ' ' || *at == '\t')) {
            at++;
        }
        const char *operands = nullptr;
        size_t length = 0;
        if (at < end && *at == '#') {
            const char *directive = at + 1;
            while (directive < end && (*directive == ' ' || *directive == '\t')) {
                directive++;
            }
            bool code_live = live == depth;
            bool ifdef = directive_is(directive, end, "ifdef", &operands);
            if (ifdef || directive_is(directive, end, "ifndef", &operands)) {
                if (depth == DEEPEST) {
                    return SHADER_DISCARDS_UNKNOWN;
                }
                const char *name = name_at(operands, end, &length);
                bool holds = find(&defined, name, length) >= 0;
                taken[depth] = ifdef == holds;
                in_else[depth] = false;
                if (code_live && taken[depth]) {
                    live++;
                }
                depth++;
            } else if (directive_is(directive, end, "else", &operands)) {
                if (depth == 0 || in_else[depth - 1]) {
                    return SHADER_DISCARDS_UNKNOWN;
                }
                bool outer_live = live >= depth - 1;
                if (outer_live && taken[depth - 1]) {
                    live--;
                }
                taken[depth - 1] = !taken[depth - 1];
                in_else[depth - 1] = true;
                if (outer_live && taken[depth - 1]) {
                    live++;
                }
            } else if (directive_is(directive, end, "endif", &operands)) {
                if (depth == 0) {
                    return SHADER_DISCARDS_UNKNOWN;
                }
                if (live == depth) {
                    live--;
                }
                depth--;
            } else if (directive_is(directive, end, "if", &operands)
                       || directive_is(directive, end, "elif", &operands)) {
                return SHADER_DISCARDS_UNKNOWN;
            } else if (code_live && directive_is(directive, end, "define", &operands)) {
                const char *name = name_at(operands, end, &length);
                if (find(&defined, name, length) < 0) {
                    if (defined.count == MOST_NAMES || length >= NAME_BYTES) {
                        return SHADER_DISCARDS_UNKNOWN;
                    }
                    memcpy(defined.names[defined.count], name, length);
                    defined.names[defined.count][length] = '\0';
                    defined.count++;
                }
            } else if (code_live && directive_is(directive, end, "undef", &operands)) {
                const char *name = name_at(operands, end, &length);
                int found = find(&defined, name, length);
                if (found >= 0) {
                    defined.count--;
                    if (found != defined.count) {
                        memcpy(defined.names[found], defined.names[defined.count], NAME_BYTES);
                    }
                }
            }
        } else if (live == depth && holds_discard(at, end)) {
            discards = true;
        }
        line = *end == '\0' ? end : end + 1;
    }
    if (depth != 0) {
        return SHADER_DISCARDS_UNKNOWN;
    }
    return discards ? SHADER_DISCARDS : SHADER_DISCARDS_NEVER;
}
