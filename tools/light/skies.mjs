// The trial's sun and sky as DESIGN.md has them (task/air-and-sun), written again and not taken from the client's: what
// the tools beside this hold the client's pictures to.

/** @typedef {[number, number, number]} Vector */
/** @typedef {{ low: Vector, upper: Vector, glow: Vector, high: number, lowSun: number, from: number, night: Vector }} Look */

/** @param {number} colour @returns {Vector} of 255 */
const rgb = (colour) => [colour >> 16, (colour >> 8) & 255, colour & 255];
const NIGHT_UPPER = rgb(0x090c14);
/** @type {{ warm: Look, cold: Look, study: Look }} */
const LOOKS = {
  warm: {
    low: rgb(0xb2aa9a),
    upper: rgb(0x6d8598),
    glow: rgb(0xe8c896),
    high: 0.75,
    lowSun: 0.9,
    from: 0.12,
    night: rgb(0x0a0d12),
  },
  cold: {
    low: rgb(0x9fa7ad),
    upper: rgb(0x858f98),
    glow: rgb(0xc4cacd),
    high: 0.35,
    lowSun: 0.5,
    from: 0.1,
    night: rgb(0x0a0d12),
  },
  study: {
    low: rgb(0xb2aa9a),
    upper: rgb(0x6d8598),
    glow: rgb(0xe8c896),
    high: 0.75,
    lowSun: 0.75,
    from: 0.12,
    night: rgb(0x1a2029),
  },
};
/** @param {number} a @param {number} b @param {number} t */
export const mix = (a, b, t) => a + (b - a) * t;
/** @param {number} value @param {number} from @param {number} to */
export const share = (value, from, to) => Math.min(Math.max((value - from) / (to - from), 0), 1);

/** The sun's height in degrees. @param {number} hour */
export function sunHeight(hour) {
  if (hour < 5) return mix(-50, -10, hour / 5);
  if (hour < 7) return mix(-10, 15, (hour - 5) / 2);
  if (hour < 12.5) return mix(15, 50, (hour - 7) / 5.5);
  if (hour < 18) return mix(50, 15, (hour - 12.5) / 5.5);
  if (hour < 20.5) return mix(15, -10, (hour - 18) / 2.5);
  return mix(-10, -50, (hour - 20.5) / 3.5);
}

/** The values of a state: halfway is the mean of the two. @param {string} state @returns {Look} */
export function lookOf(state) {
  if (state === 'warm' || state === 'cold' || state === 'study') {
    return LOOKS[state];
  }
  if (state !== 'halfway') {
    throw new Error(`no state ${state}`);
  }
  const { warm, cold } = LOOKS;
  /** @param {Vector} a @param {Vector} b @returns {Vector} */
  const mean = (a, b) => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2];
  return {
    low: mean(warm.low, cold.low),
    upper: mean(warm.upper, cold.upper),
    glow: mean(warm.glow, cold.glow),
    high: (warm.high + cold.high) / 2,
    lowSun: (warm.lowSun + cold.lowSun) / 2,
    from: (warm.from + cold.from) / 2,
    night: mean(warm.night, cold.night),
  };
}

/** The sky's colour, of 255, by the way of a look: its bearing in radians and its height, a sine.
 * @param {string} state @param {number} hour @returns {(bearing: number, up: number) => Vector} */
export function skyAt(state, hour) {
  const look = lookOf(state);
  const height = sunHeight(hour);
  // The night's sky begins with content's night, at half past eight, and ends at five: the sun is 10 degrees down then.
  const day = share(height, -10, 10);
  const strength = day * mix(look.lowSun, look.high, share(height, 10, 35));
  const sun = ((162 + 15 * (hour - 12.5)) * Math.PI) / 180;
  return (bearing, up) => {
    const way = share(up, 0, 0.7);
    const above = way * way * (3 - 2 * way);
    const glow = strength * ((1 + Math.cos(bearing - sun)) / 2) ** 2 * (1 - above);
    /** @param {0 | 1 | 2} c */
    const channel = (c) =>
      mix(
        mix(mix(look.night[c], look.low[c], day), mix(NIGHT_UPPER[c], look.upper[c], day), above),
        look.glow[c],
        glow,
      );
    return [channel(0), channel(1), channel(2)];
  };
}

/** @param {Vector} a @param {Vector} b */
export const apart = (a, b) => Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]), Math.abs(a[2] - b[2]));
