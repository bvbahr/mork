#include "png.h"

#include <stdckdint.h>
#include <stdio.h>
#include <stdlib.h>

#include "platform.h"

static uint32_t crc32_update(uint32_t crc, const uint8_t *bytes, size_t count)
{
    crc = ~crc;
    for (size_t i = 0; i < count; i++) {
        crc ^= bytes[i];
        for (int bit = 0; bit < 8; bit++) {
            crc = (crc >> 1) ^ (0xEDB88320u & (0u - (crc & 1u)));
        }
    }
    return ~crc;
}

static uint32_t adler32(const uint8_t *bytes, size_t count)
{
    uint32_t a = 1, b = 0;
    for (size_t i = 0; i < count; i++) {
        a = (a + bytes[i]) % 65521u;
        b = (b + a) % 65521u;
    }
    return (b << 16) | a;
}

static void put_be32(uint8_t *out, uint32_t value)
{
    out[0] = (uint8_t)(value >> 24);
    out[1] = (uint8_t)(value >> 16);
    out[2] = (uint8_t)(value >> 8);
    out[3] = (uint8_t)value;
}

static void write_chunk(FILE *file, const char type[4], const uint8_t *data, size_t count)
{
    uint8_t header[8];
    put_be32(header, (uint32_t)count);
    for (int i = 0; i < 4; i++) {
        header[4 + i] = (uint8_t)type[i];
    }
    uint8_t crc[4];
    put_be32(crc, crc32_update(crc32_update(0, header + 4, 4), data, count));
    fwrite(header, 1, sizeof header, file);
    if (count > 0) {
        fwrite(data, 1, count, file);
    }
    fwrite(crc, 1, sizeof crc, file);
}

/* The scanlines, each led by filter byte 0 (none), top row first. */
static uint8_t *scanlines(const uint8_t *pixels, int width, int height, size_t *count)
{
    size_t row;
    if (ckd_mul(&row, width, 3) || ckd_add(&row, row, 1) || ckd_mul(count, row, height) || *count > INT32_MAX) {
        return nullptr;
    }
    uint8_t *raw = malloc(*count);
    if (raw == nullptr) {
        return nullptr;
    }
    for (int y = 0; y < height; y++) {
        uint8_t *out = raw + row * (size_t)y;
        const uint8_t *in = pixels + (size_t)(height - 1 - y) * (size_t)width * 4;
        *out++ = 0;
        for (int x = 0; x < width; x++, in += 4) {
            *out++ = in[0];
            *out++ = in[1];
            *out++ = in[2];
        }
    }
    return raw;
}

/* A zlib stream of stored (uncompressed) deflate blocks. */
static uint8_t *zlib_stored(const uint8_t *raw, size_t count, size_t *out_count)
{
    const size_t block_max = 65535;
    size_t blocks = count / block_max + 1;
    /* One IDAT: PNG limits a chunk to 2^31 - 1 bytes, including our zlib framing. */
    if (ckd_mul(out_count, blocks, 5) || ckd_add(out_count, *out_count, count) || ckd_add(out_count, *out_count, 2 + 4)
        || *out_count > INT32_MAX) {
        return nullptr;
    }
    uint8_t *out = malloc(*out_count);
    if (out == nullptr) {
        return nullptr;
    }
    uint8_t *p = out;
    *p++ = 0x78;
    *p++ = 0x01;
    for (size_t at = 0, block = 0; block < blocks; block++) {
        size_t size = count - at < block_max ? count - at : block_max;
        *p++ = block + 1 == blocks ? 1 : 0;
        *p++ = (uint8_t)size;
        *p++ = (uint8_t)(size >> 8);
        *p++ = (uint8_t)~size;
        *p++ = (uint8_t)(~size >> 8);
        for (size_t i = 0; i < size; i++) {
            *p++ = raw[at + i];
        }
        at += size;
    }
    put_be32(p, adler32(raw, count));
    return out;
}

bool png_write_rgba_bottom_up(const char *path, const uint8_t *pixels, int width, int height)
{
    if (width <= 0 || height <= 0) {
        return false;
    }
    size_t raw_count, zlib_count;
    uint8_t *raw = scanlines(pixels, width, height, &raw_count);
    uint8_t *zlib = raw ? zlib_stored(raw, raw_count, &zlib_count) : nullptr;
    FILE *file = zlib ? open_file(path, "wb") : nullptr;
    if (file != nullptr) {
        static const uint8_t signature[8] = { 0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n' };
        /* 8 bits per channel, truecolour, deflate, adaptive filtering, no interlace. */
        uint8_t header[13] = { 0, 0, 0, 0, 0, 0, 0, 0, 8, 2, 0, 0, 0 };
        put_be32(header, (uint32_t)width);
        put_be32(header + 4, (uint32_t)height);
        fwrite(signature, 1, sizeof signature, file);
        write_chunk(file, "IHDR", header, sizeof header);
        write_chunk(file, "IDAT", zlib, zlib_count);
        write_chunk(file, "IEND", nullptr, 0);
    }
    bool ok = file != nullptr && !ferror(file);
    if (file != nullptr && fclose(file) != 0) {
        ok = false;
    }
    free(zlib);
    free(raw);
    return ok;
}
