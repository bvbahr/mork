// What a check run keeps under MORK_CHECK_DUMP (light_check_dump, client/src/light_check.c), and the pictures it shoots.
import { readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';

const HEAD = 11;

/**
 * @typedef {object} Dump
 * @property {number} width
 * @property {number} height
 * @property {number} hour of the day
 * @property {number} maxLight
 * @property {number} exponent content's light curve: a level's share of the brightest, to this, is its light
 * @property {number[]} sides content's shares by facing: -x, +x, -y, +y, -z, +z
 * @property {Float32Array} light four numbers a pixel, from the lowest row up; the first is under 0 on the sky
 * @property {Float32Array} part four numbers a pixel
 */

/** @param {string} path @returns {Dump} */
export function readDump(path) {
  const bytes = readFileSync(path);
  const all = new Float32Array(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength));
  const [width = 0, height = 0, ms = 0, maxLight = 0, exponent = 0] = all;
  const size = 4 * width * height;
  if (size === 0 || all.length !== HEAD + 2 * size) {
    throw new Error(`${path} is not a dump of a check run`);
  }
  return {
    width,
    height,
    hour: ms / 3_600_000,
    maxLight,
    exponent,
    sides: [...all.subarray(5, HEAD)],
    light: all.subarray(HEAD, HEAD + size),
    part: all.subarray(HEAD + size),
  };
}

/**
 * The pixels of a PNG of eight bits a channel, as the client shoots them.
 * @param {string} path @returns {{ width: number, height: number, channels: number, pixels: Uint8Array }}
 */
export function readPng(path) {
  const file = readFileSync(path);
  const [width, height, bits, colour, interlaced] = [
    file.readUInt32BE(16),
    file.readUInt32BE(20),
    file.readUInt8(24),
    file.readUInt8(25),
    file.readUInt8(28),
  ];
  const channels = colour === 6 ? 4 : 3;
  if ((colour !== 2 && colour !== 6) || bits !== 8 || interlaced !== 0) {
    throw new Error(`${path} is not a PNG of the kind the client writes`);
  }
  const parts = [];
  for (let at = 8; at < file.length; at += 12 + file.readUInt32BE(at)) {
    if (file.toString('latin1', at + 4, at + 8) === 'IDAT') {
      parts.push(file.subarray(at + 8, at + 8 + file.readUInt32BE(at)));
    }
  }
  const raw = inflateSync(Buffer.concat(parts));
  const row = width * channels;
  const pixels = new Uint8Array(row * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (row + 1)];
    for (let x = 0; x < row; x++) {
      const at = y * row + x;
      const left = x < channels ? 0 : (pixels[at - channels] ?? 0);
      const above = y === 0 ? 0 : (pixels[at - row] ?? 0);
      const corner = x < channels || y === 0 ? 0 : (pixels[at - row - channels] ?? 0);
      const guess = left + above - corner;
      const [a, b, c] = [Math.abs(guess - left), Math.abs(guess - above), Math.abs(guess - corner)];
      const paeth = a <= b && a <= c ? left : b <= c ? above : corner;
      const from = [0, left, above, (left + above) >> 1, paeth][filter ?? 0] ?? 0;
      pixels[at] = (raw[y * (row + 1) + 1 + x] ?? 0) + from;
    }
  }
  return { width, height, channels, pixels };
}
