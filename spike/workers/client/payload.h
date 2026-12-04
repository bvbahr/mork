#ifndef MORK_CLIENT_PAYLOAD_H
#define MORK_CLIENT_PAYLOAD_H

#include <stddef.h>
#include <stdint.h>
#include <string.h>

/* The digest of a payload's 64-bit words, the same fold the core stamps into a Ready slot.
   Computing it over the bytes the client actually sees proves they arrived intact. */
static inline uint64_t payload_digest(const uint8_t *data, size_t bytes)
{
    uint64_t digest = UINT64_C(0xCBF29CE484222325);
    for (size_t offset = 0; offset + 8 <= bytes; offset += 8) {
        uint64_t word;
        memcpy(&word, data + offset, sizeof word);
        digest = ((digest << 5) | (digest >> 59)) ^ word;
        digest *= UINT64_C(0x517CC1B727220A95);
    }
    return digest;
}

#endif
