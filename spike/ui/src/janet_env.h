#ifndef JANET_ENV_H
#define JANET_ENV_H

#include "janet.h"

// The environment UI scripts see: an audited whitelist of the core environment copied into a
// table with no prototype, so nothing else is reachable by name.
//
// Macros are values a script can take apart, and their expansions carry core functions as
// values, past any name lookup, and name symbols the script must be able to resolve. So every
// whitelisted macro's sample is compiled in a script's environment and each call in it expanded
// when the VM starts; a sample that does not compile, or an expansion that carries a function
// outside the whitelist, aborts the client: the whitelist is wrong, not the script.

// Builds the whitelist from the core environment, rooted for the VM's life, and lets the rest of
// the core library go; call once per VM, before sandboxing.
JanetTable *janet_env_whitelist(void);

// A fresh environment for one script, so its definitions stay its own.
JanetTable *janet_env_for_script(JanetTable *whitelist);

#endif
