// Self-check for bake.mjs's extrema and crossing helper on synthetic curves: catches narrow
// between-sample dips, seam-crossing dips, and sub-grid peaks before reading any figure.

import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

/** @typedef {import('./bake.mjs').CurveAnalysis} CurveAnalysis */
/** @typedef {(f: (x: number) => number, knots: readonly number[], steps?: number) => CurveAnalysis} CurveAnalyzer */

/**
 * @param {boolean} cond
 * @param {string} msg
 */
function assert(cond, msg) {
  if (!cond) throw new Error(`curve-check: ${msg}`);
}

/**
 * Verifies `analyzeCurve` against the three curve shapes that fixed grids miss.
 * @param {CurveAnalyzer} analyzeCurve
 */
export function checkCurveHelper(analyzeCurve) {
  const band = 0.030;
  const knotsOf = (/** @type {number} */ a, /** @type {number} */ b) =>
    Array.from({ length: b - a + 1 }, (_, i) => a + i);

  // 1. Mid-swing dip to 29 mm for 0.01 key, out of sight of both ends of its key, with a corner at key 30.
  const cMid = 30 + 3.5 / 64;
  const fMid = (/** @type {number} */ k) =>
    k < 30 ? 0.0314453125 - 0.0001 * (30 - k) : Math.min(0.08, 0.029 + 40 * (k - cMid) ** 2);
  const midCurve = analyzeCurve(fMid, knotsOf(20, 40));
  const midStretches = midCurve.below(band);
  assert(midStretches.length === 1, `expected 1 mid-swing dip stretch, got ${midStretches.length}`);
  const [mA, mB] = midStretches[0] ?? [0, 0];
  assert(Math.abs(mA - (cMid - 0.005)) < 1e-6 && Math.abs(mB - (cMid + 0.005)) < 1e-6, `wrong mid-swing crossings [${mA}, ${mB}]`);
  const midMins = midCurve.minimaIn(20, 40);
  const lowestMid = midMins.reduce((a, b) => (b.y < a.y ? b : a));
  assert(Math.abs(lowestMid.x - cMid) < 1e-6 && Math.abs(lowestMid.y - 0.029) < 1e-6, `wrong mid-swing min (${lowestMid.x}, ${lowestMid.y})`);

  // 2a. Narrow dip to 29 mm for 0.01 key just past the loop seam 40 (between 40+0/64 and 40+1/64).
  const fPostSeam = (/** @type {number} */ k) => {
    const m = ((k % 40) + 40) % 40;
    return m >= 20 ? 0.0314453125 - 0.0001 * (40 - m) : Math.min(0.08, 0.029 + 40 * (m - 0.5 / 64) ** 2);
  };
  const postSeam = analyzeCurve(fPostSeam, knotsOf(30, 50));
  const postStretches = postSeam.below(band);
  assert(postStretches.length === 1, `expected 1 post-seam stretch, got ${postStretches.length}`);
  const [psA, psB] = postStretches[0] ?? [0, 0];
  assert(
    Math.abs(psA - (40 + 0.5 / 64 - 0.005)) < 1e-6 && Math.abs(psB - (40 + 0.5 / 64 + 0.005)) < 1e-6,
    `wrong post-seam crossings [${psA}, ${psB}]`,
  );

  // 2b. Narrow 0.01-key dip straddling the seam [39.995, 40.005], both unwrapped and periodic.
  const fStraddle = (/** @type {number} */ k) => {
    const m = ((k % 40) + 40) % 40;
    const d = Math.min(m, 40 - m);
    return Math.min(0.08, 0.029 + 40 * d * d);
  };
  const unwrapped = analyzeCurve(fStraddle, knotsOf(30, 50)).below(band);
  assert(unwrapped.length === 1, `expected 1 unwrapped seam stretch, got ${unwrapped.length}`);
  assert(
    Math.abs((unwrapped[0]?.[0] ?? 0) - 39.995) < 1e-6 && Math.abs((unwrapped[0]?.[1] ?? 0) - 40.005) < 1e-6,
    `wrong unwrapped seam stretch ${JSON.stringify(unwrapped[0])}`,
  );
  const wrapped = analyzeCurve(fStraddle, knotsOf(0, 40)).below(band, true);
  assert(wrapped.length === 1, `expected 1 periodic seam stretch, got ${wrapped.length}`);
  assert(
    Math.abs((wrapped[0]?.[0] ?? 0) - 39.995) < 1e-6 && Math.abs((wrapped[0]?.[1] ?? 0) - 40.005) < 1e-6,
    `wrong periodic seam stretch ${JSON.stringify(wrapped[0])}`,
  );

  // 3. Smooth strike reach peaking at 0.398 s (where a 120 Hz grid picks 0.400 s and passes >= 0.400 s).
  const atkKnots = Array.from({ length: 46 }, (_, k) => k / 45);
  const fReach = (/** @type {number} */ t) => 0.85 - 20 * (t - 0.398) ** 2;
  const peak = analyzeCurve(fReach, atkKnots, 4).maxIn(0, 1);
  assert(Math.abs(peak.x - 0.398) < 1e-6 && peak.x < 0.4, `wrong reach peak time ${peak.x}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const { analyzeCurve } = await import('./bake.mjs');
  checkCurveHelper(analyzeCurve);
}
