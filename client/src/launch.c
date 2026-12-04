#include "launch.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "crash_log.h"
#include "platform.h"

#define DEFAULT_TICKS 20u

static bool parse_number(const char *text, uint64_t *out)
{
    char *end = NULL;
    errno = 0;
    unsigned long long value = strtoull(text, &end, 10);
    if (errno != 0 || end == text || *end != '\0') {
        return false;
    }
    *out = value;
    return true;
}

/* The value after the flag at argv[*i], advancing past it; NULL, after saying so, when it is missing. */
static const char *flag_value(int argc, char **argv, int *i)
{
    if (*i + 1 >= argc) {
        fprintf(stderr, "%s needs a value\n", argv[*i]);
        return NULL;
    }
    *i += 1;
    return argv[*i];
}

static bool number_flag(int argc, char **argv, int *i, uint64_t *out)
{
    const char *flag = argv[*i];
    const char *text = flag_value(argc, argv, i);
    if (text == NULL) {
        return false;
    }
    if (!parse_number(text, out)) {
        fprintf(stderr, "%s needs a number, not '%s'\n", flag, text);
        return false;
    }
    return true;
}

static bool u32_flag(int argc, char **argv, int *i, uint32_t *out)
{
    uint64_t number = 0;
    if (!number_flag(argc, argv, i, &number) || number > UINT32_MAX) {
        fprintf(stderr, "%s needs a number that fits 32 bits\n", argv[*i - 1]);
        return false;
    }
    *out = (uint32_t)number;
    return true;
}

bool options_parse(Options *options, int argc, char **argv, const char *default_crash_log)
{
    memset(options, 0, sizeof *options);
    options->crash_log = default_crash_log;
    options->ticks = DEFAULT_TICKS;
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--crash-log") == 0) {
            if ((options->crash_log = flag_value(argc, argv, &i)) == NULL) {
                return false;
            }
        } else if (strcmp(argv[i], "--shot") == 0) {
            if ((options->shot_path = flag_value(argc, argv, &i)) == NULL) {
                return false;
            }
        } else if (strcmp(argv[i], "--ticks") == 0) {
            if (!number_flag(argc, argv, &i, &options->ticks)) {
                return false;
            }
        } else if (strcmp(argv[i], "--latency-ms") == 0) {
            if (!u32_flag(argc, argv, &i, &options->latency_ms)) {
                return false;
            }
        } else if (strcmp(argv[i], "--loss-permille") == 0) {
            if (!u32_flag(argc, argv, &i, &options->loss_permille)) {
                return false;
            }
        } else if (strcmp(argv[i], "--seed") == 0) {
            if (!number_flag(argc, argv, &i, &options->seed)) {
                return false;
            }
        } else if (strcmp(argv[i], "--crash-test") == 0) {
            options->crash_test = true;
        } else if (options->address == NULL && argv[i][0] != '-') {
            options->address = argv[i];
        } else {
            fprintf(stderr, "unknown argument '%s'\n", argv[i]);
            return false;
        }
    }
    if (options->address == NULL) {
        fprintf(stderr, "usage: %s [--crash-log PATH] [--ticks N] [--latency-ms N] [--loss-permille N] [--seed N] "
                        "[--shot PATH] [--crash-test] ADDRESS\n",
                argv[0]);
        return false;
    }
    return true;
}

bool host_open(Host *host, const Options *options)
{
    memset(host, 0, sizeof *host);
    if (options->crash_log != NULL) {
        crash_log_install(options->crash_log);
    }
    MorkConfig config = {
        .api_version = MORK_API_VERSION,
        .link_latency_ms = options->latency_ms,
        .link_loss_permille = options->loss_permille,
        .link_seed = options->seed,
        .crash_log_path = options->crash_log,
    };
    MorkFootprint footprint = mork_core_footprint(&config);
    if (footprint.bytes == 0) {
        fprintf(stderr, "the core refused the config\n");
        return false;
    }
    host->block = block_alloc(footprint.bytes, footprint.alignment);
    host->core = host->block == NULL ? NULL : mork_core_init(host->block, footprint.bytes, &config);
    if (host->core == NULL) {
        fprintf(stderr, "the core refused the block\n");
        host_close(host);
        return false;
    }
    return true;
}

void host_close(Host *host)
{
    if (host->core != NULL) {
        mork_core_shutdown(host->core);
    }
    block_free(host->block);
    memset(host, 0, sizeof *host);
}
