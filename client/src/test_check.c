/* The checks of a test binary (test_check.h). */

#include "test_check.h"

#include <stdarg.h>
#include <stdio.h>

static int checks;
static int failures;

bool check(bool ok, const char *format, ...)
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

int check_summary(const char *name, const char *more)
{
    printf("%s: %d checks, %d failed%s\n", name, checks, failures, more);
    return failures == 0 ? 0 : 1;
}
