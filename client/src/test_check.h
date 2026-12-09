#ifndef MORK_CLIENT_TEST_CHECK_H
#define MORK_CLIENT_TEST_CHECK_H

/* The checks of a test binary, ui-test's and unit-test's: each counted, each failure said. */

/* Counts one check, and says why on a `FAIL: ` line when it fails: returns `ok`. */
[[gnu::format(printf, 2, 3)]] bool check(bool ok, const char *format, ...);

/* Prints the binary's summary, `<name>: <n> checks, <m> failed<more>`, and returns its exit status:
   0 when no check failed, else 1. */
int check_summary(const char *name, const char *more);

#endif
