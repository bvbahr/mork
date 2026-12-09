/* The client's unit tests, headless, in every build (unit_test.h):
     unit-test
   each subject's checks in turn, then one summary line. */

#include <stdarg.h>
#include <stdio.h>

#include "unit_test.h"

static int checks;
static int failures;

bool unit_check(bool ok, const char *format, ...)
{
    checks++;
    if (!ok) {
        failures++;
        va_list args;
        va_start(args, format);
        printf("FAIL: ");
        vprintf(format, args);
        printf("\n");
        va_end(args);
    }
    return ok;
}

int main(void)
{
    display_line_checks();
    printf("unit-test: %d checks, %d failed\n", checks, failures);
    return failures == 0 ? 0 : 1;
}
