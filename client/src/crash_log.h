#ifndef MORK_CLIENT_CRASH_LOG_H
#define MORK_CLIENT_CRASH_LOG_H

/* Makes a fatal signal (a bad pointer, a failed assert, an arithmetic fault) leave a record in the
   file at `path`, and then die as it would have. A panic in the core writes its own report to the
   same file, through the config's crash_log_path. Call once, first thing in main once the command
   line is read. The path is copied; nullptr installs nothing. */
void crash_log_install(const char *path);

#endif
