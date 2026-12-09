#ifndef MORK_CLIENT_UI_FONT_H
#define MORK_CLIENT_UI_FONT_H

#include <stddef.h>

/* Intel One Mono Regular, the one font every text the client draws is in: the pinned TTF
   (client/deps.pin), which the build embeds (scripts/embed.sh), its licence beside the binaries. */
extern const unsigned char ui_font_ttf[];
extern const size_t ui_font_ttf_bytes;

#endif
