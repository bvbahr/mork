/* A lost context and a GPU out of memory, as GL reports them (gpu_errors.h). */
#include "gpu_errors.h"
#include "test_check.h"
#include "unit_test.h"

constexpr unsigned INVALID_VALUE = 0x0501;

/* What GL answers, one a read, then `after` for every read past them. */
static unsigned answers[4];
static int answered;
static int reads;
static unsigned after;

static unsigned next_answer(void)
{
    int at = reads++;
    return at < answered ? answers[at] : after;
}

static void gl_holds(int count, const unsigned *held, unsigned then)
{
    for (int i = 0; i < count; i++) {
        answers[i] = held[i];
    }
    answered = count;
    after = then;
    reads = 0;
}

void gpu_errors_checks(void)
{
    gl_holds(0, nullptr, GPU_NO_ERROR);
    check(!gpu_errors_failed(next_answer), "a make that left no error stands");

    gl_holds(1, (const unsigned[]){ INVALID_VALUE }, GPU_NO_ERROR);
    check(!gpu_errors_failed(next_answer) && reads == 2, "an error that is not of memory fails no make");

    gl_holds(2, (const unsigned[]){ INVALID_VALUE, GPU_OUT_OF_MEMORY }, GPU_NO_ERROR);
    check(gpu_errors_failed(next_answer), "out of memory behind another error fails the make");

    gl_holds(1, (const unsigned[]){ GPU_OUT_OF_MEMORY }, GPU_NO_ERROR);
    check(gpu_errors_clear(next_answer), "an earlier call's error is cleared");
    check(!gpu_errors_failed(next_answer), "and is not the next make's");

    gl_holds(0, nullptr, GPU_CONTEXT_LOST);
    check(!gpu_errors_clear(next_answer) && reads == 1, "a lost context ends the clear at once");
    reads = 0;
    check(gpu_errors_failed(next_answer) && reads == 1, "and fails the make");

    gl_holds(0, nullptr, INVALID_VALUE);
    check(!gpu_errors_clear(next_answer) && reads == GPU_ERROR_READS, "a context that never comes clean is given up");
    reads = 0;
    check(gpu_errors_failed(next_answer) && reads == GPU_ERROR_READS, "and fails the make");
}
