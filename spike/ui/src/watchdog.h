#ifndef WATCHDOG_H
#define WATCHDOG_H

#include <stdbool.h>

// A thread that calls `fire` once if an armed deadline passes before it is disarmed. `fire` runs
// on the watchdog thread, so it may only do what is safe from there, such as Janet's atomic
// interrupt.

void watchdog_start(void (*fire)(void *context), void *context);
void watchdog_stop(void);

void watchdog_arm(double budget_ms);
// Returns whether the deadline fired while armed.
bool watchdog_disarm(void);

#endif
