// The trial's tone, worked out from PLAN.md and DESIGN.md (task/air-and-sun) and not taken from the client's.
//
// EXPONENT and LEVELS are the light curve's where they are not the shipped ones.

/** @type {Record<string, { contrast: number, saturation: number, tint: number[] }>} */
export const TONES = {
  warm: { contrast: 0.4, saturation: 0.8, tint: [255, 250, 242] },
  halfway: { contrast: 0.4, saturation: 0.76, tint: [249.5, 250, 248.5] },
  cold: { contrast: 0.4, saturation: 0.72, tint: [244, 250, 255] },
  study: { contrast: 0.45, saturation: 0.8, tint: [255, 250, 242] },
};
const EXPONENT = Number(process.env['EXPONENT'] ?? 2.2);
const LEVELS = Number(process.env['LEVELS'] ?? 15);
// Moonlit white, and never lower than as shipped.
export const START = Math.max(0.267, (4 / LEVELS) ** (EXPONENT / 2.2));

/** @param {number[]} c of 1 */
export const bright = ([r = 0, g = 0, b = 0]) => 0.2126 * r + 0.7152 * g + 0.0722 * b;

/** What the tone of `state` makes of a colour, in `noDarker` never darker on any channel.
 * @param {number[]} c of 1 @param {string} state @param {boolean} noDarker @returns {number[]} */
export function toned(c, state, noDarker) {
  const tone = TONES[state];
  if (!tone) throw new Error(`no state ${state}`);
  const l = bright(c);
  const up = Math.min(Math.max((l - START) / 0.18, 0), 1);
  const w = up * up * (3 - 2 * up);
  const k = 1 + tone.contrast * (l * (3 - 2 * l) - 1);
  return c.map((value, i) => {
    const s = (l + (value - l) * tone.saturation) * k * (((tone.tint[i] ?? 0) * 1.02) / 255);
    const out = Math.min(Math.max(value + (s - value) * w, 0), 1);
    return noDarker ? Math.max(out, value) : out;
  });
}
