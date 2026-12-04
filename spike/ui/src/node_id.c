#include "node_id.h"

// 64-bit FNV-1a.
static const uint64_t FNV_OFFSET = 0xcbf29ce484222325ull;
static const uint64_t FNV_PRIME = 0x100000001b3ull;

static uint64_t mix_byte(uint64_t hash, uint8_t byte) {
    return (hash ^ byte) * FNV_PRIME;
}

static uint64_t mix_u64(uint64_t hash, uint64_t value) {
    for (int shift = 0; shift < 64; shift += 8) hash = mix_byte(hash, (uint8_t)(value >> shift));
    return hash;
}

uint64_t node_id_explicit(NodeIdKind kind, const uint8_t *bytes, size_t length) {
    uint64_t hash = mix_u64(mix_byte(FNV_OFFSET, (uint8_t)kind), length);
    for (size_t i = 0; i < length; i++) hash = mix_byte(hash, bytes[i]);
    return hash;
}

uint64_t node_id_child(uint64_t parent, uint32_t index) {
    return mix_u64(mix_u64(FNV_OFFSET, parent), index);
}
