#include "look_tune.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "sky.h"

static const struct {
    const char *name;
    TuneKind kind;
    double palettes[2];
} ROWS[LOOK_TUNES] = {
#define X(name, kind, warm, cold) { #name, kind, { warm, cold } },
    LOOK_TUNES_TABLE(X)
#undef X
};

static void set(float out[4], TuneKind kind, double value)
{
    memset(out, 0, 4 * sizeof *out);
    if (kind == NUMBER) {
        out[0] = (float)value;
        return;
    }
    uint32_t hex = (uint32_t)value;
    for (int c = 0; c < 3; c++) {
        float encoded = (float)(hex >> (16 - 8 * c) & 255) / 255;
        out[c] = kind == LINEAR ? linear(encoded) : encoded;
    }
}

bool look_tune_take(LookTuneValues out, bool cold, const char *overrides)
{
    for (int row = 0; row < LOOK_TUNES; row++) {
        set(out[row], ROWS[row].kind, ROWS[row].palettes[cold]);
    }
    bool known = true;
    while (overrides != nullptr && *overrides != '\0') {
        size_t length = strcspn(overrides, ","), name = strcspn(overrides, "=,");
        bool found = false;
        for (int row = 0; row < LOOK_TUNES && name < length; row++) {
            if (strlen(ROWS[row].name) == name && memcmp(ROWS[row].name, overrides, name) == 0) {
                const char *value = overrides + name + 1;
                found = true;
                set(out[row], ROWS[row].kind,
                    *value == '#' ? (double)strtoul(value + 1, nullptr, 16) : strtod(value, nullptr));
            }
        }
        if (!found && length > 0) {
            fprintf(stderr, "look: the tune has no %.*s\n", (int)length, overrides);
            known = false;
        }
        overrides += length;
        overrides += *overrides == ',';
    }
    return known;
}

const char *look_tune_glsl(void)
{
    static char text[LOOK_TUNES * 64 + 64];
    if (text[0] == '\0') {
        int at = snprintf(text, sizeof text, "uniform vec4 look_tune[%d];\n", LOOK_TUNES);
        for (int row = 0; row < LOOK_TUNES; row++) {
            at += snprintf(text + at, sizeof text - (size_t)at, "#define T_%s look_tune[%d].%s\n", ROWS[row].name, row,
                           ROWS[row].kind == NUMBER ? "x" : "rgb");
        }
    }
    return text;
}
