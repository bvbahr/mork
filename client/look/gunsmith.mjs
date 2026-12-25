// Reusable blueprint-driven hard-surface faceted firearm engine for mork.
// All authoring happens in millimetres relative to physical gunsmith datums:
//   x = 0   symmetry plane (-x = right / ejection port side, +x = left / action bar lock side)
//   y = 0   bore centerline (+y = up)
//   z = 0   receiver front face (+z = muzzle / forward, -z = buttstock / rearward)
// Every primitive builds a watertight closed manifold, verifies positive outward CCW signed volume
// and edge-manifoldness in mm before transforming to metres and emitting thin:false facets.
import {
  SLIVER, STATIC, linear, sub, add, scale, dot, cross, unit, mean, blend, facing, facet, turned,
} from './modelling.mjs';

const DEG = Math.PI / 180;

/** Deterministic stateless noise in [-1, 1] from 3D mm coordinates. */
function hash3([x, y, z]) {
  let h = (Math.round(x * 10) * 374761393 + Math.round(y * 10) * 668265263 + Math.round(z * 10) * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = h ^ (h >>> 16);
  return ((h >>> 0) / 0x7fffffff) - 1;
}

const clamp = (v, lo, hi) => Math.min(Math.max(v, lo), hi);

function rotatePoint(p, rot, pivot = [0, 0, 0]) {
  if (!rot || (rot[0] === 0 && rot[1] === 0 && rot[2] === 0)) return p;
  const m = turned(rot);
  const q = sub(p, pivot);
  return [
    m[0] * q[0] + m[4] * q[1] + m[8] * q[2] + pivot[0],
    m[1] * q[0] + m[5] * q[1] + m[9] * q[2] + pivot[1],
    m[2] * q[0] + m[6] * q[1] + m[10] * q[2] + pivot[2],
  ];
}

// --- Cohesive Hard-Surface Materials ---

/** Deep blued gunmetal with subtle honest worn-steel highlights on machined bevels. */
export function bluedSteel(hex = 0x383e47, { bevelHex = 0x58626e, knurlDark = 0x242930, shift = 0.024 } = {}) {
  const base = linear(hex), bevel = linear(bevelHex), kDark = linear(knurlDark);
  return ({ atMm, n, role = 'body', meta = {} }) => {
    let c = base;
    if (role === 'bevel') c = blend(base, bevel, 0.64);
    else if (role === 'knurl') c = meta.peak ? blend(base, bevel, 0.48) : blend(base, kDark, 0.58);
    else if (role === 'end') c = blend(base, bevel, 0.14);
    const sheen = 1 + 0.042 * n[1] + shift * hash3(atMm);
    return scale(c, clamp(sheen, 0.75, 1.32));
  };
}

/** Satin / chromed brushed steel for breech bolts, shell carriers, action bars, and steel pins. */
export function brushedSteel(hex = 0xb2b7bc, { bevelHex = 0xd6dade, shift = 0.025 } = {}) {
  const base = linear(hex), bevel = linear(bevelHex);
  return ({ atMm, n, role = 'body' }) => {
    const c = role === 'bevel' ? blend(base, bevel, 0.72) : base;
    const sheen = 1 + 0.05 * n[1] + 0.02 * Math.sin(atMm[2] * 0.09) + shift * hash3(atMm);
    return scale(c, clamp(sheen, 0.78, 1.30));
  };
}

/** Oiled American walnut with continuous deterministic longitudinal wood grain running along Z. */
export function walnutWood(hex = 0x744426, { grainHex = 0x492915, bevelHex = 0x8c5634, grooveHex = 0x361e10, shift = 0.022 } = {}) {
  const base = linear(hex), grain = linear(grainHex), bevel = linear(bevelHex), groove = linear(grooveHex);
  return ({ atMm, n, role = 'body' }) => {
    const [x, y, z] = atMm;
    const w1 = Math.sin(y * 0.21 + Math.abs(x) * 0.14 + Math.sin(z * 0.014) * 1.5);
    const w2 = Math.sin(y * 0.48 - Math.abs(x) * 0.09 + z * 0.008);
    const band = clamp(0.5 + 0.36 * w1 + 0.14 * w2, 0, 1);
    let c = blend(base, grain, band * 0.58);
    if (role === 'groove') c = blend(c, groove, 0.62);
    else if (role === 'bevel') c = blend(c, bevel, 0.32);
    const sheen = 1 + 0.04 * n[1] + shift * hash3(atMm);
    return scale(c, clamp(sheen, 0.78, 1.25));
  };
}

/** Matte synthetic polymer for tactical stocks and ribbed forends (subtle micro-stipple, no wood grain). */
export function mattePolymer(hex = 0x1e2024, { bevelHex = 0x30343b, grooveHex = 0x121316, shift = 0.016 } = {}) {
  const base = linear(hex), bevel = linear(bevelHex), groove = linear(grooveHex);
  return ({ atMm, n, role = 'body' }) => {
    let c = base;
    if (role === 'groove') c = blend(base, groove, 0.65);
    else if (role === 'bevel') c = blend(base, bevel, 0.50);
    const stipple = 1 + 0.032 * n[1] + shift * hash3(atMm);
    return scale(c, clamp(stipple, 0.84, 1.18));
  };
}

/** Matte textured rubber / ebonite for recoil pads and pistol grip caps. */
export function matteRubber(hex = 0x252423, { bevelHex = 0x343331, grooveHex = 0x161515, shift = 0.018 } = {}) {
  const base = linear(hex), bevel = linear(bevelHex), groove = linear(grooveHex);
  return ({ atMm, n, role = 'body' }) => {
    let c = base;
    if (role === 'bevel') c = blend(base, bevel, 0.55);
    else if (role === 'groove') c = blend(base, groove, 0.65);
    return scale(c, clamp(1 + 0.03 * n[1] + shift * hash3(atMm), 0.85, 1.2));
  };
}

/** Bright brass bead for shotgun sights and accents. */
export function brassBead(hex = 0xdcb452, { shift = 0.02 } = {}) {
  const base = linear(hex);
  return ({ atMm, n }) => scale(base, clamp(1 + 0.06 * n[1] + shift * hash3(atMm), 0.85, 1.25));
}

/** Deep matte dark cavity for hollow bores and recessed receiver pockets. */
export function darkCavity(hex = 0x101113, { shift = 0.01 } = {}) {
  const base = linear(hex);
  return ({ atMm }) => scale(base, 1 + shift * hash3(atMm));
}

/** Warm muted ivory/bone spacer plate (classic Wingmaster contrast line). */
export function spacerIvory(hex = 0xb8b2a4, { shift = 0.015 } = {}) {
  const base = linear(hex);
  return ({ atMm, n }) => scale(base, clamp(1 + 0.03 * n[1] + shift * hash3(atMm), 0.85, 1.15));
}

/** Vivid crimson safety cue (preserved through look.c's figure shader). */
export function safetyRed(hex = 0xb0221e, { shift = 0.015 } = {}) {
  const base = linear(hex);
  return ({ atMm }) => scale(base, 1 + shift * hash3(atMm));
}

// --- Geometry & Manifold Helpers ---

function signedVolume6(faces) {
  let origin = null;
  for (const f of faces) {
    if (f.points.length >= 3) { origin = f.points[0]; break; }
  }
  if (!origin) return 0;
  let vol6 = 0;
  for (const { points } of faces) {
    const p0 = points[0];
    const rel0 = sub(p0, origin);
    for (let k = 1; k + 1 < points.length; k++) {
      vol6 += dot(rel0, cross(sub(points[k], p0), sub(points[k + 1], p0)));
    }
  }
  return vol6;
}

/** How far apart the lines from `p` to `q` and from `r` to `s` are at their nearest; `p` and `q` may be one point. */
function segmentsApart(p, q, r, s) {
  const u = sub(q, p), v = sub(s, r), w = sub(p, r);
  const [a, b, c, d, e] = [dot(u, u), dot(u, v), dot(v, v), dot(u, w), dot(v, w)], skew = a * c - b * b;
  const first = skew > 1e-12 * a * c ? clamp((b * e - c * d) / skew, 0, 1) : 0;
  const on = clamp((b * first + e) / c, 0, 1), back = a > 0 ? clamp((b * on - d) / a, 0, 1) : 0;
  return Math.hypot(...sub(add(w, scale(u, back)), scale(v, on)));
}

/** How near the line from `from` to `to` comes to the triangle `tri`: 0 where the two meet. */
export function segmentToTriangle(from, to, tri) {
  const n = facing(tri), long = Math.hypot(...n), edges = tri.map((p, k) => [p, tri[(k + 1) % 3]]);
  const over = (p) => edges.every(([a, b]) => dot(cross(sub(b, a), sub(p, a)), n) >= 0);
  const [up, down] = [from, to].map((p) => dot(sub(p, tri[0]), n) / long);
  if (up * down < 0 && over(blend(from, to, up / (up - down)))) return 0;
  // Else it is nearest at one of its ends or at an edge.
  return Math.min(...(over(from) ? [Math.abs(up)] : []), ...(over(to) ? [Math.abs(down)] : []), ...edges.map(([a, b]) => segmentsApart(from, to, a, b)));
}

/** The edges round what `finish` will draw of a face, which it fans from the first point: a triangle whose `facing` is
    under `sliver`, as of three points in a line, is left out there, and its points with it, so that a neighbour no
    longer meets them. */
function drawnOutline(points, sliver) {
  const drawn = (k) => k > 0 && k + 1 < points.length && Math.hypot(...facing([points[0], points[k], points[k + 1]])) >= sliver;
  return points.flatMap((p, k) => {
    if (k === 0) return [];
    const edges = drawn(k) ? [[p, points[k + 1]]] : [];
    if (drawn(k) !== drawn(k - 1)) edges.push(drawn(k) ? [points[0], p] : [p, points[0]]);
    return edges;
  });
}

/** Audits edge-manifoldness of a closed polyhedron as drawn: every undirected edge must have exactly 1 fwd and 1 rev half-edge. */
function auditManifold(faces, sliver) {
  const key = (p) => `${Math.round(p[0] * 100)},${Math.round(p[1] * 100)},${Math.round(p[2] * 100)}`;
  const edges = new Map();
  const addEdge = (a, b) => {
    const ka = key(a), kb = key(b);
    if (ka === kb) return;
    const forward = ka < kb;
    const eKey = forward ? `${ka}|${kb}` : `${kb}|${ka}`;
    let rec = edges.get(eKey);
    if (!rec) { rec = { fwd: 0, rev: 0 }; edges.set(eKey, rec); }
    if (forward) rec.fwd++;
    else rec.rev++;
  };
  for (const { points } of faces) for (const [a, b] of drawnOutline(points, sliver)) addEdge(a, b);
  let boundaryEdges = 0, nonManifoldEdges = 0;
  for (const { fwd, rev } of edges.values()) {
    const total = fwd + rev;
    if (total === 1) boundaryEdges++;
    else if (fwd !== 1 || rev !== 1) nonManifoldEdges++;
  }
  return { boundaryEdges, nonManifoldEdges, totalDefects: boundaryEdges + nonManifoldEdges };
}

function quadIsPlanarAndConvex([a, b, c, d], tolMm = 0.06) {
  const n = cross(sub(b, a), sub(c, a));
  const len = Math.hypot(...n);
  if (len < 1e-6) return false;
  const nu = scale(n, 1 / len);
  if (Math.abs(dot(sub(d, a), nu)) > tolMm) return false;
  const c0 = dot(cross(sub(b, a), sub(c, b)), nu);
  const c1 = dot(cross(sub(c, b), sub(d, c)), nu);
  const c2 = dot(cross(sub(d, c), sub(a, d)), nu);
  const c3 = dot(cross(sub(a, d), sub(b, a)), nu);
  return c0 > 1e-6 && c1 > 1e-6 && c2 > 1e-6 && c3 > 1e-6;
}

function splitQuad([a, b, c, d], refCenter) {
  // Choose diagonal that bulges outward from refCenter (or shorter diagonal if ambiguous).
  if (refCenter) {
    const mid = mean([a, b, c, d]);
    const out = unit(sub(mid, refCenter));
    const alongAC = dot(sub(add(a, c), add(b, d)), out) >= 0;
    return alongAC ? [[a, b, c], [a, c, d]] : [[a, b, d], [b, c, d]];
  }
  const dAC = Math.hypot(...sub(c, a));
  const dBD = Math.hypot(...sub(d, b));
  return dAC <= dBD ? [[a, b, c], [a, c, d]] : [[a, b, d], [b, c, d]];
}

/** The faces between two lines of points side by side, `a` along it and `b` back. A line of several points is kept
    whole, with the fan from the other: one face, and so one shade, wherever either line is a single edge. */
function strip(a, b) {
  if (b.length === 2) return [[b[0], ...a, b[1]]];
  if (a.length === 2) return [[...a, ...[...b].reverse()]];
  return [[a[0], a[1], b[1], b[0]], ...strip(a.slice(1), b.slice(1))];
}

/** Triangles over the flat region of `loops`, lists of indices into `at` (the outline counter-clockwise, then its
    holes clockwise): ears cut fattest first, then edges flipped until no sliver can be bettered, so that a face
    is lit as evenly as its shape allows. */
function triangulate(at, loops) {
  const side = (a, b, c) => (at[b][0] - at[a][0]) * (at[c][1] - at[a][1]) - (at[b][1] - at[a][1]) * (at[c][0] - at[a][0]);
  const far = (a, b) => Math.hypot(at[a][0] - at[b][0], at[a][1] - at[b][1]);
  const crosses = (a, b, c, d) => new Set([a, b, c, d]).size === 4 && side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0;
  const rims = loops.flatMap((loop) => loop.map((a, i) => [a, loop[(i + 1) % loop.length]]));
  let line = [...loops[0]];
  for (const hole of loops.slice(1)) {
    const [, i, j] = line.flatMap((a, i) => hole.map((b, j) => [far(a, b), i, j])).sort((p, q) => p[0] - q[0])
      .find(([, i, j]) => !rims.some(([c, d]) => crosses(line[i], hole[j], c, d)));
    line = [...line.slice(0, i + 1), ...hole.slice(j), ...hole.slice(0, j + 1), ...line.slice(i)];
  }
  const angle = (a, b, c) => { const u = [at[a][0] - at[b][0], at[a][1] - at[b][1]], v = [at[c][0] - at[b][0], at[c][1] - at[b][1]]; return Math.atan2(Math.abs(u[0] * v[1] - u[1] * v[0]), u[0] * v[0] + u[1] * v[1]); };
  const thin = (a, b, c) => Math.min(angle(a, b, c), angle(b, c, a), angle(c, a, b));
  const found = [];
  while (line.length > 3) {
    let best = -1, most = 0;
    line.forEach((b, i) => {
      const a = line.at(i - 1), c = line[(i + 1) % line.length];
      if (side(a, b, c) <= 1e-9 || thin(a, b, c) <= most) return;
      // A point on the cut itself is in the way too, or it would be left with nothing but points in line with it.
      if (line.some((p) => ![a, b, c].includes(p) && side(a, b, p) >= -1e-9 && side(b, c, p) >= -1e-9 && side(c, a, p) >= -1e-9)) return;
      best = i; most = thin(a, b, c);
    });
    if (best < 0) throw new Error('gunsmith: an outline crosses itself');
    found.push([line.at(best - 1), line[best], line[(best + 1) % line.length]]);
    line.splice(best, 1);
  }
  found.push(line);
  const held = new Set(rims.map(([a, b]) => `${a},${b}`));
  for (let round = 0, moved = true; moved && round < 100; round++) {
    moved = false;
    for (let i = 0; i < found.length; i++) {
      for (let k = 0; k < 3; k++) {
        const [a, b, c] = [found[i][k], found[i][(k + 1) % 3], found[i][(k + 2) % 3]];
        const j = held.has(`${a},${b}`) ? -1 : found.findIndex((t) => t.includes(a) && t.includes(b) && !t.includes(c));
        if (j < 0) continue;
        const d = found[j].find((p) => p !== a && p !== b);
        if (side(c, a, d) <= 1e-9 || side(d, b, c) <= 1e-9 || angle(a, c, b) + angle(a, d, b) <= Math.PI + 1e-6) continue;
        found[i] = [c, a, d]; found[j] = [d, b, c]; moved = true;
      }
    }
  }
  return found;
}

/** The faces that close a flat `ring`, wound as it is: one if every corner turns outward, else triangles, as a fan
    from its first point would miss a point in line with that one. */
function lidOf(ring) {
  const n = ring.length, normal = unit(facing(ring)), side = unit(sub(ring[1], ring[0])), up = cross(normal, side);
  const flat = ring.map((p) => [dot(sub(p, ring[0]), side), dot(sub(p, ring[0]), up)]);
  const turn = (k) => { const [a, b, c] = [flat.at(k - 1), flat[k], flat[(k + 1) % n]]; return (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]); };
  const whole = flat.every((_, k) => turn(k) > 1e-6) && ring.every((p) => Math.abs(dot(sub(p, ring[0]), normal)) < 0.02);
  const all = ring.map((_, k) => k);
  return (whole ? [all] : triangulate(flat, [all])).map((part) => part.map((k) => ring[k]));
}

/** `loop`, a simple outline of [z, y] with its solid on the left, each edge moved `by` into the solid. */
function mitred(loop, by) {
  const inward = loop.map(([z, y], i) => {
    const [z2, y2] = loop[(i + 1) % loop.length], long = Math.hypot(z2 - z, y2 - y);
    return [(y - y2) / long, (z2 - z) / long];
  });
  return loop.map(([z, y], i) => {
    const a = inward.at(i - 1), c = inward[i], k = by / Math.max(1 + a[0] * c[0] + a[1] * c[1], 0.5);
    return [z + (a[0] + c[0]) * k, y + (a[1] + c[1]) * k];
  });
}

/** The widest bevel up to `by` that leaves every edge of `loop`, and every gap between two, a quarter of its size:
    a wider one would turn a short edge about or carry one wall through another. */
function bevelFor(loop, by) {
  const n = loop.length, edgesOf = (points) => points.map((p, i) => [p, points[(i + 1) % n]].map(([z, y]) => [z, y, 0]));
  const before = edgesOf(loop);
  const fits = (bevel) => {
    const after = edgesOf(mitred(loop, bevel));
    return after.every(([a, b], i) => {
      const was = sub(before[i][1], before[i][0]);
      return dot(sub(b, a), was) >= 0.25 * dot(was, was)
        && after.every(([c, d], j) => j <= i + 1 || (j + 1) % n === i || segmentsApart(a, b, c, d) >= 0.25 * segmentsApart(...before[i], ...before[j]));
    });
  };
  let bevel = by;
  while (bevel > 0.01 && !fits(bevel)) bevel *= 0.8;
  return bevel > 0.01 ? bevel : 0;
}

// --- Gunsmith Datum Builder ---

/** Creates a blueprint-driven firearm builder in gunsmith mm. */
export function createGun({ name = 'firearm', gripOriginMm = [0, 0, 0], scale: gunScale = 1.0, bone = STATIC } = {}) {
  const mmToM = (p) => [
    (p[0] - gripOriginMm[0]) * 0.001 * gunScale,
    (p[1] - gripOriginMm[1]) * 0.001 * gunScale,
    (p[2] - gripOriginMm[2]) * 0.001 * gunScale,
  ];

  const parts = new Map(), laid = new Map();
  const overall = {
    min: [Infinity, Infinity, Infinity],
    max: [-Infinity, -Infinity, -Infinity],
    triangles: 0,
    solids: 0,
    flippedSolids: 0,
    boundaryEdges: 0,
    nonManifoldEdges: 0,
    zeroVolumeSolids: 0,
    defectSolids: [],
  };
  let currentPart = 'root';

  function recordPart(partName, points, triCount) {
    let entry = parts.get(partName);
    if (!entry) {
      entry = {
        name: partName,
        min: [Infinity, Infinity, Infinity],
        max: [-Infinity, -Infinity, -Infinity],
        triangles: 0,
        solids: 0,
      };
      parts.set(partName, entry);
    }
    entry.triangles += triCount;
    overall.triangles += triCount;
    for (const p of points) {
      for (let i = 0; i < 3; i++) {
        if (p[i] < entry.min[i]) entry.min[i] = p[i];
        if (p[i] > entry.max[i]) entry.max[i] = p[i];
        if (p[i] < overall.min[i]) overall.min[i] = p[i];
        if (p[i] > overall.max[i]) overall.max[i] = p[i];
      }
    }
  }

  /** Groups solids under a named sub-assembly for telemetry. */
  function part(partName, fn) {
    const prev = currentPart;
    currentPart = partName;
    try { return fn(); } finally { currentPart = prev; }
  }

  /** Verifies outward CCW winding, positive non-zero volume & strict 2-manifoldness in mm, then emits thin:false facets.
      `inward`: the faces are wound from inside, as of a primitive whose stations run toward the butt. */
  function emitSolid(rawFaces, defaultMat, { partName = currentPart, layer = 0, refCenter = null, allowOpen = false, strict = true, inward = false } = {}) {
    if (rawFaces.length === 0) return;

    // Normalize non-planar / non-convex quads into clean triangles while keeping planar convex quads intact.
    const faces = [];
    for (const f of rawFaces) {
      const pts = f.points;
      if (pts.length < 3) continue;
      if (pts.length === 4 && !quadIsPlanarAndConvex(pts)) {
        for (const tri of splitQuad(pts, refCenter)) {
          if (Math.hypot(...facing(tri)) > 1e-4) faces.push({ ...f, points: tri });
        }
      } else {
        if (Math.hypot(...facing(pts)) > 1e-4) faces.push(f);
      }
    }

    if (inward) for (const f of faces) f.points = [...f.points].reverse();
    const vol6 = signedVolume6(faces);
    const zeroVolume = Math.abs(vol6) < 1e-3;
    const flipped = vol6 < 0;
    if (flipped) {
      overall.flippedSolids++;
      for (const f of faces) f.points = [...f.points].reverse();
    }

    const manifold = auditManifold(faces, SLIVER / (0.001 * gunScale) ** 2);
    if (!allowOpen) {
      overall.boundaryEdges += manifold.boundaryEdges;
      overall.nonManifoldEdges += manifold.nonManifoldEdges;
    }
    if (zeroVolume) overall.zeroVolumeSolids++;
    if ((!allowOpen && manifold.totalDefects > 0) || zeroVolume) {
      const defect = { partName, ...manifold, volMm3: vol6 / 6, zeroVolume };
      overall.defectSolids.push(defect);
      if (strict) {
        throw new Error(
          `gunsmith.emitSolid(${partName}): invalid solid ` +
          `(boundary=${manifold.boundaryEdges}, nonManifold=${manifold.nonManifoldEdges}, vol=${(vol6 / 6).toFixed(3)} mm^3)`,
        );
      }
    }

    overall.solids++;
    let entry = parts.get(partName);
    if (!entry) {
      entry = { name: partName, min: [Infinity, Infinity, Infinity], max: [-Infinity, -Infinity, -Infinity], triangles: 0, solids: 0 };
      parts.set(partName, entry);
    }
    entry.solids++;

    if (!laid.has(partName)) laid.set(partName, []);
    for (const f of faces) {
      const ptsMm = f.points;
      const nRaw = facing(ptsMm);
      const nLen = Math.hypot(...nRaw);
      if (nLen < 1e-4) continue;
      const n = scale(nRaw, 1 / nLen);
      const atMm = f.atMm ?? mean(ptsMm);
      const mat = f.mat ?? defaultMat;
      const colour = typeof mat === 'function' ? mat({ atMm, n, role: f.role ?? 'body', meta: f.meta ?? {} }) : mat;
      const ptsM = ptsMm.map(mmToM);
      facet(ptsM, bone, colour, layer, false);
      laid.get(partName).push(ptsM);
      recordPart(partName, ptsMm, ptsMm.length - 2);
    }
  }

  // --- Primitive 1: Revolved Lathe (Solid, Annular Ring, Fluted/Knurled, or Hollow Bore) ---

  function lathe(rawStations, mat, {
    axisY = 0, axisX = 0, sides = 10, angleOffset, flutes = null,
    hollowBore = null, endMat = mat, bevelDeg = 22, partName = currentPart,
  } = {}) {
    const stations = rawStations.map((s) => (Array.isArray(s) ? { z: s[0], r: s[1] } : s));
    const N = flutes ? flutes.count * 2 : sides;
    const off = angleOffset ?? (N % 4 === 0 ? 0.5 : 0);
    const isAnnular = stations.some((s) => (s.rInner ?? 0) > 0);

    const makeRing = (z, r, fluted = false) => Array.from({ length: N }, (_, k) => {
      const a = ((k + off) / N) * 2 * Math.PI;
      const rad = fluted && flutes && (k % 2 === 1) ? r - flutes.depth : r;
      return [axisX + Math.cos(a) * rad, axisY + Math.sin(a) * rad, z];
    });

    const outerRings = stations.map((s) => makeRing(s.z, s.r, Boolean(s.fluted)));
    const faces = [];

    // Outer revolved wall.
    for (let i = 0; i + 1 < stations.length; i++) {
      const s0 = stations[i], s1 = stations[i + 1];
      const dz = Math.abs(s1.z - s0.z);
      const dr = Math.abs(s1.r - s0.r);
      const slopeDeg = Math.atan2(dr, Math.max(dz, 1e-4)) / DEG;
      const segFluted = Boolean(s0.fluted || s1.fluted);
      const role = s1.role ?? s0.role ?? (segFluted ? 'knurl' : (dr > 0.15 && slopeDeg >= bevelDeg && slopeDeg < 88 ? 'bevel' : 'body'));
      const segMat = s1.mat ?? s0.mat ?? mat;
      for (let k = 0; k < N; k++) {
        const next = (k + 1) % N;
        faces.push({
          points: [outerRings[i][k], outerRings[i][next], outerRings[i + 1][next], outerRings[i + 1][k]],
          role,
          mat: segMat,
          meta: { peak: k % 2 === 0, k, seg: i },
        });
      }
    }

    if (isAnnular) {
      const innerRings = stations.map((s) => makeRing(s.z, s.rInner ?? (s.r - 2), false));
      // Inner bore wall (opposite winding).
      for (let i = 0; i + 1 < stations.length; i++) {
        for (let k = 0; k < N; k++) {
          const next = (k + 1) % N;
          faces.push({
            points: [innerRings[i][next], innerRings[i][k], innerRings[i + 1][k], innerRings[i + 1][next]],
            role: 'body',
            mat: endMat,
          });
        }
      }
      // Rear & front annular caps.
      for (let k = 0; k < N; k++) {
        const next = (k + 1) % N;
        faces.push({
          points: [outerRings[0][next], outerRings[0][k], innerRings[0][k], innerRings[0][next]],
          role: 'bevel',
          mat: endMat,
        });
        const last = outerRings.length - 1;
        faces.push({
          points: [outerRings[last][k], outerRings[last][next], innerRings[last][next], innerRings[last][k]],
          role: 'bevel',
          mat: endMat,
        });
      }
    } else {
      // Rear solid cap (fan to center — always valid even for fluted profiles).
      const z0 = stations[0].z;
      const c0 = [axisX, axisY, z0];
      for (let k = 0; k < N; k++) {
        const next = (k + 1) % N;
        faces.push({ points: [c0, outerRings[0][next], outerRings[0][k]], role: 'end', mat: endMat });
      }

      // Front cap: either solid or true 3D recessed hollow bore.
      const last = stations.length - 1;
      const zEnd = stations[last].z;
      if (hollowBore) {
        const {
          rInner,
          depth,
          crownChamfer = 0.8,
          boreMat = darkCavity(),
          faceMat = mat,
        } = hollowBore;
        const rLip = Math.min(stations[last].r - 0.1, rInner + crownChamfer);
        const dir = zEnd >= stations[0].z ? -1 : 1; // inward direction from muzzle
        const lipRing = makeRing(zEnd, rLip, false);
        const crownRing = makeRing(zEnd + dir * crownChamfer, rInner, false);
        const backRing = makeRing(zEnd + dir * depth, rInner, false);
        const cBack = [axisX, axisY, zEnd + dir * depth];

        for (let k = 0; k < N; k++) {
          const next = (k + 1) % N;
          // Flat muzzle rim
          faces.push({ points: [outerRings[last][k], outerRings[last][next], lipRing[next], lipRing[k]], role: 'bevel', mat: faceMat });
          // Crown chamfer
          faces.push({ points: [lipRing[k], lipRing[next], crownRing[next], crownRing[k]], role: 'bevel', mat: faceMat });
          // Deep inner bore wall
          faces.push({ points: [crownRing[k], crownRing[next], backRing[next], backRing[k]], role: 'cavity', mat: boreMat });
          // Bore back cap
          faces.push({ points: [backRing[k], backRing[next], cBack], role: 'cavity', mat: boreMat });
        }
      } else {
        const c1 = [axisX, axisY, zEnd];
        for (let k = 0; k < N; k++) {
          const next = (k + 1) % N;
          faces.push({ points: [c1, outerRings[last][k], outerRings[last][next]], role: 'end', mat: endMat });
        }
      }
    }

    const zMid = 0.5 * (stations[0].z + stations.at(-1).z);
    emitSolid(faces, mat, { partName, refCenter: [axisX, axisY, zMid], inward: stations[0].z > stations.at(-1).z });
  }

  // --- Primitive 2: Watertight Open-Top U-Channel Revolved Solid (Corncob Forend) ---

  function uChannelLathe(stations, mat, {
    axisY = -27.0, innerR = 13.4, outerFacets = 7, innerFacets = 4, partName = currentPart,
  } = {}) {
    // Build outer arc from left-top (+x, topY) down around bottom (-y) to right-top (-x, topY),
    // and a true vertical-sided semicircular inner U-trough whose chords stay strictly >= innerR from (0, axisY).
    const rArc = innerR / Math.cos(Math.PI / (2 * innerFacets));
    const buildStation = (s) => {
      const dy = clamp(s.topY - axisY, -s.outerR * 0.92, s.outerR * 0.92);
      const aTop = Math.asin(dy / s.outerR); // radians above horizontal on +x side
      const aStart = aTop;
      const aEnd = -Math.PI - aTop; // sweeps under bottom (-PI/2) to -x side
      const outer = Array.from({ length: outerFacets + 1 }, (_, j) => {
        const a = aStart + (aEnd - aStart) * (j / outerFacets);
        return [Math.cos(a) * s.outerR, axisY + Math.sin(a) * s.outerR, s.z];
      });
      // Inner U-trough: vertical left wall [+innerR, topY] -> [+innerR, axisY],
      // circumscribed semicircular bottom arc (0..-PI), vertical right wall [-innerR, axisY] -> [-innerR, topY].
      const inner = [[innerR, s.topY, s.z]];
      for (let j = 0; j <= innerFacets; j++) {
        const a = -Math.PI * (j / innerFacets);
        const rad = (j === 0 || j === innerFacets) ? innerR : rArc;
        inner.push([Math.cos(a) * rad, axisY + Math.sin(a) * rad, s.z]);
      }
      inner.push([-innerR, s.topY, s.z]);
      // Closed cross-section loop: outer[0..O-1] -> inner[I-1..0]
      const loop = [...outer, ...[...inner].reverse()];
      return { outer, inner, loop };
    };

    const rings = stations.map(buildStation);
    const O = outerFacets + 1;
    const I = innerFacets + 3;
    const L = O + I;
    const faces = [];

    // Loft side walls along loop.
    for (let r = 0; r + 1 < rings.length; r++) {
      const s0 = stations[r], s1 = stations[r + 1];
      const inGroove = Boolean(s0.groove || s1.groove);
      const L0 = rings[r].loop, L1 = rings[r + 1].loop;
      for (let k = 0; k < L; k++) {
        const next = (k + 1) % L;
        let role = 'body';
        if (k < outerFacets) {
          role = inGroove ? 'groove' : (s1.role ?? s0.role ?? 'body');
        } else if (k === outerFacets || k === L - 1) {
          role = inGroove ? 'groove' : 'bevel'; // top wooden rails
        } else {
          role = 'groove'; // inner trough shadow
        }
        faces.push({
          points: [L0[next], L0[k], L1[k], L1[next]],
          role,
          mat: s1.mat ?? s0.mat ?? mat,
        });
      }
    }

    // Watertight radial triangulation for both U-shaped end caps (outer[0..O-1] <-> inner[0..I-1]).
    const capEnd = ({ outer, inner }, flip, role) => {
      // Map each outer index j to monotonic inner index idx(j) in [0..I-1].
      let j = 0, m = 0;
      const tris = [];
      while (j < O - 1 || m < I - 1) {
        const nextJ = (j + 1) / (O - 1);
        const nextM = (m + 1) / (I - 1);
        if (j < O - 1 && (m >= I - 1 || nextJ <= nextM)) {
          tris.push([outer[j], outer[j + 1], inner[m]]);
          j++;
        } else {
          tris.push([outer[j], inner[m + 1], inner[m]]);
          m++;
        }
      }
      for (const t of tris) {
        faces.push({ points: flip ? [...t].reverse() : t, role, mat });
      }
    };

    capEnd(rings[0], false, 'bevel');
    capEnd(rings.at(-1), true, 'bevel');

    const zMid = 0.5 * (stations[0].z + stations.at(-1).z);
    emitSolid(faces, mat, { partName, refCenter: [0, axisY, zMid] });
  }

  // --- Primitive 3: Milled Steel Receiver with True 3D Recessed Ejection & Loading Ports ---

  function milledReceiver({
    stations,
    mat,
    cavityMat = darkCavity(),
    ejectionPort = null, // { zStart, zEnd, yBot, yTop, depth, chamfer, bevelIn }
    loadingPort = null,  // { zStart, zEnd, halfWidth, depth, bevelIn }
    partName = currentPart,
  }) {
    // 13-vertex cross-section aligned with ejection port (yBot, yTop) on -x wall
    // and loading port (±loadW) on -y belly (left +x flank is a clean unbroken flat steel slab):
    //  0: (+wCrest,    yT)         top flat crest left
    //  1: (+wShoulder, yShoulder)  upper left crown bevel
    //  2: (+W,         yPortTop)   top of left flat wall
    //  3: (+W,         yBotBevel)  bottom of left flat wall
    //  4: (+wBotFlat,  yB)         bottom-left bevel corner
    //  5: (+wLoad,     yB)         loading port left edge
    //  6: (-wLoad,     yB)         loading port right edge
    //  7: (-wBotFlat,  yB)         bottom-right bevel corner
    //  8: (-W,         yBotBevel)  bottom of right flat wall
    //  9: (-W,         yPortBot)   ejection port bottom edge (-x)
    // 10: (-W,         yPortTop)   ejection port top edge (-x)
    // 11: (-wShoulder, yShoulder)  upper right crown bevel
    // 12: (-wCrest,    yT)         top flat crest right

    const N = 13;
    const portYBot = ejectionPort ? ejectionPort.yBot : -13.0;
    const portYTop = ejectionPort ? ejectionPort.yTop : 9.0;
    const loadW = loadingPort ? loadingPort.halfWidth : 11.5;

    const ringOf = (s) => {
      const W = s.halfWidth;
      const yT = s.yTop, yB = s.yBot;
      const h = Math.max(yT - yB, 1.0);
      const zTop = s.zTop ?? s.z;
      const zBot = s.zBot ?? s.z;
      const zAt = (y) => zBot + clamp((y - yB) / h, 0, 1) * (zTop - zBot);

      const wCrest = W * (s.crestFrac ?? 0.31);
      const wShoulder = W * (s.shoulderFrac ?? 0.78);
      const bevelBot = Math.min(s.bevelBot ?? 3.4, h * 0.22, W * 0.25);
      const wBotFlat = Math.max(W - bevelBot, wCrest + 0.5);
      const wLoadCur = Math.min(loadW, wBotFlat - 0.6);

      // Keep portYTop/portYBot exact in the straight body, smoothly mapped in the tapered rear arch.
      const inStraight = s.straight !== false && (yT - portYTop) > 2.0 && (portYBot - yB) > bevelBot + 1.0;
      const yPT = inStraight ? portYTop : yB + h * 0.72;
      const yPB = inStraight ? portYBot : yB + h * 0.38;
      const yBB = yB + bevelBot;
      const ySh = yPT + (yT - yPT) * 0.66;

      const pt = (x, y) => [x, y, zAt(y)];
      return [
        pt(wCrest, yT),       // 0
        pt(wShoulder, ySh),   // 1
        pt(W, yPT),           // 2
        pt(W, yBB),           // 3
        pt(wBotFlat, yB),     // 4
        pt(wLoadCur, yB),     // 5
        pt(-wLoadCur, yB),    // 6
        pt(-wBotFlat, yB),    // 7
        pt(-W, yBB),          // 8
        pt(-W, yPB),          // 9
        pt(-W, yPT),          // 10
        pt(-wShoulder, ySh),  // 11
        pt(-wCrest, yT),      // 12
      ];
    };

    const rings = stations.map(ringOf);
    const faces = [];

    // Determine which segment index ranges hold the ejection port and loading port.
    const zOf = (i) => stations[i].z ?? stations[i].zTop;
    const eps = 0.05;
    const isEjSeg = (i) => ejectionPort && zOf(i) >= ejectionPort.zStart - eps && zOf(i + 1) <= ejectionPort.zEnd + eps;
    const isLoadSeg = (i) => loadingPort && zOf(i) >= loadingPort.zStart - eps && zOf(i + 1) <= loadingPort.zEnd + eps;

    // Indices of ejection port start/end stations for clean chamfered port integration.
    let ejFirst = -1, ejLast = -1;
    if (ejectionPort) {
      for (let i = 0; i + 1 < stations.length; i++) {
        if (isEjSeg(i)) {
          if (ejFirst < 0) ejFirst = i;
          ejLast = i + 1;
        }
      }
    }
    let ldFirst = -1, ldLast = -1;
    if (loadingPort) {
      for (let i = 0; i + 1 < stations.length; i++) {
        if (isLoadSeg(i)) {
          if (ldFirst < 0) ldFirst = i;
          ldLast = i + 1;
        }
      }
    }

    const bevelStrips = new Set([0, 1, 3, 7, 10, 11]); // crown bevels & bottom corner bevels

    // Emit outer shell strips, skipping the two recessed port windows (and stitching adjacent port edges cleanly).
    for (let i = 0; i + 1 < rings.length; i++) {
      const R0 = rings[i], R1 = rings[i + 1];
      const frontBevel = stations[i + 1].role === 'bevel' || stations[i].role === 'bevel';
      for (let k = 0; k < N; k++) {
        const next = (k + 1) % N;
        // Skip ejection port window strip (k === 9: v9 -> v10 on -x flank) across port span.
        if (k === 9 && isEjSeg(i)) continue;
        // Skip loading port window strip (k === 5: v5 -> v6 on -y underside) across loading port span.
        if (k === 5 && isLoadSeg(i)) continue;

        // If right-wall segment immediately precedes or follows ejection port, stitch to chamfer vertices cleanly!
        if (k === 9 && ejectionPort && (i + 1 === ejFirst || i === ejLast)) {
          const c = ejectionPort.chamfer ?? 4.5;
          if (i + 1 === ejFirst) {
            const p0 = R0[9], p1 = R0[10];
            const qA = R1[9], qD = R1[10];
            const qB = [qA[0], qA[1] + c, qA[2]];
            const qC = [qD[0], qD[1] - c, qD[2]];
            faces.push({ points: [p0, qA, qB], role: 'body', mat });
            faces.push({ points: [p0, qB, p1], role: 'body', mat });
            faces.push({ points: [p1, qB, qC], role: 'body', mat });
            faces.push({ points: [p1, qC, qD], role: 'body', mat });
          } else {
            const pA = R0[9], pD = R0[10];
            const pB = [pA[0], pA[1] + c, pA[2]];
            const pC = [pD[0], pD[1] - c, pD[2]];
            const q0 = R1[9], q1 = R1[10];
            faces.push({ points: [pA, q0, pB], role: 'body', mat });
            faces.push({ points: [pB, q0, q1], role: 'body', mat });
            faces.push({ points: [pB, q1, pC], role: 'body', mat });
            faces.push({ points: [pC, q1, pD], role: 'body', mat });
          }
          continue;
        }

        const role = frontBevel ? 'bevel' : (bevelStrips.has(k) ? 'bevel' : 'body');
        faces.push({ points: [R0[next], R0[k], R1[k], R1[next]], role, mat });
      }
    }

    // Build True 3D Recessed Right Ejection Port (-x wall, corner-chamfered octagonal cavity).
    if (ejectionPort && ejFirst >= 0 && ejLast > ejFirst) {
      const { depth = 5.0, chamfer: c = 4.5, bevelIn = 1.6, inset = 0.8 } = ejectionPort;
      const xW = rings[ejFirst][9][0]; // -W
      const yB = rings[ejFirst][9][1];
      const yT = rings[ejFirst][10][1];
      const z0 = rings[ejFirst][9][2];
      const z1 = rings[ejLast][9][2];

      const pRB = rings[ejFirst][9];
      const pRBz = rings[ejFirst + 1][9];
      const pRBy = [xW, yB + c, z0];
      const pFB = rings[ejLast][9];
      const pFBz = rings[ejLast - 1][9];
      const pFBy = [xW, yB + c, z1];
      const pFT = rings[ejLast][10];
      const pFTz = rings[ejLast - 1][10];
      const pFTy = [xW, yT - c, z1];
      const pRT = rings[ejFirst][10];
      const pRTz = rings[ejFirst + 1][10];
      const pRTy = [xW, yT - c, z0];

      // Corner triangles filling the 4 chamfers between the rectangular opening and the octagonal rim.
      faces.push({ points: [pRB, pRBz, pRBy], role: 'body', mat });
      faces.push({ points: [pFBz, pFB, pFBy], role: 'body', mat });
      faces.push({ points: [pFT, pFTz, pFTy], role: 'body', mat });
      faces.push({ points: [pRTz, pRT, pRTy], role: 'body', mat });

      // Ordered outer perimeter ring O of the octagonal opening (including intermediate z stations along top/bottom).
      const O = [];
      for (let i = ejFirst + 1; i <= ejLast - 1; i++) O.push(rings[i][9]);
      O.push(pFBy, pFTy);
      for (let i = ejLast - 1; i >= ejFirst + 1; i--) O.push(rings[i][10]);
      O.push(pRTy, pRBy);

      const yMid = 0.5 * (yB + yT), zMid = 0.5 * (z0 + z1);
      const shrink = (p, dx, shrinkAmt) => {
        const dy = p[1] - yMid, dz = p[2] - zMid;
        const sy = Math.abs(dy) > 0.1 ? Math.sign(dy) * Math.max(Math.abs(dy) - shrinkAmt, 0) : dy;
        const sz = Math.abs(dz) > 0.1 ? Math.sign(dz) * Math.max(Math.abs(dz) - shrinkAmt, 0) : dz;
        return [p[0] + dx, yMid + sy, zMid + sz];
      };
      const M = O.map((p) => shrink(p, bevelIn, inset));
      const I = M.map((p) => [xW + depth, p[1], p[2]]);

      for (let k = 0; k < O.length; k++) {
        const next = (k + 1) % O.length;
        faces.push({ points: [O[k], O[next], M[next], M[k]], role: 'bevel', mat });
        faces.push({ points: [M[k], M[next], I[next], I[k]], role: 'cavity', mat: cavityMat });
      }
      const floorCenter = [xW + depth, yMid, zMid];
      for (let k = 0; k < I.length; k++) {
        const next = (k + 1) % I.length;
        faces.push({ points: [floorCenter, I[k], I[next]], role: 'cavity', mat: cavityMat });
      }
    }

    // Build True 3D Recessed Bottom Loading Port (-y underside).
    if (loadingPort && ldFirst >= 0 && ldLast > ldFirst) {
      const { depth = 10.0, bevelIn = 1.8, inset = 1.0 } = loadingPort;
      const yFloor = rings[ldFirst][5][1];
      const z0 = rings[ldFirst][5][2], z1 = rings[ldLast][5][2];
      const zMid = 0.5 * (z0 + z1);

      const O = [];
      for (let i = ldFirst; i <= ldLast; i++) O.push(rings[i][5]);
      for (let i = ldLast; i >= ldFirst; i--) O.push(rings[i][6]);

      const shrink = (p, dy, shrinkAmt) => {
        const sx = Math.sign(p[0]) * Math.max(Math.abs(p[0]) - shrinkAmt, 0);
        const dz = p[2] - zMid;
        const sz = Math.abs(dz) > 0.1 ? Math.sign(dz) * Math.max(Math.abs(dz) - shrinkAmt, 0) : dz;
        return [sx, p[1] + dy, zMid + sz];
      };
      const M = O.map((p) => shrink(p, bevelIn, inset));
      const I = M.map((p) => [p[0], yFloor + depth, p[2]]);

      for (let k = 0; k < O.length; k++) {
        const next = (k + 1) % O.length;
        faces.push({ points: [O[k], O[next], M[next], M[k]], role: 'bevel', mat });
        faces.push({ points: [M[k], M[next], I[next], I[k]], role: 'cavity', mat: cavityMat });
      }
      const roofCenter = [0, yFloor + depth, zMid];
      for (let k = 0; k < I.length; k++) {
        const next = (k + 1) % I.length;
        faces.push({ points: [roofCenter, I[k], I[next]], role: 'cavity', mat: cavityMat });
      }
    }

    // Rear and front receiver end caps (matching outward shell winding).
    const cRear = mean(rings[0]);
    const cFront = mean(rings.at(-1));
    for (let k = 0; k < N; k++) {
      const next = (k + 1) % N;
      faces.push({ points: [cRear, rings[0][k], rings[0][next]], role: 'end', mat });
      faces.push({ points: [cFront, rings.at(-1)[next], rings.at(-1)[k]], role: 'end', mat });
    }

    const zCenter = 0.5 * (zOf(0) + zOf(stations.length - 1));
    emitSolid(faces, mat, { partName, refCenter: [0, -10, zCenter] });
  }

  // --- Primitive 4: Sculpted Ergonomic Buttstock / Pad Loft ---

  function sculptedStock(stations, mat, { partName = currentPart } = {}) {
    // 10-vertex smooth ergonomic cross-section: narrow rounded comb crest, two convex cheek stations
    // (at 68% and 28% height so light rolls smoothly across walnut cheeks without a mid-ridge), and rounded belly.
    const ringOf = (s) => {
      const yT = s.yTop, yB = s.yBot;
      const h = yT - yB;
      const shift = s.zBotShift ?? 0;
      const pt = (x, y) => [x, y, s.z + (1 - clamp((y - yB) / Math.max(h, 1e-4), 0, 1)) * shift];
      const yTopRoll = yT - h * (s.topRollFrac ?? 0.08);
      const yUpper = yB + h * (s.upperFrac ?? 0.68);
      const yLower = yB + h * (s.lowerFrac ?? 0.28);
      const crestW = s.topW * (s.crestFrac ?? 0.46);
      const upperW = s.upperW ?? (s.midW * 0.94);
      const lowerW = s.lowerW ?? (s.midW * 0.97);
      const bellyW = s.botW * (s.bellyFrac ?? 0.58);
      return [
        pt(crestW, yT),         // 0 comb crest left
        pt(s.topW, yTopRoll),   // 1 upper comb roll left
        pt(upperW, yUpper),     // 2 upper convex cheek left
        pt(lowerW, yLower),     // 3 lower convex cheek left
        pt(bellyW, yB),         // 4 belly left
        pt(-bellyW, yB),        // 5 belly right
        pt(-lowerW, yLower),    // 6 lower convex cheek right
        pt(-upperW, yUpper),    // 7 upper convex cheek right
        pt(-s.topW, yTopRoll),  // 8 upper comb roll right
        pt(-crestW, yT),        // 9 comb crest right
      ];
    };

    const rings = stations.map(ringOf);
    const N = 10;
    const faces = [];

    for (let i = 0; i + 1 < rings.length; i++) {
      const R0 = rings[i], R1 = rings[i + 1];
      const segMat = stations[i + 1].mat ?? stations[i].mat ?? mat;
      const segRole = stations[i + 1].role ?? stations[i].role ?? 'body';
      for (let k = 0; k < N; k++) {
        const next = (k + 1) % N;
        const role = segRole !== 'body' ? segRole : ((k === 0 || k === 8) ? 'bevel' : 'body');
        faces.push({ points: [R0[next], R0[k], R1[k], R1[next]], role, mat: segMat });
      }
    }

    const c0 = mean(rings[0]), c1 = mean(rings.at(-1));
    for (let k = 0; k < N; k++) {
      const next = (k + 1) % N;
      faces.push({ points: [c0, rings[0][k], rings[0][next]], role: 'end', mat: stations[0].mat ?? mat });
      faces.push({ points: [c1, rings.at(-1)[next], rings.at(-1)[k]], role: 'end', mat: stations.at(-1).mat ?? mat });
    }

    const zMid = 0.5 * (stations[0].z + stations.at(-1).z);
    emitSolid(faces, mat, { partName, refCenter: [0, -70, zMid], inward: stations[0].z > stations.at(-1).z });
  }

  // --- Primitive 5: Swept Beveled Strip along a 2D [z, y] Path ---

  function sweepStrip(path, width, thick, mat, { bevel = 0, closed = false, xOffset = 0, partName = currentPart } = {}) {
    const nPts = path.length;
    const hw = width * 0.5, ht = thick * 0.5;
    const b = bevel > 0 ? Math.min(bevel, hw * 0.45, ht * 0.45) : 0;
    const profile = b > 0
      ? [
        [hw - b, ht], [hw, ht - b], [hw, -ht + b], [hw - b, -ht],
        [-hw + b, -ht], [-hw, -ht + b], [-hw, ht - b], [-hw + b, ht],
      ]
      : [[hw, ht], [hw, -ht], [-hw, -ht], [-hw, ht]];
    const M = profile.length;

    const segNormal = (a, bPt) => {
      const dz = bPt[0] - a[0], dy = bPt[1] - a[1];
      const len = Math.hypot(dz, dy) || 1;
      return [-dy / len, dz / len];
    };

    const rings = path.map((p, i) => {
      let nz = 0, ny = 0;
      const nIn = i > 0 ? segNormal(path[i - 1], p) : (closed ? segNormal(path[nPts - 1], p) : null);
      const nOut = i + 1 < nPts ? segNormal(p, path[i + 1]) : (closed ? segNormal(p, path[0]) : null);
      if (nIn && nOut) {
        const sumZ = nIn[0] + nOut[0], sumY = nIn[1] + nOut[1];
        const sumLen = Math.hypot(sumZ, sumY);
        if (sumLen > 1e-4) {
          nz = sumZ / sumLen; ny = sumY / sumLen;
          const miter = 1 / Math.max(nz * nOut[0] + ny * nOut[1], 0.55);
          nz *= miter; ny *= miter;
        } else {
          [nz, ny] = nOut;
        }
      } else {
        [nz, ny] = nOut ?? nIn ?? [0, 1];
      }
      const wScale = p[2] ?? 1.0;
      const tScale = p[3] ?? 1.0;
      return profile.map(([lx, ly]) => [
        xOffset + lx * wScale,
        p[1] + ny * ly * tScale,
        p[0] + nz * ly * tScale,
      ]);
    });

    const faces = [];
    const segCount = closed ? nPts : nPts - 1;
    for (let i = 0; i < segCount; i++) {
      const R0 = rings[i], R1 = rings[(i + 1) % nPts];
      for (let k = 0; k < M; k++) {
        const next = (k + 1) % M;
        const role = b > 0 && (k % 2 === 0) ? 'bevel' : 'body';
        faces.push({ points: [R0[next], R0[k], R1[k], R1[next]], role, mat });
      }
    }

    if (!closed) {
      const c0 = mean(rings[0]), c1 = mean(rings.at(-1));
      for (let k = 0; k < M; k++) {
        const next = (k + 1) % M;
        faces.push({ points: [c0, rings[0][k], rings[0][next]], role: 'end', mat });
        faces.push({ points: [c1, rings.at(-1)[next], rings.at(-1)[k]], role: 'end', mat });
      }
    }

    emitSolid(faces, mat, { partName });
  }

  // --- Primitive 6a: Horizontal X-Axis Cylinder (Pins, Safety, Rivets, Swivel Eyes) ---

  function cylinderX(z, y, x0, x1, r, sides = 8, mat, { bevel = 0, partName = currentPart } = {}) {
    const lo = Math.min(x0, x1), hi = Math.max(x0, x1);
    const b = bevel > 0 ? Math.min(bevel, (hi - lo) * 0.35, r * 0.45) : 0;
    const xs = b > 0
      ? [[lo, r - b, 'bevel'], [lo + b, r, 'body'], [hi - b, r, 'body'], [hi, r - b, 'bevel']]
      : [[lo, r, 'body'], [hi, r, 'body']];
    const off = sides % 4 === 0 ? 0.5 : 0;
    const rings = xs.map(([x, rad]) => Array.from({ length: sides }, (_, k) => {
      const a = ((k + off) / sides) * 2 * Math.PI;
      return [x, y + Math.cos(a) * rad, z + Math.sin(a) * rad];
    }));

    const faces = [];
    for (let i = 0; i + 1 < rings.length; i++) {
      const role = xs[i][2] === 'bevel' || xs[i + 1][2] === 'bevel' ? 'bevel' : 'body';
      for (let k = 0; k < sides; k++) {
        const next = (k + 1) % sides;
        faces.push({ points: [rings[i][k], rings[i][next], rings[i + 1][next], rings[i + 1][k]], role, mat });
      }
    }
    const c0 = [lo, y, z], c1 = [hi, y, z];
    for (let k = 0; k < sides; k++) {
      const next = (k + 1) % sides;
      faces.push({ points: [c0, rings[0][next], rings[0][k]], role: 'end', mat });
      faces.push({ points: [c1, rings.at(-1)[k], rings.at(-1)[next]], role: 'end', mat });
    }
    emitSolid(faces, mat, { partName, refCenter: [0.5 * (lo + hi), y, z] });
  }

  // --- Primitive 6b: Vertical Y-Axis Cylinder (Swivel Posts, Sight Bead Stem) ---

  function cylinderY(x, z, y0, y1, r, sides = 8, mat, { bevel = 0, partName = currentPart } = {}) {
    const lo = Math.min(y0, y1), hi = Math.max(y0, y1);
    const b = bevel > 0 ? Math.min(bevel, (hi - lo) * 0.35, r * 0.45) : 0;
    const ys = b > 0
      ? [[lo, r - b, 'bevel'], [lo + b, r, 'body'], [hi - b, r, 'body'], [hi, r - b, 'bevel']]
      : [[lo, r, 'body'], [hi, r, 'body']];
    const off = sides % 4 === 0 ? 0.5 : 0;
    const rings = ys.map(([y, rad]) => Array.from({ length: sides }, (_, k) => {
      const a = ((k + off) / sides) * 2 * Math.PI;
      return [x + Math.cos(a) * rad, y, z + Math.sin(a) * rad];
    }));
    const faces = [];
    for (let i = 0; i + 1 < rings.length; i++) {
      const role = ys[i][2] === 'bevel' || ys[i + 1][2] === 'bevel' ? 'bevel' : 'body';
      for (let k = 0; k < sides; k++) {
        const next = (k + 1) % sides;
        faces.push({ points: [rings[i][next], rings[i][k], rings[i + 1][k], rings[i + 1][next]], role, mat });
      }
    }
    const c0 = [x, lo, z], c1 = [x, hi, z];
    for (let k = 0; k < sides; k++) {
      const next = (k + 1) % sides;
      faces.push({ points: [c0, rings[0][k], rings[0][next]], role: 'end', mat });
      faces.push({ points: [c1, rings.at(-1)[next], rings.at(-1)[k]], role: 'end', mat });
    }
    emitSolid(faces, mat, { partName, refCenter: [x, 0.5 * (lo + hi), z] });
  }

  // --- Primitive 6c: Precision Machined Chamfered Box ---

  function boxMm([x0, x1], [y0, y1], [z0, z1], bevel = 0, mat, { rot = null, pivot = null, partName = currentPart } = {}) {
    const cx = 0.5 * (x0 + x1), cy = 0.5 * (y0 + y1), cz = 0.5 * (z0 + z1);
    const hx = Math.abs(x1 - x0) * 0.5, hy = Math.abs(y1 - y0) * 0.5, hz = Math.abs(z1 - z0) * 0.5;
    const pv = pivot ?? [cx, cy, cz];
    const b = bevel > 0 ? Math.min(bevel, hx * 0.42, hy * 0.42, hz * 0.42) : 0;
    const xf = (p) => rotatePoint(p, rot, pv);
    const faces = [];

    if (b <= 1e-4) {
      const v = (sx, sy, sz) => xf([cx + sx * hx, cy + sy * hy, cz + sz * hz]);
      const quads = [
        [v(-1, -1, 1), v(1, -1, 1), v(1, 1, 1), v(-1, 1, 1)],       // +z
        [v(1, -1, -1), v(-1, -1, -1), v(-1, 1, -1), v(1, 1, -1)],   // -z
        [v(1, -1, 1), v(1, -1, -1), v(1, 1, -1), v(1, 1, 1)],       // +x
        [v(-1, -1, -1), v(-1, -1, 1), v(-1, 1, 1), v(-1, 1, -1)],   // -x
        [v(-1, 1, 1), v(1, 1, 1), v(1, 1, -1), v(-1, 1, -1)],       // +y
        [v(-1, -1, -1), v(1, -1, -1), v(1, -1, 1), v(-1, -1, 1)],   // -y
      ];
      for (const points of quads) faces.push({ points, role: 'body', mat });
    } else {
      const ix = hx - b, iy = hy - b, iz = hz - b;
      // 3 inset vertices per corner (sx, sy, sz) in {-1, +1}^3:
      const px = (sx, sy, sz) => xf([cx + sx * hx, cy + sy * iy, cz + sz * iz]);
      const py = (sx, sy, sz) => xf([cx + sx * ix, cy + sy * hy, cz + sz * iz]);
      const pz = (sx, sy, sz) => xf([cx + sx * ix, cy + sy * iy, cz + sz * hz]);

      // 6 main flat faces (outward CCW)
      faces.push({ points: [pz(-1, -1, 1), pz(1, -1, 1), pz(1, 1, 1), pz(-1, 1, 1)], role: 'body', mat });
      faces.push({ points: [pz(1, -1, -1), pz(-1, -1, -1), pz(-1, 1, -1), pz(1, 1, -1)], role: 'body', mat });
      faces.push({ points: [px(1, -1, 1), px(1, -1, -1), px(1, 1, -1), px(1, 1, 1)], role: 'body', mat });
      faces.push({ points: [px(-1, -1, -1), px(-1, -1, 1), px(-1, 1, 1), px(-1, 1, -1)], role: 'body', mat });
      faces.push({ points: [py(-1, 1, 1), py(1, 1, 1), py(1, 1, -1), py(-1, 1, -1)], role: 'body', mat });
      faces.push({ points: [py(-1, -1, -1), py(1, -1, -1), py(1, -1, 1), py(-1, -1, 1)], role: 'body', mat });

      // 12 edge bevel quads (strictly matching main face edges in opposite direction)
      // Z-parallel edges (4): connect ±X face to ±Y face
      faces.push({ points: [px(1, 1, 1), px(1, 1, -1), py(1, 1, -1), py(1, 1, 1)], role: 'bevel', mat });
      faces.push({ points: [py(-1, 1, 1), py(-1, 1, -1), px(-1, 1, -1), px(-1, 1, 1)], role: 'bevel', mat });
      faces.push({ points: [py(1, -1, 1), py(1, -1, -1), px(1, -1, -1), px(1, -1, 1)], role: 'bevel', mat });
      faces.push({ points: [px(-1, -1, 1), px(-1, -1, -1), py(-1, -1, -1), py(-1, -1, 1)], role: 'bevel', mat });
      // X-parallel edges (4): connect ±Y face to ±Z face
      faces.push({ points: [py(-1, 1, 1), pz(-1, 1, 1), pz(1, 1, 1), py(1, 1, 1)], role: 'bevel', mat });
      faces.push({ points: [pz(-1, -1, 1), py(-1, -1, 1), py(1, -1, 1), pz(1, -1, 1)], role: 'bevel', mat });
      faces.push({ points: [pz(-1, 1, -1), py(-1, 1, -1), py(1, 1, -1), pz(1, 1, -1)], role: 'bevel', mat });
      faces.push({ points: [py(-1, -1, -1), pz(-1, -1, -1), pz(1, -1, -1), py(1, -1, -1)], role: 'bevel', mat });
      // Y-parallel edges (4): connect ±X face to ±Z face
      faces.push({ points: [pz(1, -1, 1), px(1, -1, 1), px(1, 1, 1), pz(1, 1, 1)], role: 'bevel', mat });
      faces.push({ points: [px(-1, -1, 1), pz(-1, -1, 1), pz(-1, 1, 1), px(-1, 1, 1)], role: 'bevel', mat });
      faces.push({ points: [px(1, -1, -1), pz(1, -1, -1), pz(1, 1, -1), px(1, 1, -1)], role: 'bevel', mat });
      faces.push({ points: [pz(-1, -1, -1), px(-1, -1, -1), px(-1, 1, -1), pz(-1, 1, -1)], role: 'bevel', mat });

      // 8 corner triangles (outward CCW: det([px-c, py-c, pz-c]) has sign = sx*sy*sz)
      for (const sx of [-1, 1]) {
        for (const sy of [-1, 1]) {
          for (const sz of [-1, 1]) {
            const tri = sx * sy * sz > 0
              ? [px(sx, sy, sz), py(sx, sy, sz), pz(sx, sy, sz)]
              : [px(sx, sy, sz), pz(sx, sy, sz), py(sx, sy, sz)];
            faces.push({ points: tri, role: 'bevel', mat });
          }
        }
      }
    }

    emitSolid(faces, mat, { partName, refCenter: xf([cx, cy, cz]) });
  }

  /** Extrudes any simple 2D [z, y] profile along X from x0 to x1 (for wedges, sights, levers). The bevel of a hollow
      one is mitred, and so no wider than its shortest edge and narrowest gap leave room for. */
  function prismX(outlineZY, x0, x1, mat, { bevel = 0, partName = currentPart } = {}) {
    // Ensure CCW order in (z, y) so outward normals are clean.
    const area2 = outlineZY.reduce((s, [z, y], i) => {
      const [z2, y2] = outlineZY[(i + 1) % outlineZY.length];
      return s + z * y2 - z2 * y;
    }, 0);
    const pts = (area2 >= 0 ? outlineZY : [...outlineZY].reverse()).filter(([z, y], i, all) => Math.hypot(z - all.at(i - 1)[0], y - all.at(i - 1)[1]) > 1e-6);
    const n = pts.length;
    const lo = Math.min(x0, x1), hi = Math.max(x0, x1);
    const midZ = pts.reduce((s, p) => s + p[0], 0) / n;
    const midY = pts.reduce((s, p) => s + p[1], 0) / n;
    const b = bevel > 0 ? Math.min(bevel, (hi - lo) * 0.35) : 0;
    const turnAt = (loop, i) => { const [[az, ay], [bz, by], [cz, cy]] = [loop.at(i - 1), loop[i], loop[(i + 1) % loop.length]]; return (bz - az) * (cy - by) - (by - ay) * (cz - bz); };
    if (pts.some((_, i) => turnAt(pts, i) < -1e-6)) {
      // The middle of a hollow profile does not see all of it, as the fan and the bevel below need it to. A point in
      // line with its neighbours is no corner, and would only narrow the bevel.
      const corners = pts.filter((_, i) => Math.abs(turnAt(pts, i)) > 1e-6);
      plateX(corners, mat, { x: 0.5 * (lo + hi), halfWidth: 0.5 * (hi - lo), bevel: bevelFor(corners, b), partName });
      return;
    }
    const inset = (p) => {
      const dz = p[0] - midZ, dy = p[1] - midY;
      const len = Math.hypot(dz, dy) || 1;
      const k = Math.max(1 - b / len, 0.2);
      return [midZ + dz * k, midY + dy * k];
    };
    const small = b > 0 ? pts.map(inset) : pts;
    const layers = b > 0
      ? [small.map(([z, y]) => [lo, y, z]), pts.map(([z, y]) => [lo + b, y, z]), pts.map(([z, y]) => [hi - b, y, z]), small.map(([z, y]) => [hi, y, z])]
      : [pts.map(([z, y]) => [lo, y, z]), pts.map(([z, y]) => [hi, y, z])];

    const faces = [];
    for (let r = 0; r + 1 < layers.length; r++) {
      const role = b > 0 && r !== 1 ? 'bevel' : 'body';
      for (let i = 0; i < n; i++) {
        const next = (i + 1) % n;
        faces.push({ points: [layers[r + 1][i], layers[r + 1][next], layers[r][next], layers[r][i]], role, mat });
      }
    }
    const cLo = [lo, midY, midZ], cHi = [hi, midY, midZ];
    for (let i = 0; i < n; i++) {
      const next = (i + 1) % n;
      faces.push({ points: [layers[0][i], layers[0][next], cLo], role: 'body', mat });
      faces.push({ points: [layers.at(-1)[next], layers.at(-1)[i], cHi], role: 'body', mat });
    }
    emitSolid(faces, mat, { partName, refCenter: [0.5 * (lo + hi), midY, midZ] });
  }

  // --- Primitive 7: Concave Plate along X (Frames, Sights, Carry Handles) ---

  /** A plate of any simple [z, y] outline with through `holes`, `halfWidth` to each side of `x`, its rim mitred by
      `bevel` and those of its holes by `holeBevel`. A vertex is [z, y, halfWidth?] or { z, y, w, floor, sill }: a run of vertices with a `floor` height
      carries a channel `channelHalf` to each side of `x` down to it, open at a neighbour marked `sill` and
      run out to nothing at a plain one. */
  function plateX(outline, mat, {
    x = 0, halfWidth, holes = [], bevel: rimBevel = 0, holeBevel = 0, channelHalf = 0, partName = currentPart,
  }) {
    const loops = [outline, ...holes].map((loop, li) => {
      const read = loop.map((v) => (Array.isArray(v) ? { z: v[0], y: v[1], w: v[2] } : v));
      const area2 = read.reduce((s, p, i) => { const q = read[(i + 1) % read.length]; return s + p.z * q.y - q.z * p.y; }, 0);
      return (area2 > 0) === (li === 0) ? read : read.reverse();
    });
    const ids = [], faces = [], capLoops = [];
    for (const [li, loop] of loops.entries()) {
      const n = loop.length, bevel = li === 0 ? rimBevel : holeBevel;
      const small = mitred(loop.map(({ z, y }) => [z, y]), bevel);
      const verts = loop.map((p, i) => {
        const w = p.w ?? halfWidth, rim = w - bevel, [z, y] = small[i];
        const at = (dx, y = p.y) => [x + dx, y, p.z];
        const t = Math.min(channelHalf, rim);
        const cut = p.floor !== undefined ? [at(-rim), at(-t), at(-t, p.floor), at(t, p.floor), at(t), at(rim)]
          : p.sill ? [at(-rim), at(-t), at(-t), at(t), at(t), at(rim)]
            : [at(-rim), at(-rim), at(-rim), at(rim), at(rim), at(rim)];
        return { cut, line: p.sill ? [at(-rim), at(-t), at(t), at(rim)] : [at(-rim), at(rim)], channel: p.floor !== undefined, lo: [x - w, y, z], hi: [x + w, y, z] };
      });
      for (let i = 0; i < n; i++) {
        const p = verts[i], q = verts[(i + 1) % n];
        if (p.channel || q.channel) {
          for (let j = 0; j < 5; j++) faces.push({ points: [p.cut[j], p.cut[j + 1], q.cut[j + 1], q.cut[j]], mat });
        } else {
          for (const points of strip(p.line, q.line)) faces.push({ points, mat });
        }
        if (bevel > 0) {
          faces.push({ points: [p.lo, p.line[0], q.line[0], q.lo], role: 'bevel', mat });
          faces.push({ points: [p.line.at(-1), p.hi, q.hi, q.line.at(-1)], role: 'bevel', mat });
        }
      }
      capLoops.push(verts.map((v) => ids.push(v) - 1));
    }
    const flat = ids.map(({ lo }) => [lo[2], lo[1]]);
    const middle = mean(ids.map(({ lo }) => lo));
    for (const [a, b, c] of triangulate(flat, capLoops)) {
      faces.push({ points: [ids[a].lo, ids[b].lo, ids[c].lo], mat, atMm: middle });
      faces.push({ points: [ids[c].hi, ids[b].hi, ids[a].hi], mat, atMm: [2 * x - middle[0], middle[1], middle[2]] });
    }
    emitSolid(faces, mat, { partName });
  }

  // --- Primitive 8: Ring Loft (Magazines, Grips, Oriented Spindles, Bent Wire) ---

  /** The solid between `rings` of as many points each, in either winding. `roleOf(segment, side)` and
      `matOf(segment, side)` paint its walls. A flat convex end is one face. */
  function loftRings(rings, mat, { roleOf = () => 'body', matOf = () => mat, capMat = mat, closed = false, partName = currentPart } = {}) {
    const n = rings[0].length, segments = closed ? rings.length : rings.length - 1;
    const faces = [];
    for (let i = 0; i < segments; i++) {
      const a = rings[i], b = rings[(i + 1) % rings.length];
      for (let k = 0; k < n; k++) {
        const next = (k + 1) % n;
        faces.push({ points: [a[k], a[next], b[next], b[k]], role: roleOf(i, k), mat: matOf(i, k) });
      }
    }
    if (!closed) {
      for (const [ring, first] of [[rings[0], true], [rings.at(-1), false]]) {
        for (const points of lidOf(ring)) faces.push({ points: first ? points.reverse() : points, role: 'end', mat: capMat, atMm: mean(ring) });
      }
    }
    if (signedVolume6(faces) < 0) for (const f of faces) f.points.reverse();
    emitSolid(faces, mat, { partName, refCenter: closed ? null : mean(rings.flat()) });
  }

  /** A lathe about any line: `stations` { t, r, role?, mat? } lie `t` along `dir` from `from`. */
  function spindle(stations, mat, { from, dir, sides = 8, partName = currentPart }) {
    const axis = unit(dir), side = unit(Math.abs(axis[1]) < 0.9 ? cross([0, 1, 0], axis) : cross([1, 0, 0], axis)), up = cross(axis, side);
    const rings = stations.map(({ t, r }) => Array.from({ length: sides }, (_, k) => {
      const a = ((k + 0.5) / sides) * 2 * Math.PI;
      return add(add(from, scale(axis, t)), add(scale(side, Math.cos(a) * r), scale(up, Math.sin(a) * r)));
    }));
    loftRings(rings, mat, { roleOf: (i) => stations[i + 1].role ?? 'body', matOf: (i) => stations[i + 1].mat ?? mat, partName });
  }

  /** Round wire of radius `r` bent through the 3D points of `path`, which lies in the plane square to `normal`. */
  function wire(path, r, mat, { normal, sides = 4, closed = false, partName = currentPart }) {
    const out = unit(normal), count = path.length;
    const rings = path.map((p, i) => {
      const before = closed ? path.at(i - 1) : path[Math.max(i - 1, 0)], after = closed ? path[(i + 1) % count] : path[Math.min(i + 1, count - 1)];
      const inTo = Math.hypot(...sub(p, before)) > 1e-6 ? unit(sub(p, before)) : unit(sub(after, p));
      const onTo = Math.hypot(...sub(after, p)) > 1e-6 ? unit(sub(after, p)) : inTo;
      const way = unit(add(inTo, onTo)), side = scale(cross(out, way), 1 / Math.max(dot(way, inTo), 0.5));
      return Array.from({ length: sides }, (_, k) => {
        const a = ((k + 0.5) / sides) * 2 * Math.PI;
        return add(p, add(scale(out, Math.cos(a) * r), scale(side, Math.sin(a) * r)));
      });
    });
    loftRings(rings, mat, { closed, partName });
  }

  // --- Primitive 9: Celled Tube (Vented Handguards, Slotted Muzzle Devices) ---

  /** A tube of `outer` rings, each of as many [x, y, z], its cell (i, k) the wall from ring i to i + 1 and point k
      to k + 1. `pocket(i, k)` sinks a cell so far toward the axis at `axisY`. With `inner` rings, which run beside
      the last of the outer ones, the front is open and `open(i, k)` cuts a cell right through to the bore. Cells
      side by side cut as deep make one recess; two that meet at a corner alone would pinch the solid there. */
  function celledTube(outer, mat, {
    inner = [], open = () => false, pocket = () => 0, roleOf = () => 'body', cutMat = mat, boreMat = darkCavity(), frontRole = 'end', axisY = 0, partName = currentPart,
  } = {}) {
    const n = outer[0].length, last = outer.length - 1, from = outer.length - inner.length, faces = [];
    // How deep a cell is cut, Infinity right through: so is all that lies before an open front.
    const depth = (i, k) => {
      if (i < 0 || i >= last) return i < 0 || inner.length === 0 ? 0 : Infinity;
      return i >= from && open(i, (k + n) % n) ? Infinity : pocket(i, (k + n) % n);
    };
    const at = (i, k, deep) => {
      if (deep === Infinity) return inner[i - from][k % n];
      const p = outer[i][k % n];
      return deep > 0 ? add(p, scale(unit([-p[0], axisY - p[1], 0]), deep)) : p;
    };
    // A corner at every depth that its four cells have between two, so that walls of unlike height meet edge to edge.
    const rail = (i, k, top, low) => [...new Set([top, low, depth(i - 1, k - 1), depth(i - 1, k), depth(i, k - 1), depth(i, k)])]
      .filter((d) => d >= top && d <= low).sort((a, b) => a - b).map((d) => at(i, k, d));
    for (let i = 0; i <= last; i++) {
      for (let k = 0; k < n; k++) {
        const deep = depth(i, k), front = i === last;
        const corners = [[i, k], [i, k + 1], [i + 1, k + 1], [i + 1, k]];
        if (!front && deep < Infinity) {
          faces.push({ points: corners.map(([a, b]) => at(a, b, deep)), ...(deep > 0 ? { role: 'cavity', mat: boreMat } : { role: roleOf(i, k), mat }) });
          if (i >= from) faces.push({ points: corners.map(([a, b]) => at(a, b, Infinity)).reverse(), role: 'cavity', mat: boreMat });
        }
        // The deeper of two cells has the wall between them.
        [[i - 1, k], [i, k + 1], [i + 1, k], [i, k - 1]].forEach(([a, b], side) => {
          const top = depth(a, b);
          if (top >= deep) return;
          const [p, q] = [corners[side], corners[(side + 1) % 4]];
          for (const points of strip(rail(...q, top, deep), rail(...p, top, deep))) faces.push({ points, ...(front ? { role: frontRole, mat } : { mat: cutMat }) });
        });
      }
    }
    for (const points of lidOf(outer[0])) faces.push({ points: points.reverse(), role: 'end', mat, atMm: mean(outer[0]) });
    const [far, paint] = inner.length === 0 ? [outer.at(-1), { role: 'end', mat }] : [inner[0], { role: 'cavity', mat: boreMat }];
    for (const points of lidOf(far)) faces.push({ points, ...paint, atMm: mean(far) });
    emitSolid(faces, mat, { partName, refCenter: mean(outer.flat()) });
  }

  /** Faceted sphere/dome (for brass sight beads, pommels, studs). */
  function sphere(cx, cy, cz, r, mat, { rings: nLat = 4, sides: nLon = 8, partName = currentPart } = {}) {
    const lat = [];
    for (let i = 1; i < nLat; i++) {
      const phi = (i / nLat) * Math.PI;
      const y = cy + Math.cos(phi) * r;
      const rad = Math.sin(phi) * r;
      lat.push(Array.from({ length: nLon }, (_, k) => {
        const th = (k / nLon) * 2 * Math.PI;
        return [cx + Math.cos(th) * rad, y, cz + Math.sin(th) * rad];
      }));
    }
    const north = [cx, cy + r, cz], south = [cx, cy - r, cz];
    const faces = [];
    for (let k = 0; k < nLon; k++) {
      const next = (k + 1) % nLon;
      faces.push({ points: [north, lat[0][next], lat[0][k]], role: 'body', mat });
      faces.push({ points: [south, lat.at(-1)[k], lat.at(-1)[next]], role: 'body', mat });
    }
    for (let i = 0; i + 1 < lat.length; i++) {
      for (let k = 0; k < nLon; k++) {
        const next = (k + 1) % nLon;
        faces.push({ points: [lat[i][k], lat[i][next], lat[i + 1][next], lat[i + 1][k]], role: 'body', mat });
      }
    }
    emitSolid(faces, mat, { partName, refCenter: [cx, cy, cz] });
  }

  function stats() {
    const dim = (box) => ({
      x: [box.min[0], box.max[0]],
      y: [box.min[1], box.max[1]],
      z: [box.min[2], box.max[2]],
      width: box.max[0] - box.min[0],
      height: box.max[1] - box.min[1],
      length: box.max[2] - box.min[2],
    });
    return {
      name,
      gripOriginMm,
      scale: gunScale,
      overall: {
        ...dim(overall),
        triangles: overall.triangles,
        solids: overall.solids,
        flippedSolids: overall.flippedSolids,
        boundaryEdges: overall.boundaryEdges,
        nonManifoldEdges: overall.nonManifoldEdges,
        zeroVolumeSolids: overall.zeroVolumeSolids,
        defectSolids: overall.defectSolids,
      },
      parts: Object.fromEntries([...parts.entries()].map(([k, v]) => [k, { ...dim(v), triangles: v.triangles, solids: v.solids }])),
    };
  }

  return {
    part,
    emitSolid,
    lathe,
    uChannelLathe,
    milledReceiver,
    sculptedStock,
    sweepStrip,
    cylinderX,
    cylinderY,
    boxMm,
    prismX,
    plateX,
    loftRings,
    spindle,
    wire,
    celledTube,
    sphere,
    stats,
    /** The faces of a part, each its points in metres: what tells it apart among the triangles `finish` leaves. */
    facesOf: (partName) => laid.get(partName) ?? [],
    mmToM,
  };
}
