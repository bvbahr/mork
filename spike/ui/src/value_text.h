#ifndef VALUE_TEXT_H
#define VALUE_TEXT_H

#include <stddef.h>

#include "janet.h"

// Writes a script value as Janet source text into `out`, for logs and intents, at a cost bounded
// by `size` whatever the value: a shared subtree prints at each visit but every visit spends
// output or steps, so a DAG or a sparse giant table stops at the budget. A cut value ends in "...".
// Allocates nothing in Janet, so it is safe on a VM near its memory cap.
void value_text(Janet value, char *out, size_t size);

#endif
