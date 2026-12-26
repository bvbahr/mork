// What a house of blocks wears (task/roof-shape, never merged): the study's slates, boards and gutters as thin models
// over blocks, chosen by rules that read the blocks alone. A piece goes by the blocks it is fastened to: it is there
// while each of them stands, and where it lies over several, what is left of it on each when another has gone is a
// piece of its own. The client (client/src/look.c, `look_dress`) shows and hides them as blocks break.
//
// Cells are half-metre blocks at [i, j, k] in the building's own frame, metres are half of that; what the rules call
// solid stops a body, and nothing here lies more than about 8 cm off that, but for what hangs over a roof's edges.
import {
  STATIC, add, sub, scale, dot, cross, unit, random, mean, seed, facet, hull, loft, blend, bake, gathered,
} from './modelling.mjs';
import { between, box, beam, lerp, pipe, timber, bleached, dark, deck, iron, plaster, rust, slate as slates, tin } from './buildings.mjs';

const GRID = 0.5;
/** Metres along a slant for one block of it. */
const COURSE = Math.SQRT1_2;
const UP = [0, 1, 0];
/** Which way is uphill on a slanted block, by the end of its name. */
const UPHILL = { pz: [0, 0, 1], px: [1, 0, 0], nz: [0, 0, -1], nx: [-1, 0, 0] };

/** The blocks as the rules ask after them. */
function reading(cells) {
  const at = new Map(cells.map(([cell, made]) => [cell.join(), made]));
  const made = (cell) => at.get(cell.join());
  const uphill = (cell) => /_slant_(..)$/.exec(made(cell) ?? '')?.[1];
  const pane = (cell) => /(^|_)(window|glass)$/.test(made(cell) ?? '');
  return { cells: cells.map(([cell]) => cell), made, uphill, pane, stands: (cell) => at.has(cell.join()), wall: (cell) => at.has(cell.join()) && !uphill(cell) && !pane(cell) };
}

/** The faces of the blocks that something can stand before, for the shade they give. */
function faces(house) {
  return gathered(() => {
    for (const cell of house.cells) {
      const slant = house.uphill(cell), base = cell.map((v) => v * GRID);
      const put = (points) => facet(points.map((p) => add(base, scale(p, GRID))), STATIC, [0, 0, 0], 0, false);
      for (let axis = 0; axis < 3; axis++) for (const sign of [-1, 1]) {
        const beside = cell.map((v, i) => v + (i === axis ? sign : 0)), way = [0, 1, 2].map((i) => (i === axis ? sign : 0));
        if (house.stands(beside) && !house.uphill(beside)) continue;
        if (slant && (axis === 1 && sign > 0 || dot(way, UPHILL[slant]) < 0)) continue;
        const [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
        const corners = [[0, 0], [1, 0], [1, 1], [0, 1]].map(([a, b]) => { const p = [0, 0, 0]; p[axis] = sign > 0 ? 1 : 0; p[u] = a; p[v] = b; return p; });
        put(sign > 0 ? corners : corners.reverse());
      }
      if (slant) {
        const { p } = lie(cell, slant);
        facet([p(0, 0), p(0, 1), p(1, 1), p(1, 0)], STATIC, [0, 0, 0], 0, false);
      }
    }
  });
}

/** A slanted block's place on its slope: `a` cells to the right as one stands below it looking uphill, `b` cells down
    the slope's run from the world's middle, and `level`, which all blocks of one slope share. `p(a, b, off)` is the
    point there, `off` metres out from the slant, with a and b from the block's own corner; `on` the same for the slope's
    own numbers, and `plumb` a point straight over or under the slant's at (a, b). */
function lie([i, j, k], way) {
  const d = scale(UPHILL[way], -1), r = cross(UP, d), n = unit(add(d, UP));
  const along = (v) => { const axis = v.findIndex((w) => w !== 0); return v[axis] > 0 ? [i, j, k][axis] : -[i, j, k][axis] - 1; };
  const [a, b] = [along(r), along(d)], level = j + b + 1;
  const on = (u, v, off = 0) => add(add(scale(r, u * GRID), scale(d, v * GRID)), add([0, (level - v) * GRID, 0], scale(n, off)));
  const back = (v) => { const axis = v.findIndex((w) => w !== 0); return [axis, v[axis]]; };
  const cell = (u, v, up = level - v - 1) => {
    const out = [0, up, 0];
    for (const [w, by] of [[r, u], [d, v]]) { const [axis, sign] = back(w); out[axis] = sign > 0 ? by : -by - 1; }
    return out;
  };
  return { a, b, level, r, d, n, on, cell, plumb: (u, v, off = 0) => on(u, v - Math.SQRT2 * off, off), p: (u, v, off = 0) => on(a + u, b + v, off) };
}

/** What gathers the pieces. `put` fastens to `parts`, each the cells that hold one stretch of the thing, what `whole`
    lays; and where `rest(i)` is given, that is what stays on part i when any other has gone. Both are built by the same
    chances, those of `name`. */
function pieces() {
  const all = [];
  let group = 0;
  const put = (name, parts, whole, rest) => {
    const make = (build) => gathered(() => { seed(name); build(); });
    const needs = parts.flat();
    all.push({ group, whole: true, needs, fallen: [], facets: make(whole) });
    if (rest !== undefined && parts.length > 1) {
      parts.forEach((own, i) => all.push({ group, whole: false, needs: own, fallen: parts.filter((_, o) => o !== i).flat(), facets: make(() => rest(i)) }));
    }
    group++;
  };
  return { all, put };
}

/** Cuts [from, to) in lengths of `least` to `most`, none of a single cell but where it cannot be helped, and as few
    joints as may be over those of `under`. */
function lengths(from, to, [least, most], under = new Set()) {
  let best, fewest = Infinity;
  for (let tries = 0; tries < 12 && fewest > 0; tries++) {
    const cuts = [from];
    while (cuts.at(-1) < to) {
      const left = to - cuts.at(-1), long = least + Math.floor(random() * (most - least + 1));
      cuts.push(left - long < least ? (left <= most || left < 2 * least ? to : cuts.at(-1) + left - least) : cuts.at(-1) + long);
    }
    const over = cuts.slice(1, -1).filter((c) => under.has(c)).length;
    if (over < fewest) [best, fewest] = [cuts, over];
  }
  return best;
}

/** How far the lap of a course hides the head of the one below, in cells of the slope's run. */
const LAP = 0.10 / COURSE;
/** How far a roof hangs out, in cells: past a flush wall, and past blocks that hang out themselves. */
const EAVE = [1.2, 0.2], VERGE = [1.1, 0.14];

/** Every straight slope's slates, eaves, verges and gutters, and the ridge where two meet.
    `paint`: slate, mended (what stands in for a lost slate), trim (barge boards), under (what is seen from below).
    `ground` is the level the ground lies at, in metres. */
function roof(house, put, paint, ground) {
  const slopes = new Map();
  for (const cell of house.cells) {
    const way = house.uphill(cell);
    if (way === undefined) continue;
    const at = lie(cell, way), id = `${way} ${at.level}`;
    if (!slopes.has(id)) slopes.set(id, { ...at, id, way, cells: new Map() });
    slopes.get(id).cells.set(`${at.a},${at.b}`, cell);
  }
  for (const slope of slopes.values()) {
    const { on, cell, plumb } = slope, has = (a, b) => slope.cells.has(`${a},${b}`);
    /** How far the roof goes on past its end cell (a, b) on the side `s`, in cells; undefined where the slope goes on
        and 0 against something that stands there. */
    const out = (a, b, s) => {
      if (has(a + s, b)) return undefined;
      if (house.stands(cell(a + s, b, slope.level - b - 1))) return 0;
      return VERGE[house.wall(cell(a, b, slope.level - b - 2)) ? 0 : 1];
    };
    /** The same past its foot, where there is no more slope below. */
    const foot = (a, b) => {
      if (has(a, b + 1)) return undefined;
      const low = slope.level - b - 1;
      if (house.stands(cell(a, b + 1, low))) return 0;
      return EAVE[house.wall(cell(a, b, low - 1)) && !house.stands(cell(a, b + 1, low - 1)) ? 0 : 1];
    };
    const rows = [...new Set([...slope.cells.keys()].map((id) => Number(id.split(',')[1])))].sort((a, b) => b - a);
    const runs = (b) => {
      const as = [...slope.cells.keys()].map((id) => id.split(',').map(Number)).filter(([, own]) => own === b).map(([a]) => a).sort((a, c) => a - c);
      const found = [];
      for (const a of as) if (found.length > 0 && found.at(-1)[1] === a) found.at(-1)[1]++; else found.push([a, a + 1]);
      return found;
    };
    let joints = new Set();
    for (const b of rows) {
      const next = new Set();
      for (const [a0, a1] of runs(b)) {
        seed(`course ${slope.id} ${b} ${a0}`);
        const cuts = lengths(a0, a1, [2, 3], joints), low = foot(a0, b);
        const jog = cuts.map(() => 0.07 * (random() - 0.5)), eave = low !== undefined && low === EAVE[0] ? lengths(a0, a1, [2, 3], new Set(cuts)) : undefined;
        const jog2 = eave?.map(() => 0.07 * (random() - 0.5));
        const course = (cuts, jog, head, foot, overhangs) => cuts.slice(1).forEach((s1, i) => {
          const s0 = cuts[i], ends = [i === 0 ? out(a0, b, -1) : undefined, i === cuts.length - 2 ? out(a1 - 1, b, 1) : undefined];
          const span = [s0 + (ends[0] === undefined ? jog[i] + 0.004 : -ends[0]), s1 + (ends[1] === undefined ? jog[i + 1] - 0.004 : ends[1])];
          const cells = Array.from({ length: s1 - s0 }, (_, a) => [cell(s0 + a, b)]);
          const lay = (from, to, broken) => slate(slope, paint, { head, foot, from, to, broken, solid: overhangs ? undefined : [a0, a1, b + 1] });
          put(`slate ${slope.id} ${head} ${s0}`, cells, () => lay(...span, [false, false]),
            (a) => lay(Math.max(span[0], a === 0 ? -Infinity : s0 + a), Math.min(span[1], a === cells.length - 1 ? Infinity : s0 + a + 1), [a > 0, a < cells.length - 1]));
        });
        course(cuts, jog, b, b + 1 + (low === EAVE[1] ? EAVE[1] : LAP), false);
        cuts.slice(1, -1).forEach((c) => next.add(c));
        if (eave !== undefined) {
          course(eave, jog2, b + 1, b + 1 + EAVE[0], true);
          rafters(a0, a1, b);
        }
        if (low !== undefined && low > 0) gutter(a0, a1, b, b + 1 + low);
      }
      joints = next;
    }
    verges();

    /** The rafters' tails under eaves that hang out over a wall. */
    function rafters(a0, a1, b) {
      for (let a = a0; a < a1; a++) {
        if ((a - a0) % 2 === 1 && a !== a1 - 1) continue;
        const u = a + 0.5, own = cell(a, b);
        put(`rafter ${slope.id} ${a}`, [[own]], () => {
          const ends = [b + 0.9, b + 1 + EAVE[0] - 0.12].map((v) => [[-0.08, -0.17], [0.08, -0.17], [0.08, -0.03], [-0.08, -0.03]].map(([w, off]) => plumb(u + w, v, off)));
          loft(ends, STATIC, paint.under, { ends: [false, 0] });
        });
      }
    }
    /** A gutter along the foot at `edge`, in lengths of three cells; one end of it has come loose, by chance. */
    function gutter(a0, a1, b, edge) {
      seed(`gutter ${slope.id} ${a0}`);
      const cuts = lengths(a0, a1, [2, 3]), loose = random() < 0.5 ? 0 : cuts.length - 2, wide = [0.62, 0.62];
      cuts.slice(1).forEach((s1, i) => {
        const s0 = cuts[i], drop = i === loose ? 0.17 : 0;
        const at = (u) => {
          const share = (u - s0) / (s1 - s0);
          return add(add(on(u, edge), scale(slope.d, 0.085)), [0, -0.05 - drop * (loose === 0 ? 1 - share : share), 0]);
        };
        const from = i === 0 ? s0 - wide[0] : s0 + 0.008, to = i === cuts.length - 2 ? s1 + wide[1] : s1 - 0.008;
        const lay = (u, v) => trough(at(u), at(v), slope.d);
        put(`gutter ${slope.id} ${s0}`, Array.from({ length: s1 - s0 }, (_, a) => [cell(s0 + a, b)]), () => lay(from, to),
          (a) => lay(a === 0 ? from : s0 + a + 0.05, a === s1 - s0 - 1 ? to : s0 + a + 0.95));
      });
      for (const s of loose === 0 ? [1, -1] : [-1, 1]) if (downpipe(s < 0 ? a0 : a1 - 1, b, s, edge)) return;
    }
    /** The gutter's pipe down the corner by its end (a, b) on the side `s`, in lengths of a metre; false where the wall
        does not stand free all the way to the ground. */
    function downpipe(a, b, s, edge) {
      const low = slope.level - b - 2;
      for (const [u, v] of [[a, b], [a - s, b], [a, b - 1], [a - s, b - 1]]) {
        if (!house.wall(cell(u, v, low))) continue;
        const own = [];
        for (let y = low; y >= ground / GRID; y--) own.push(cell(u, v, y));
        if (!own.every((at, i) => house.wall(at) && !house.stands(cell(u, v + 1, low - i)) && !house.pane(cell(u - s, v, low - i)))) return false;
        const at = u + 0.5 + 0.24 * s, x = (out, y) => add(scale(slope.r, at * GRID), add(scale(slope.d, (v + 1) * GRID + out), [0, y, 0]));
        const far = (edge - v - 1) * GRID + 0.085, high = on(at, edge)[1] - 0.06, bend = high - 0.16 - 0.75 * (far - 0.08), end = ground + 0.32;
        const lay = (path) => pipe(path, 0.055, 5, iron, { flat: slope.r, ends: [0, 0] });
        put(`elbow ${slope.id}`, [[cell(a, b), own[0]]], () => lay([x(far, high), x(far, high - 0.14), x(0.08, bend), x(0.08, bend - 0.12)]));
        for (let top = bend - 0.10, i = 0; top > end + 0.2; i++) {
          let foot = Math.floor(top / GRID - 1.2) * GRID;
          if (foot < end + 0.4) foot = end;
          const held = own.filter(([, y]) => (y + 1) * GRID > foot + 0.1 && y * GRID < top - 0.1), from = top + (i > 0 ? 0.03 : 0);
          put(`pipe ${slope.id} ${i}`, [held], () => {
            lay([x(0.08, from), ...(foot === end ? [x(0.08, end + 0.16), x(0.24, end)] : [x(0.08, foot)])]);
            box(x(0.045, foot + 0.22), slope.r[0] !== 0 ? [0.085, 0.025, 0.05] : [0.05, 0.025, 0.085], iron);
          });
          top = foot;
        }
        return true;
      }
      return false;
    }
    /** The barge boards down both ends, two blocks a board, and what covers the blocks' own cut sides. */
    function verges() {
      for (const s of [-1, 1]) {
        const ends = new Map();
        for (const b of [...rows].reverse()) for (const [a0, a1] of runs(b)) {
          const a = s < 0 ? a0 : a1 - 1, by = out(a, b, s);
          if (by === undefined || by === 0) continue;
          if (!ends.has(a)) ends.set(a, []);
          ends.get(a).push(b);
          side(a, b, s, by);
        }
        for (const [a, bs] of ends) {
          for (let i = 0; i < bs.length;) {
            const long = bs[i + 1] === bs[i] + 1 ? 2 : 1, own = bs.slice(i, i + long), last = own.at(-1), low = foot(a, last), by = out(a, own[0], s);
            i += long;
            const edge = (s < 0 ? a : a + 1) + s * by, past = low === undefined ? 0 : low + 0.10;
            const top = !has(a, own[0] - 1);
            const lay = (from, to, cut) => {
              const lift = 0.004 * random(), wear = 0.01 * random();
              const ring = (v, square) => [[-0.10, -0.185 - wear], [0.08, -0.185 - wear], [0.08, 0.080 - lift], [-0.10, 0.080 - lift]].map(([w, off]) => (square ? on : plumb)(edge + s * w, v, off));
              loft([ring(from, !cut[0]), ring(to, !cut[1])], STATIC, paint.trim);
            };
            const from = own[0] + (top ? 0 : 0.006), to = last + 1 + past - (past ? 0 : 0.006);
            put(`barge ${slope.id} ${s} ${own[0]}`, own.map((b) => [cell(a, b)]), () => lay(from, to, [top, past > 0]),
              (n) => lay(n === 0 ? from : own[n] + 0.04, n === own.length - 1 ? to : own[n] + 0.96, [n === 0 && top, n === own.length - 1 && past > 0]));
          }
        }
      }
    }
    /** The cut side of an end block: covered in what the wall under it is of, or in the dark under a roof whose blocks
        hang out. */
    function side(a, b, s, by) {
      const own = cell(a, b), edge = s < 0 ? a : a + 1, off = 0.02 * s;
      const under = by === VERGE[0] ? paint.wall(wallUnder(own)) : paint.under;
      put(`side ${slope.id} ${a} ${b} ${s}`, [[own]], () => {
        const low = [add(on(edge + off, b + 1), [0, 0, 0]), on(edge + off, b), add(on(edge + off, b), [0, -GRID, 0])];
        facet(s * dot(cross(sub(low[1], low[0]), sub(low[2], low[0])), slope.r) > 0 ? low : low.reverse(), STATIC, under({ at: mean(low) }), 0, true);
      });
    }
    function wallUnder([i, j, k]) {
      for (let y = j - 1; y > j - 12; y--) {
        const kind = house.made([i, y, k]);
        if (kind === undefined) break;
        if (house.wall([i, y, k]) && !/slate|roof/.test(kind)) return kind;
      }
      return house.made([i, j - 1, k]);
    }
  }
  // The ridge: caps over two slopes that stand back to back, two or three blocks long.
  for (const slope of slopes.values()) {
    if (slope.way[0] === 'p') continue;
    const back = (cell) => cell.map((v, i) => v + UPHILL[slope.way][i]), other = `p${slope.way[1]}`;
    const tops = [...slope.cells].map(([id, cell]) => [...id.split(',').map(Number), cell]).filter(([, , cell]) => house.uphill(back(cell)) === other).sort((x, y) => x[1] - y[1] || x[0] - y[0]);
    for (let i = 0; i < tops.length;) {
      let n = 1;
      while (tops[i + n]?.[1] === tops[i][1] && tops[i + n][0] === tops[i][0] + n) n++;
      const [a0, b] = tops[i], run = tops.slice(i, i + n);
      i += n;
      seed(`ridge ${slope.id} ${a0}`);
      const cuts = lengths(a0, a0 + n, [2, 3]);
      const end = (a, s) => (house.stands(slope.cell(a + s, b, slope.level - b - 1)) ? 0 : VERGE[house.wall(slope.cell(a, b, slope.level - b - 2)) ? 0 : 1] + 0.06);
      cuts.slice(1).forEach((s1, c) => {
        const s0 = cuts[c], from = c === 0 ? s0 - end(s0, -1) : s0 - 0.05, to = c === cuts.length - 2 ? s1 + end(s1 - 1, 1) : s1 + 0.05;
        const parts = run.slice(s0 - a0, s1 - a0).map(([, , cell]) => [cell, back(cell)]);
        put(`cap ${slope.id} ${s0}`, parts, () => cap(slope, b, from, to, paint.slate),
          (a) => cap(slope, b, a === 0 ? from : s0 + a + 0.05, a === parts.length - 1 ? to : s0 + a + 0.95, paint.slate));
      });
    }
  }
}

/** One slate of a course: from `head` to `foot` down the slope's run and between `from` and `to` along it, all in cells.
    It lies on the slant at its head and on the course below at its foot, where its edge shows as a dark lip.
    `broken` says which of its ends is a break. Its underside is only made where it can be seen: past `solid`, the
    blocks' own [from, to, foot], or all of it where there is none. */
function slate({ on, r }, paint, { head, foot, from, to, broken, solid }) {
  const mended = random() < 0.08, paints = mended ? paint.mended[Math.floor(random() * paint.mended.length)] : paint.slate;
  const tone = between(0.84, 1.13), high = [between(0.060, 0.078), between(0.060, 0.078)], slip = between(-0.045, 0.04), skew = between(-0.018, 0.018), fold = random() < 0.5;
  const base = scale(paints({ at: on((from + to) / 2, (head + foot) / 2) }), tone), own = (k = 1) => scale(base, k * between(0.94, 1.06));
  const thick = 0.045, wedge = solid === undefined ? thick : 0;
  const jag = broken.map((is) => (is ? [between(0.02, 0.18), between(0.02, 0.18)] : [0, 0]));
  const u = [[from + jag[0][0], from + jag[0][1]], [to - jag[1][0], to - jag[1][1]]];
  const share = (end) => { const [a, b] = [u[0][1], u[1][1]]; return end === 0 ? a : b; };
  const lip = [0, 1].map((e) => foot + (slip + (e ? skew : -skew)) / COURSE);
  const H = [0, 1].map((e) => on(u[e][0], head, 0)), F = [0, 1].map((e) => on(share(e), lip[e], high[e])), G = [0, 1].map((e) => on(share(e), lip[e], high[e] - thick));
  const D = [0, 1].map((e) => on(u[e][0], head, -wedge));
  const put = (points, colour) => facet(points, STATIC, colour);
  if (fold) { put([H[0], F[0], F[1]], own()); put([H[0], F[1], H[1]], own()); } else { put([H[0], F[0], H[1]], own()); put([F[0], F[1], H[1]], own()); }
  put([F[0], G[0], G[1], F[1]], own(0.62));
  put(wedge ? [H[0], D[0], G[0], F[0]] : [H[0], G[0], F[0]], own(0.72));
  put(wedge ? [H[1], F[1], G[1], D[1]] : [H[1], F[1], G[1]], own(0.72));
  const below = paint.under({ at: G[0] });
  if (solid === undefined) { put([D[0], D[1], G[1], G[0]], below); return; }
  // The lap past the blocks' foot, and the ends that hang out over a gable.
  const [left, right, edge] = solid, under = (a, b) => { const k = (b - head) / (foot - head); return on(a, b, k * (lerp(high[0], high[1], (a - from) / (to - from)) - thick)); };
  put([under(Math.max(from, left), edge), under(Math.min(to, right), edge), to > right ? under(right, foot) : G[1], from < left ? under(left, foot) : G[0]], below);
  if (from < left) put([H[0], on(left, head, 0), under(left, foot), G[0]], below);
  if (to > right) put([on(right, head, 0), H[1], G[1], under(right, foot)], below);
}

/** A ridge cap from `from` to `to`, folded over the slope's top edge at `b`, one end a little higher than the other. */
function cap({ on, d }, b, from, to, paint) {
  const tone = between(0.84, 1.08), lift = [between(0, 0.012), between(0, 0.012)];
  const wing = 0.25, ring = (u, up) => {
    const top = on(u, b), at = (x, y) => add(add(top, scale(d, x)), [0, y + up, 0]);
    return [at(0, 0.090), at(-wing, 0.090 - wing), at(-wing + 0.03, 0.045 - wing), at(0, 0.03), at(wing - 0.03, 0.045 - wing), at(wing, 0.090 - wing)];
  };
  loft([ring(from, lift[0]), ring(to, lift[1])], STATIC, (info) => scale(paint(info), tone));
}

/** A gutter's length from `a` to `b`, open to the sky; `out` is away from the wall. */
function trough(a, b, out) {
  beam(a, b, 0.15, 0.11, iron);
  const way = unit(sub(b, a)), side = scale(out, 0.05), lid = [0, 0.0565, 0];
  const strip = [sub(add(a, scale(way, 0.004)), side), add(add(a, scale(way, 0.004)), side), add(sub(b, scale(way, 0.004)), side), sub(sub(b, scale(way, 0.004)), side)].map((p) => add(p, lid));
  facet(cross(sub(strip[1], strip[0]), sub(strip[2], strip[0]))[1] > 0 ? strip : strip.reverse(), STATIC, dark({ at: a }));
}

/** The study's own materials. `wall` is what covers a cut block's side, by the kind of the wall it belongs to. */
export const STUDY = {
  slate: slates,
  mended: [tin, rust],
  trim: bleached,
  under: deck,
  timber,
  wall: (kind) => ({ boards: bleached }[kind] ?? plaster),
};

/** The dress of a house of `cells`, [[i, j, k], kind], in `paint` (STUDY and what it lacks), with the vertices baked.
    `ground` is the level of the ground in metres. */
export function dress(cells, paint, { ground }) {
  const house = reading(cells), { all, put } = pieces();
  roof(house, put, paint, ground);
  const inside = (cell, p) => {
    if (cell.some((v, i) => p[i] < v * GRID - 1e-4 || p[i] > (v + 1) * GRID + 1e-4)) return false;
    const way = house.uphill(cell);
    return way === undefined || dot(sub(p, lie(cell, way).p(0, 0)), lie(cell, way).n) < 1e-4;
  };
  const mesh = bake(all, { walls: faces(house), within: (needs, p) => needs.some((cell) => inside(cell, p)), ground });
  return { mesh, pieces: all };
}
