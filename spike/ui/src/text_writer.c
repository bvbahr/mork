#include "text_writer.h"

#include <stdio.h>
#include <string.h>

enum { STEPS_PER_BYTE = 4 };

static const char ELLIPSIS[] = "...";

bool text_writer_begin(TextWriter *w, char *out, size_t size) {
    if (size < sizeof ELLIPSIS) {
        if (size > 0) out[0] = '\0';
        return false;
    }
    *w = (TextWriter){.out = out, .room = size - sizeof ELLIPSIS, .steps = size * STEPS_PER_BYTE};
    return true;
}

void text_writer_end(TextWriter *w) {
    if (w->cut) {
        memcpy(w->out + w->used, ELLIPSIS, sizeof ELLIPSIS - 1);
        w->used += sizeof ELLIPSIS - 1;
    }
    w->out[w->used] = '\0';
}

void text_put(TextWriter *w, const char *text, size_t length) {
    if (w->cut) return;
    size_t fits = length < w->room - w->used ? length : w->room - w->used;
    memcpy(w->out + w->used, text, fits);
    w->used += fits;
    if (fits < length) w->cut = true;
}

void text_put_c(TextWriter *w, const char *text) {
    text_put(w, text, strlen(text));
}

bool text_step(TextWriter *w) {
    if (w->steps == 0) w->cut = true;
    if (w->cut) return false;
    w->steps--;
    return true;
}

void text_put_quoted(TextWriter *w, const uint8_t *bytes, int32_t length) {
    text_put_c(w, "\"");
    for (int32_t i = 0; i < length && !w->cut; i++) {
        uint8_t c = bytes[i];
        char escaped[5];
        if (c == '"' || c == '\\') {
            snprintf(escaped, sizeof escaped, "\\%c", c);
        } else if (c < 0x20 || c == 0x7f) {
            snprintf(escaped, sizeof escaped, "\\x%02x", c);
        } else {
            escaped[0] = (char)c;
            escaped[1] = '\0';
        }
        text_put_c(w, escaped);
    }
    text_put_c(w, "\"");
}
