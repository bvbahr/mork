/* sigaction, sigaltstack and their flags are POSIX with the XSI extension, which strict C17 hides. */
#define _XOPEN_SOURCE 700

#include "crash_log.h"

#include <stddef.h>
#include <stdint.h>
#include <string.h>

#ifdef _WIN32
#include <process.h>
#include <signal.h>
#include <windows.h>
#else
#include <execinfo.h>
#include <fcntl.h>
#include <signal.h>
#include <unistd.h>
#endif

#include "platform.h"

constexpr size_t PATH_CAPACITY = 512;

#ifdef _WIN32
/* As the wide call that opens it takes it, made ready before any crash. */
static wchar_t log_path[PATH_CAPACITY];

/* Keeps a copy of the path for the handler; none, so no record, when it does not fit. */
static void remember_path(const char *path)
{
    if (!windows_wide(path, log_path, (int)PATH_CAPACITY)) {
        log_path[0] = L'\0';
    }
}
#else
static char log_path[PATH_CAPACITY];

/* Keeps a copy of the path for the handler, cut short if it does not fit. */
static void remember_path(const char *path)
{
    size_t length = strlen(path);
    if (length >= PATH_CAPACITY) {
        length = PATH_CAPACITY - 1;
    }
    memcpy(log_path, path, length);
    log_path[length] = '\0';
}
#endif

/* Everything below runs inside a crash handler: only async-signal-safe calls, no stdio, no malloc. */

static size_t format_decimal(char *out, uint64_t value)
{
    char digits[20];
    size_t count = 0;
    do {
        digits[count++] = (char)('0' + value % 10u);
        value /= 10u;
    } while (value != 0);
    for (size_t i = 0; i < count; i++) {
        out[i] = digits[count - 1 - i];
    }
    return count;
}

#ifdef _WIN32

static void write_all(HANDLE file, const char *text)
{
    DWORD written;
    WriteFile(file, text, (DWORD)strlen(text), &written, nullptr);
}

static void write_record(const char *what, uint64_t code, uint64_t address)
{
    HANDLE file = log_path[0] == L'\0' ? INVALID_HANDLE_VALUE
                                       : CreateFileW(log_path, FILE_APPEND_DATA, FILE_SHARE_READ, nullptr,
                                                     OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (file != INVALID_HANDLE_VALUE) {
        char number[21];
        write_all(file, "mork-client FATAL ");
        write_all(file, what);
        write_all(file, " ");
        number[format_decimal(number, code)] = '\0';
        write_all(file, number);
        write_all(file, " at address ");
        number[format_decimal(number, address)] = '\0';
        write_all(file, number);
        write_all(file, "\n");
        CloseHandle(file);
    }
}

static LONG WINAPI on_exception(EXCEPTION_POINTERS *info)
{
    write_record("exception", info->ExceptionRecord->ExceptionCode,
                 (uint64_t)(uintptr_t)info->ExceptionRecord->ExceptionAddress);
    return EXCEPTION_CONTINUE_SEARCH;
}

/* abort() and failed asserts do not raise an exception on Windows; they raise SIGABRT. */
static void on_abort(int signal_number)
{
    write_record("signal", (uint64_t)signal_number, 0);
    _exit(3);
}

void crash_log_install(const char *path)
{
    if (path == nullptr) {
        return;
    }
    remember_path(path);
    SetUnhandledExceptionFilter(on_exception);
    signal(SIGABRT, on_abort);
}

#else

constexpr int BACKTRACE_DEPTH = 48;
constexpr size_t HANDLER_STACK_BYTES = 65536;

static const int fatal_signals[] = { SIGSEGV, SIGBUS, SIGFPE, SIGILL, SIGABRT };

static void write_all(int file, const char *text)
{
    /* A crash handler has no way to report a failed write. */
    if (write(file, text, strlen(text)) < 0) {
        return;
    }
}

static void on_signal(int signal_number)
{
    int file = open(log_path, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0644);
    if (file >= 0) {
        char number[21];
        write_all(file, "mork-client FATAL signal ");
        number[format_decimal(number, (uint64_t)signal_number)] = '\0';
        write_all(file, number);
        write_all(file, "\nbacktrace:\n");
        void *frames[BACKTRACE_DEPTH];
        int depth = backtrace(frames, BACKTRACE_DEPTH);
        backtrace_symbols_fd(frames, depth, file);
        close(file);
    }
    /* SA_RESETHAND restored the default action: raising the signal again ends the process as it was going to. */
    raise(signal_number);
}

/* A stack overflow is a crash with no stack left to run the handler on. */
static char handler_stack[HANDLER_STACK_BYTES];

void crash_log_install(const char *path)
{
    if (path == nullptr) {
        return;
    }
    remember_path(path);

    /* The first backtrace call may load libgcc, which a handler must not do; do it now, once. */
    void *warm_up[1];
    backtrace(warm_up, 1);

    stack_t stack = { .ss_sp = handler_stack, .ss_size = sizeof handler_stack, .ss_flags = 0 };
    sigaltstack(&stack, nullptr);

    struct sigaction action;
    memset(&action, 0, sizeof action);
    action.sa_handler = on_signal;
    action.sa_flags = SA_RESETHAND | SA_ONSTACK;
    sigemptyset(&action.sa_mask);
    for (size_t i = 0; i < sizeof fatal_signals / sizeof fatal_signals[0]; i++) {
        sigaction(fatal_signals[i], &action, nullptr);
    }
}

#endif
