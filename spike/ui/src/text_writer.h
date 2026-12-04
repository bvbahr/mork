#ifndef TEXT_WRITER_H
#define TEXT_WRITER_H

// What the printers of script values (value_text, value_text_luau) share: a bounded buffer that
// stops taking text, and notes that it was cut, once it or its step budget is spent. The cost of
// printing is then bounded by the buffer whatever the value: a shared subtree prints at each visit
// but every visit spends output or steps, so a DAG or a sparse giant table stops at the budget.

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

enum { TEXT_WRITER_MAX_DEPTH = 16 };

typedef struct TextWriter {
    char *out;
    size_t room;   // bytes the text may take, leaving space for the ellipsis and NUL
    size_t used;
    size_t steps;  // values and empty table slots still allowed
    bool cut;
} TextWriter;

// Prepares to write into `out` of `size` bytes; false when there is no room even for an ellipsis,
// the buffer then holding the empty string.
bool text_writer_begin(TextWriter *w, char *out, size_t size);
// Ends the text, with an ellipsis when it was cut.
void text_writer_end(TextWriter *w);

void text_put(TextWriter *w, const char *text, size_t length);
void text_put_c(TextWriter *w, const char *text);
// Spends a step; false once the budget is spent, which cuts the text.
bool text_step(TextWriter *w);
void text_put_quoted(TextWriter *w, const uint8_t *bytes, int32_t length);

#endif
