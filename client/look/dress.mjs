// What a house of blocks wears (task/roof-shape, never merged): the study's slates, boards and gutters as thin models
// over blocks, chosen by rules that read the blocks alone. A piece goes by the blocks it is fastened to: it is there
// while each of them stands, and where it lies over several, what is left of it on each when another has gone is a
// piece of its own. The client (client/src/look.c, `look_dress`) shows and hides them as blocks break.
//
// Cells are half-metre blocks at [i, j, k] in the building's own frame, metres are half of that; what the rules call
// solid stops a body, and nothing here lies more than about 8 cm off that, but for what hangs over a roof's edges.
import {
  STATIC, add, sub, scale, dot, cross, unit, random, mean, seed, stuff, facet, hull, loft, bake, gathered,
} from './modelling.mjs';
import {
  between, box, beam, lerp, spread, parted, pipe, drum, fit, roofing, leafOf, steps, glass, glow, timber, bleached, brick, concrete, dark, deck,
  iron, plaster, rust, slate as slates, stain, stone, teal, tin,
} from './buildings.mjs';

const GRID = 0.5;
/** Metres along a slant for one block of it. */
const COURSE = Math.SQRT1_2;
const UP = [0, 1, 0];
/** Which way is uphill on a slanted block, by the end of its name. */
const UPHILL = { pz: [0, 0, 1], px: [1, 0, 0], nz: [0, 0, -1], nx: [-1, 0, 0] };

const SIDES = [[0, 0, 1], [1, 0, 0], [0, 0, -1], [-1, 0, 0]];
const range = (from, to) => Array.from({ length: Math.max(to - from, 0) }, (_, i) => from + i);

/** Which cell along the level axis `way` holds `cell`, counted the way that points; and the cell that lies `by` along
    each of two such axes, at height j. */
const along = (cell, way) => { const axis = way.findIndex((v) => v !== 0); return way[axis] > 0 ? cell[axis] : -cell[axis] - 1; };
const cellAt = (ways, by, j) => {
  const out = [0, j, 0];
  ways.forEach((way, i) => { const axis = way.findIndex((v) => v !== 0); out[axis] = way[axis] > 0 ? by[i] : -by[i] - 1; });
  return out;
};

/** The blocks as the rules ask after them. */
function reading(cells) {
  const at = new Map(cells.map(([cell, made]) => [cell.join(), made]));
  const made = (cell) => at.get(cell.join()), stands = (cell) => at.has(cell.join());
  const uphill = (cell) => /_slant_(..)$/.exec(made(cell) ?? '')?.[1];
  const pane = (cell) => /(^|_)(window|glass)$/.test(made(cell) ?? '');
  const wall = (cell) => stands(cell) && !uphill(cell) && !pane(cell);
  /** Whether an empty cell is a doorway: up to three wide between two walls, under a lintel. */
  const doorway = (cell) => {
    const near = (way, most) => { const n = range(1, most + 1).find((by) => stands(add(cell, scale(way, by)))); return n !== undefined && wall(add(cell, scale(way, n))) ? n : Infinity; };
    return !stands(cell) && near(UP, 5) < Infinity && [0, 1].some((i) => near(SIDES[i], 3) + near(SIDES[i + 2], 3) <= 4);
  };
  let open;
  /** Whether an empty cell is out of doors: reached from round the house but through a doorway. */
  const outdoors = (cell) => {
    if (open === undefined) {
      const box = [0, 1, 2].map((i) => [Math.min(...cells.map(([c]) => c[i])) - 2, Math.max(...cells.map(([c]) => c[i])) + 2]), todo = [box.map(([from]) => from)];
      open = new Set([todo[0].join()]);
      while (todo.length > 0) {
        const from = todo.pop();
        for (const way of [...SIDES, UP, scale(UP, -1)]) {
          const next = add(from, way), id = next.join();
          if (open.has(id) || next.some((v, i) => v < box[i][0] || v > box[i][1]) || stands(next) || doorway(next)) continue;
          open.add(id);
          todo.push(next);
        }
      }
      open.box = box;
    }
    return open.has(cell.join()) || cell.some((v, i) => v < open.box[i][0] || v > open.box[i][1]);
  };
  /** The openings in the outer walls that `is` tells the cells of, as rectangles: columns [a0, a1) and rows [y0, y1) of
      the wall's own frame (`against`). */
  const openings = (is) => SIDES.flatMap((n) => {
    const left = new Map();
    const all = [...cells.map(([cell]) => cell), ...(is === doorway ? doorways(n) : [])];
    for (const cell of all) if (is(cell) && outdoors(add(cell, n))) { const wall = against(cell, n); left.set(`${wall.plane} ${wall.y} ${wall.a}`, wall); }
    const found = [];
    for (const wall of [...left.values()].sort((p, q) => p.plane - q.plane || p.y - q.y || p.a - q.a)) {
      const has = (a, y) => left.has(`${wall.plane} ${y} ${a}`);
      if (!has(wall.a, wall.y)) continue;
      let [a1, y1] = [wall.a + 1, wall.y + 1];
      while (has(a1, wall.y)) a1++;
      while (range(wall.a, a1).every((a) => has(a, y1))) y1++;
      for (const a of range(wall.a, a1)) for (const y of range(wall.y, y1)) left.delete(`${wall.plane} ${y} ${a}`);
      found.push({ ...wall, a0: wall.a, a1, y0: wall.y, y1 });
    }
    return found;
  });
  /** The empty cells beside a wall's end toward n: what `openings` asks after for doorways. */
  const doorways = (n) => {
    const r = cross(UP, n), found = new Map();
    for (const [cell] of cells) for (const by of [1, 2, 3]) { const next = add(cell, scale(r, by)); if (doorway(next)) found.set(next.join(), next); }
    return [...found.values()];
  };
  return { cells: cells.map(([cell]) => cell), made, uphill, pane, doorway, outdoors, openings, stands, wall };
}

/** The outer face of `cell` toward n, as the frame of the wall it belongs to: columns `a` of cells to the right as seen
    from outside, rows `y`, and cells out from the wall; `at` is a point of it in metres. */
function against(cell, n) {
  const r = cross(UP, n), plane = along(cell, n) + 1;
  return {
    n, r, plane, a: along(cell, r), y: cell[1],
    at: (u, y, out = 0) => add(add(scale(r, u), [0, y, 0]), scale(n, plane * GRID + out)),
    cell: (a, y, out = 0) => cellAt([r, n], [a, plane - 1 + out], y),
    /** The frame of `fit` at a point of the wall. */
    place(u, y) { return { by: this.at(u, y), yaw: Math.atan2(n[0], n[2]) * 180 / Math.PI }; },
  };
}

/** The faces of the blocks that something can stand before, for the shade they give. */
function faces(house) {
  return gathered(() => {
    for (const cell of house.cells) {
      if (house.pane(cell)) continue;
      const slant = house.uphill(cell), base = cell.map((v) => v * GRID);
      const put = (points) => facet(points.map((p) => add(base, scale(p, GRID))), STATIC, [0, 0, 0], 0, false);
      for (let axis = 0; axis < 3; axis++) for (const sign of [-1, 1]) {
        const beside = cell.map((v, i) => v + (i === axis ? sign : 0)), way = [0, 1, 2].map((i) => (i === axis ? sign : 0));
        if (house.stands(beside) && !house.uphill(beside) && !house.pane(beside)) continue;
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
  const [a, b] = [along([i, j, k], r), along([i, j, k], d)], level = j + b + 1;
  const on = (u, v, off = 0) => add(add(scale(r, u * GRID), scale(d, v * GRID)), add([0, (level - v) * GRID, 0], scale(n, off)));
  const cell = (u, v, up = level - v - 1) => cellAt([r, d], [u, v], up);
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
    all.push({ name, group, whole: true, needs, fallen: [], facets: make(whole) });
    if (rest !== undefined && parts.length > 1) {
      parts.forEach((own, i) => all.push({ name, group, whole: false, needs: own, fallen: parts.filter((_, o) => o !== i).flat(), facets: make(() => rest(i)) }));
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
    for (const [id, own] of slope.cells) if (house.outdoors(add(own, scale(UP, -1)))) soffit(...id.split(',').map(Number), own);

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
      seed(`gutter end ${slope.id} ${a0}`);
      const left = random() < 0.5, cuts = lengths(a0, a1, [2, 3]), loose = left ? 0 : cuts.length - 2, wide = [0.62, 0.62];
      cuts.slice(1).forEach((s1, i) => {
        const s0 = cuts[i], drop = i === loose ? 0.17 : 0;
        const at = (u) => {
          const share = (u - s0) / (s1 - s0);
          return add(add(on(u, edge), scale(slope.d, 0.085)), [0, -0.05 - drop * (left ? 1 - share : share), 0]);
        };
        const from = i === 0 ? s0 - wide[0] : s0 + 0.008, to = i === cuts.length - 2 ? s1 + wide[1] : s1 - 0.008;
        const lay = (u, v) => trough(at(u), at(v), slope.d);
        put(`gutter ${slope.id} ${s0}`, Array.from({ length: s1 - s0 }, (_, a) => [cell(s0 + a, b)]), () => lay(from, to),
          (a) => lay(a === 0 ? from : s0 + a + 0.05, a === s1 - s0 - 1 ? to : s0 + a + 0.95));
      });
      for (const s of left ? [1, -1] : [-1, 1]) if (downpipe(s < 0 ? a0 : a1 - 1, b, s, edge)) return;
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
            const from = own[0], to = last + 1 + past;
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
    /** Boards under a block that hangs out: level under the roof's foot, and else along the slope, over the steps that
        the blocks make there, with what closes them at a gable's end. */
    function soffit(a, b, own) {
      const flat = !has(a, b + 1), ends = [-1, 1].map((s) => (has(a + s, b) || house.stands(cell(a + s, b, own[1])) ? 0 : VERGE[1]));
      const low = (u, v) => add(on(u, flat ? b : v), [0, -GRID - 0.01, 0]), [u0, u1] = [a - ends[0], a + 1 + ends[1]];
      const at = (u, v) => (flat ? add(low(u, b), scale(slope.d, (v - b) * GRID)) : low(u, v));
      put(`soffit ${slope.id} ${a} ${b}`, [flat ? [own] : [own, cell(a, b + 1)]], () => {
        facet([at(u0, b), at(u0, b + 1), at(u1, b + 1), at(u1, b)].reverse(), STATIC, paint.under({ at: at(a, b) }), 0, true);
        if (flat) return;
        for (const [i, s] of [[0, -1], [1, 1]]) {
          if (ends[i] === 0) continue;
          const u = (s < 0 ? a : a + 1) + 0.02 * s, points = [low(u, b), at(u, b + 1), add(on(u, b + 1), [0, 0, 0])];
          facet(s * dot(cross(sub(points[1], points[0]), sub(points[2], points[0])), slope.r) > 0 ? points : points.reverse(), STATIC, paint.under({ at: points[0] }), 0, true);
        }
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

/** A window for every pane in an outer wall: the glass and its bars by the panes, the frame, sill and lintel by the
    wall round them, and shutters where the wall beside is free for them. */
function windows(house, put, paint, lit) {
  for (const wall of house.openings(house.pane)) {
    const { cell, a0, a1, y0, y1 } = wall, id = `${wall.n} ${wall.plane} ${a0} ${y0}`, columns = range(a0, a1), rows = range(y0, y1);
    const w = (a1 - a0) * GRID / 2, h = (y1 - y0) * GRID, t = 0.055, set = -0.15, bar = 0.035, o = wall.place((a0 + a1) / 2 * GRID, y0 * GRID);
    const flush = (a, y) => house.wall(cell(a, y)) && !house.stands(cell(a, y, 1));
    const lay = (...boxes) => () => fit(o, () => boxes.forEach((own) => box(...own)));
    /** What runs along the opening from `from` to `to`, one stretch for each of `parts`. */
    const run = (name, parts, from, to, own) => {
      const step = (to - from) / parts.length;
      put(`${name} ${id}`, parts, lay(own((from + to) / 2, (to - from) / 2)), (i) => lay(own(from + (i + 0.5) * step, step / 2))());
    };
    seed(`window ${id}`);
    // The pane, behind its bars, a lighter band leaning across it.
    const lean = between(0.25, 0.5) * h, from = between(-0.7, 0.1) * w, wide = between(0.35, 0.6) * w, shades = glass.map((of) => of({ at: [0, h / 2, 0] }));
    const shines = lit && random() < 0.5, shuttered = random() < 0.8, hangs = random() < 0.45 ? (random() < 0.5 ? -1 : 1) : 0;
    for (const a of columns) for (const y of rows) {
      const [x, up] = [(a - a0) * GRID - w, (y - y0) * GRID], side = (by) => (p) => p[0] - from - by - (p[1] / h - 0.5) * lean;
      put(`pane ${id} ${a} ${y}`, [[cell(a, y)]], () => fit(o, () => {
        const [right, left] = parted([[x, up], [x + GRID, up], [x + GRID, up + GRID], [x, up + GRID]].map((p) => [...p, set - 0.045]), side(0)), [rest, band] = parted(right, side(wide));
        [left, band, rest].forEach((points, i) => { if (points.length > 2) facet(points, STATIC, shines ? glow[i] : shades[i], shines ? -1 : 0); });
      }));
    }
    for (const a of range(a0 + 1, a1)) run(`bar ${a}`, rows.map((y) => [cell(a - 1, y), cell(a, y)]), 0, h, (y, half) => [[(a - a0) * GRID - w, y, set + 0.01], [bar, half, 0.04], paint.trim]);
    for (const y of range(y0 + 1, y1)) run(`rail ${y}`, columns.map((a) => [cell(a, y - 1), cell(a, y)]), -w, w, (x, half) => [[x, (y - y0) * GRID, set + 0.005], [half, 0.03, 0.04], paint.trim]);
    for (const [s, a] of [[-1, a0 - 1], [1, a1]]) {
      if (rows.every((y) => house.wall(cell(a, y)))) run(`stile ${s}`, rows.map((y) => [cell(a, y)]), 0, h, (y, half) => [[s * (w - t + 0.02), y, set], [t, half, 0.07], paint.trim]);
    }
    for (const [name, y, up] of [['foot', y0 - 1, t - 0.02], ['head', y1, h - t + 0.02]]) {
      if (columns.every((a) => house.wall(cell(a, y)))) run(name, columns.map((a) => [cell(a, y)]), -w, w, (x, half) => [[x, up, set], [half, t, 0.075], paint.trim]);
    }
    const tilt = [between(2, 6), 0, 0];
    for (const [name, y, past, own] of [
      ['sill', y0 - 1, 0.12, (x, half) => [[x, -0.03, 0.05], [half, 0.065, 0.15], paint.stone, tilt]],
      ['lintel', y1, 0.20, (x, half) => [[x, h + 0.09, 0.01], [half, 0.12, 0.05], paint.stone]],
    ]) {
      if (!columns.every((a) => flush(a, y))) continue;
      const over = [a0 - 1, a1].map((a) => flush(a, y)), parts = [...(over[0] ? [a0 - 1] : []), ...columns, ...(over[1] ? [a1] : [])];
      const ends = (i) => [parts[i] < a0 ? -w - past : (parts[i] - a0) * GRID - w, parts[i] >= a1 ? w + past : (parts[i] + 1 - a0) * GRID - w];
      const [x0, x1] = [ends(0)[0], ends(parts.length - 1)[1]];
      put(`${name} ${id}`, parts.map((a) => [cell(a, y)]), lay(own((x0 + x1) / 2, (x1 - x0) / 2)), (i) => { const [p, q] = ends(i); lay(own((p + q) / 2, (q - p) / 2))(); });
    }
    if (!shuttered || a1 - a0 > 3) continue;
    for (const [s, a] of [[-1, a0 - 1], [1, a1]]) {
      if (!rows.every((y) => flush(a, y))) continue;
      // One hangs askew, by its foot, where the wall has room for that.
      const askew = hangs === s && rows.every((y) => flush(a + s, y)), turn = askew ? -s * 10 : 0, x = s * (w + (askew ? 0.30 : 0.27)), dy = askew ? -0.05 : 0;
      put(`shutter ${id} ${s}`, [rows.map((y) => cell(a, y))], () => fit(o, () => {
        box([x, h / 2 + dy, 0.045], [0.23, h / 2 + 0.03, 0.028], paint.shutter, [0, 0, turn]);
        for (const y of [-h / 3, h / 3]) box(add([x, h / 2 + dy, 0.065], [y * Math.sin(-turn * Math.PI / 180), y, 0]), [0.19, 0.06, 0.03], paint.shutter, [0, 0, turn]);
      }));
    }
  }
}

/** A frame for every doorway in an outer wall, its leaf standing open against the side where the wall is freer; and a
    porch where a deck lies before it. */
function doors(house, put, paint, ground) {
  for (const wall of house.openings(house.doorway)) {
    const { cell, a0, a1, y0, y1 } = wall, id = `${wall.n} ${wall.plane} ${a0} ${y0}`, columns = range(a0, a1), rows = range(y0, y1);
    const w = (a1 - a0) * GRID / 2, h = (y1 - y0) * GRID, o = wall.place((a0 + a1) / 2 * GRID, y0 * GRID);
    const flush = (a, y) => house.wall(cell(a, y)) && !house.stands(cell(a, y, 1));
    for (const [s, a] of [[-1, a0 - 1], [1, a1]]) {
      const jamb = (from, to) => fit(o, () => box([s * (w + 0.02), (from + to) / 2, 0], [0.075, (to - from) / 2, 0.07], paint.trim));
      put(`jamb ${id} ${s}`, rows.map((y) => [cell(a, y)]), () => jamb(0, h + 0.06), (i) => jamb(i * GRID, i === rows.length - 1 ? h + 0.06 : (i + 1) * GRID));
    }
    const lintel = [a0 - 1, ...columns, a1], x = (i) => (i === 0 ? -w - 0.14 : i === lintel.length ? w + 0.14 : (i - 1) * GRID - w);
    const head = (from, to) => fit(o, () => box([(from + to) / 2, h + 0.05, 0.005], [(to - from) / 2, 0.09, 0.085], paint.trim));
    put(`header ${id}`, lintel.map((a) => [cell(a, y1)]), () => head(x(0), x(lintel.length)), (i) => head(x(i), x(i + 1)));
    const free = [-1, 1].map((s) => { let n = 0; while (n < 3 && rows.every((y) => flush((s < 0 ? a0 - 1 : a1) + s * n, y))) n++; return n; });
    if (Math.max(...free) > 1) {
      const hand = free[1] >= free[0] ? 1 : -1;
      // MORK_LOOK_LEAF=inside or =wall: flat on the wall's inner or outer face by the hinge, as blocks would hold it; =out: straight out.
      const flat = process.env.MORK_LOOK_LEAF, x = hand * 2 * w, z = flat === 'inside' ? -GRID - 0.03 : 0.03;
      put(`leaf ${id}`, [rows.map((y) => cell(hand < 0 ? a0 - 1 : a1, y))], () => fit(o, () => {
        if (!flat) return leafOf(w, h, { leaf: paint.shutter, ledges: paint.trim, angle: between(108, 122), hand });
        if (flat === 'out') return box([hand * (w + 0.03), h / 2, w], [0.03, h / 2, w], paint.shutter);
        box([x, h / 2, z], [w, h / 2, 0.03], paint.shutter);
        for (const y of [0.2, 0.55, 0.88]) box([x, y * h, z], [w - 0.08, 0.075, 0.055], paint.trim);
      }));
    }
    porch(house, put, paint, wall, id, ground);
  }
}

/** A porch over a deck at least two metres wide and one and a half deep, which lies flush before a doorway: tin on
    rafters from the wall under the eaves, over a beam on posts that stand on the deck, and a step down from it. */
function porch(house, put, paint, { cell, place, a0, a1, y0, y1, ...wall }, id, ground) {
  const deck = (a, out) => house.stands(cell(a, y0 - 1, out)) && !house.stands(cell(a, y0, out));
  if (!range(a0, a1).every((a) => deck(a, 1))) return;
  let [from, to, deep, top] = [a0, a1, 1, y1];
  while (deck(from - 1, 1)) from--;
  while (deck(to, 1)) to++;
  while (range(from, to).every((a) => deck(a, deep + 1))) deep++;
  while (range(from, to).every((a) => house.wall(cell(a, top)) && !house.stands(cell(a, top, 1)))) top++;
  const half = (to - from) * GRID / 2, out = deep * GRID, high = Math.min((top - y0) * GRID - 0.16, 3.2), low = high - 0.25 * (out + 0.5);
  if (to - from < 4 || deep < 3 || top === y1 || low < 2.2) return;
  const middle = (from + to) / 2 * GRID, o = place.call({ ...wall }, middle, y0 * GRID), column = (x) => Math.min(Math.max(Math.floor((x + middle) / GRID), from), to - 1);
  const lean = (u, v) => [lerp(-half - 0.35, half + 0.35, u), lerp(low, high, v) - 0.07 * Math.sin(Math.PI * u) * (1 - v), lerp(out + 0.5, 0, v)];
  const under = (z) => lerp(high, low, z / (out + 0.5));
  seed(`porch ${id}`);
  const cols = Math.round((2 * half + 0.7) / 0.94), patch = Math.floor(random() * cols);
  for (const c of range(0, cols)) {
    const [p, q] = [c, c + 1].map((v) => column(lerp(-half - 0.35, half + 0.35, v / cols)));
    put(`sheet ${id} ${c}`, [range(p, q + 1).map((a) => cell(a, top - 1))], () => fit(o, () => roofing(lean, {
      rows: 1, cols, waves: 2, thick: 0.04, paint: paint.tin, other: paint.rust, mended: c === patch ? [[0, c]] : [], gone: range(0, cols).filter((i) => i !== c).map((i) => [0, i]), ragged: 0.12,
    })));
  }
  const z = out - 0.15, beamed = under(z) - 0.30, doorway = [a0, a1].map((a) => a * GRID - middle);
  const posts = spread(-half + 0.15, half - 0.15, Math.max(Math.ceil((2 * half - 0.3) / 2.1), 1) + 1).map((x) => {
    // None stands before the door.
    if (x < doorway[0] - 0.1 || x > doorway[1] + 0.1) return x;
    return x < (doorway[0] + doorway[1]) / 2 ? doorway[0] - 0.12 : doorway[1] + 0.12;
  });
  const foot = (x) => cell(column(x), y0 - 1, deep);
  posts.forEach((x, i) => {
    const s = i === posts.length - 1 ? -1 : 1;
    put(`post ${id} ${i}`, [[foot(x)]], () => fit(o, () => {
      const by = between(-0.05, 0.05);
      beam([x, -0.05, z], [x + by, beamed - 0.05, z], 0.16, 0.16, paint.trim);
      beam([x + by, beamed - 0.55, z], [x + s * 0.45, beamed - 0.06, z], 0.09, 0.09, paint.trim);
    }));
    if (i === 0) return;
    const ends = [i === 1 ? -half - 0.1 : posts[i - 1], i === posts.length - 1 ? half + 0.1 : x];
    put(`beam ${id} ${i}`, [[foot(posts[i - 1]), foot(x)]], () => fit(o, () => beam([ends[0], beamed, z], [ends[1], beamed, z], 0.13, 0.17, paint.timber)));
  });
  for (const x of spread(-half + 0.3, half - 0.3, posts.length)) put(`spar ${id} ${x}`, [[cell(column(x), top - 1)]], () => fit(o, () => beam([x, under(out + 0.22) - 0.13, out + 0.22], [x, high - 0.13, 0.04], 0.09, 0.13, paint.timber)));
  const fall = y0 * GRID - ground, n = Math.max(Math.round(fall / 0.25) - 1, 0);
  if (n > 0) put(`step ${id}`, [range(a0, a1).map((a) => cell(a, y0 - 1, deep))], () => fit(o, () => steps((doorway[0] + doorway[1]) / 2, out, (a1 - a0) * GRID + 0.3, 0, n, paint.timber)));
}

/** A cap askew and a pot or two on every shaft of masonry that stands free over what is round it, and a coping on the
    ledges where it narrows. */
function chimneys(house, put, paint) {
  const masonry = (cell) => /brick$|stone$/.test(house.made(cell) ?? '') && !house.stands(add(cell, UP));
  const seen = new Set();
  for (const first of house.cells) {
    if (seen.has(first.join()) || !masonry(first)) continue;
    const group = [first];
    seen.add(first.join());
    for (const cell of group) for (const way of SIDES) {
      const next = add(cell, way);
      if (!seen.has(next.join()) && masonry(next)) { seen.add(next.join()); group.push(next); }
    }
    const [low, high] = [0, 2].map((i) => [Math.min(...group.map((c) => c[i])) * GRID, (Math.max(...group.map((c) => c[i])) + 1) * GRID]), y = (first[1] + 1) * GRID;
    const id = first.join(), size = [low, high].map(([a, b]) => b - a), at = [low, high].map(([a, b]) => (a + b) / 2);
    const against = SIDES.find((way) => group.every((cell) => /brick$|stone$/.test(house.made(add(add(cell, way), UP)) ?? '')));
    if (against !== undefined) {
      const [axis, across] = against[0] !== 0 ? [0, 1] : [1, 0], [near, far] = against[axis * 2] > 0 ? [1, 0] : [0, 1];
      const point = (i, u, up, past) => { const p = [0, y + up, 0], ends = [low, high]; p[axis * 2] = ends[axis][i] + (i === near ? 0 : Math.sign(ends[axis][far] - ends[axis][near]) * past); p[across * 2] = ends[across][u] + (u ? past : -past); return p; };
      put(`coping ${id}`, [group], () => hull([0, 1].flatMap((u) => [point(far, u, -0.03, 0.04), point(far, u, 0.05, 0.04), point(near, u, -0.03, 0.04), point(near, u, 0.20, 0.04)]), STATIC, paint.stone));
    } else if (group.every((cell) => SIDES.every((way) => group.some((own) => own.join() === add(cell, way).join()) || [0, -1].every((by) => !house.stands(add(add(cell, way), [0, by, 0]))))) && Math.max(...size) <= 1.5) {
      put(`crown ${id}`, [group], () => {
        box([at[0], y + 0.02, at[1]], [size[0] / 2 + 0.12, 0.09, size[1] / 2 + 0.12], paint.cap, [0, between(-2, 2), between(0.8, 1.6)]);
        const tall = random() < 0.5;
        drum([at[0] - 0.2 * size[0], y + 0.08, at[1] - 0.05], 0.16, tall ? 0.42 : 0.13, 6, paint.brick);
        drum([at[0] + 0.25 * size[0], y + 0.08, at[1] + 0.15], 0.16, tall ? 0.13 : 0.42, 6, paint.brick);
      });
    }
  }
}

/** What the years left on plastered walls: bricks toothing out of a bare patch into the plaster round it, and what
    water ran down from the sills. Thin faces a few millimetres off the blocks. */
function weathering(house, put, paint) {
  const plastered = (cell) => /plaster$/.test(house.made(cell) ?? ''), bricks = (cell) => /(^|_)brick$/.test(house.made(cell) ?? '');
  const lay = (wall, points, off, colour) => facet(points.map(([u, y]) => wall.at(u, y, off)), STATIC, colour, 0, true);
  for (const cell of house.cells) for (const n of plastered(cell) ? SIDES : []) {
    if (!house.outdoors(add(cell, n))) continue;
    const wall = against(cell, n), [u, y] = [wall.a * GRID, wall.y * GRID], bare = (a, up) => bricks(wall.cell(wall.a + a, wall.y + up)) && !house.stands(wall.cell(wall.a + a, wall.y + up, 1));
    const course = GRID / 2, tone = (at) => scale(paint.brick({ at }), between(0.9, 1.1));
    for (const s of [-1, 1]) if (bare(s, 0)) put(`tooth ${n} ${wall.plane} ${wall.a} ${wall.y} ${s}`, [[cell, wall.cell(wall.a + s, wall.y)]], () => {
      for (const c of [0, 1]) {
        const long = c === (s < 0 ? 0 : 1) ? between(0.16, 0.27) : between(0.02, 0.08), [p, q] = [y + c * course, y + (c + 1) * course], edge = s < 0 ? u : u + GRID, end = edge - s * long, skew = between(-0.04, 0.04);
        lay(wall, s < 0 ? [[edge, p], [end + skew, p], [end, q], [edge, q]] : [[end + skew, p], [edge, p], [edge, q], [end, q]], 0.004, tone(cell));
      }
    });
    for (const s of [-1, 1]) if (bare(0, s)) put(`tooth ${n} ${wall.plane} ${wall.a} ${wall.y} ${s} up`, [[cell, wall.cell(wall.a, wall.y + s)]], () => {
      const from = u + between(0.02, 0.22), to = Math.min(from + between(0.2, 0.3), u + GRID), [p, q] = s < 0 ? [y, y + course] : [y + course, y + GRID];
      if (random() < 0.75) lay(wall, [[from, p], [to, p], [to + between(-0.03, 0), q], [from + between(0, 0.03), q]], 0.0055, tone(cell));
    });
  }
  for (const wall of house.openings(house.pane)) {
    const { a0, a1, y0 } = wall, id = `${wall.n} ${wall.plane} ${a0} ${y0}`;
    seed(`streaks ${id}`);
    if (random() < 0.25) continue;
    const at = lerp(a0 + 0.3, a1 - 0.3, random()) * GRID, wide = between(0.25, 0.45), long = between(0.5, 0.95), top = y0 * GRID - 0.09;
    const tongues = [[-0.5, between(-0.1, 0.15), between(0.55, 1)], [between(0.12, 0.2), 0.5, between(0.55, 1)]].map(([from, to, share]) => (
      [[at + from * wide, top], [at + lerp(from, to, 0.25) * wide, top - long * share * between(0.86, 1)], [at + lerp(from, to, 0.8) * wide, top - long * share], [at + to * wide, top]]));
    for (const a of range(a0 - 1, a1 + 1)) for (const y of range(y0 - 3, y0)) {
      const cell = wall.cell(a, y);
      if (!plastered(cell) || house.stands(wall.cell(a, y, 1))) continue;
      const cut = tongues.map((points) => [(p) => p[0] - a * GRID, (p) => (a + 1) * GRID - p[0], (p) => p[1] - y * GRID, (p) => (y + 1) * GRID - p[1]].reduce((rest, side) => parted(rest, side)[0], points)).filter((points) => points.length > 2);
      if (cut.length > 0) put(`streak ${id} ${a} ${y}`, [[cell]], () => cut.forEach((points) => lay(wall, points, 0.004, paint.stain({ at: cell }))));
    }
  }
}

/** The study's own materials. `wall` is what covers a cut block's side, by the kind of the wall it belongs to. */
export const STUDY = {
  slate: slates,
  mended: [tin, rust],
  trim: bleached,
  under: deck,
  timber,
  shutter: teal,
  stone,
  tin,
  rust,
  cap: concrete,
  brick,
  stain,
  wall: (kind) => ({ boards: bleached }[kind] ?? plaster),
};

/** The same in the colours of the game's own blocks today, where it has one for the thing: a cover looks like what it
    covers. */
const wood = stuff(0xc49c6c, { shift: 0.17, dirt: 0x7f6242, soiled: () => 0.2 });
export const GAME = {
  ...STUDY,
  slate: wood,
  mended: [tin],
  trim: wood,
  under: stuff(0x7f6242, { shift: 0.12 }),
  timber: wood,
  stone: stuff(0x949086, { shift: 0.17, dirt: 0x665f50, soiled: () => 0.2 }),
  cap: stuff(0x949086, { shift: 0.08 }),
  brick: stuff(0x964637, { shift: 0.17, dirt: 0x713833, soiled: () => 0.25 }),
};

/** The dress of a house of `cells`, [[i, j, k], kind], in `paint` (STUDY or GAME), with the vertices baked: its roof,
    and unless `roofOnly` its windows, doors, porch and chimneys; `worn` adds what the years left on its plaster, and
    `lit` lights some of its windows. `ground` is the level of the ground in metres. */
export function dress(cells, paint, { ground, roofOnly = false, worn = false, lit = false }) {
  const house = reading(cells), { all, put } = pieces();
  roof(house, put, paint, ground);
  if (!roofOnly) {
    windows(house, put, paint, lit);
    doors(house, put, paint, ground);
    chimneys(house, put, paint);
  }
  if (worn) weathering(house, put, paint);
  const inside = (cell, p) => {
    if (house.pane(cell) || cell.some((v, i) => p[i] < v * GRID - 1e-4 || p[i] > (v + 1) * GRID + 1e-4)) return false;
    const way = house.uphill(cell);
    return way === undefined || dot(sub(p, lie(cell, way).p(0, 0)), lie(cell, way).n) < 1e-4;
  };
  const mesh = bake(all, { walls: faces(house), within: (needs, p) => needs.some((cell) => inside(cell, p)), ground });
  return { mesh, pieces: all };
}
