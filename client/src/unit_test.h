#ifndef MORK_CLIENT_UNIT_TEST_H
#define MORK_CLIENT_UNIT_TEST_H

/* The client's C tests that need no display and no server, in one binary in every build (unit-test,
   unit_test_main.c); the UI host's are ui-test's. A subject adds its checks function here, its file
   and its sources to unit_sources in scripts/build.sh, and its call to main. */

/* Counts one check, and says why when it fails: returns `ok`. */
[[gnu::format(printf, 2, 3)]] bool unit_check(bool ok, const char *format, ...);

/* The `display:` line display_report prints for an X server (display_line_test.c). */
void display_line_checks(void);

#endif
