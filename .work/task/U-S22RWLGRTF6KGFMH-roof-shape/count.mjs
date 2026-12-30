// The counts of DESIGN.md, from its rules: `node count.mjs`. Kept until the roof is built, then deleted with the unit.
// The house is the loft house of the study (8 x 6 m), its deck, chimney, posts and open leaves. Cells are half-metre
// blocks [i, j, k]; y is up. A block is `kind` or `kind:way`, the way being uphill for a slant and the
// backing for a panel.
const ROWS = ['##ww##BB####ww##', '#_________+____#', '#_________+____w', '#_________+____w', '#_________d____#', '#_________d__oL#', '#_________+__oL#', '#_________+____#', '#_________+____w', '#_________+____w', '#_________+____#', '##ww##DD####ww##'];
const LETTERS = {
  '#': [[0, 2, 'foot'], [2, 6, 'outer']], '+': [[0, 5, 'inner'], [5, 6, 'floor']], _: [[5, 6, 'floor']], o: [], w: [[0, 1, 'foot'], [1, 2, 'sill'], [2, 4, 'window'], [4, 6, 'outer']],
  D: [[4, 5, 'outer'], [5, 6, 'outer']], B: [[4, 5, 'outer'], [5, 6, 'outer']], d: [[4, 5, 'inner'], [5, 6, 'floor']], L: [[0, 6, 'ladder']],
};
const WIDE = 16, DEEP = 12, WAYS = { pz: [0, 0, 1], px: [1, 0, 0], nz: [0, 0, -1], nx: [-1, 0, 0] }, BACK = { pz: 'nz', nz: 'pz', px: 'nx', nx: 'px' };
const DIRS = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];
const add = (a, b, n = 1) => [a[0] + b[0] * n, a[1] + b[1] * n, a[2] + b[2] * n];
const right = ([x, , z]) => [z, 0, -x];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const sum = (all, of) => all.reduce((total, one) => total + of(one), 0);

class House {
  constructor(from) { this.at = new Map(from?.at); }
  put(cell, kind) { this.at.set(cell.join(), kind); }
  get(cell) { return this.at.get(cell.join()); }
  kind(cell) { return this.get(cell)?.split(':')[0]; }
  way(cell) { return this.get(cell)?.split(':')[1]; }
  cells() { return [...this.at.keys()].map((id) => id.split(',').map(Number)); }
  slant(cell, way) { return this.kind(cell) === 'slant' && (way === undefined || this.way(cell) === way); }
  /** An opaque cube. */
  wall(cell) { const kind = this.kind(cell); return kind !== undefined && !['slant', 'window', 'post', 'panel', 'ladder'].includes(kind); }
  without(cells) { const left = new House(this); for (const cell of cells) left.at.delete(cell.join()); return left; }
}

function built(steps = false, extras = true) {
  const house = new House();
  ROWS.forEach((row, k) => [...row].forEach((letter, i) => {
    house.put([i, -1, k], 'slab');
    for (const j of [-4, -3, -2]) house.put([i, j, k], 'foundation');
    for (const [from, to, kind] of LETTERS[letter]) for (let j = from; j < to; j++) house.put([i, j, k], kind);
    if ('DB'.includes(letter)) for (const out of [1, 2]) { const z = letter === 'D' ? k + out : k - out; house.put([i, -1, z], 'slab'); house.put([i, -2, z], 'foundation'); }
  }));
  for (let k = -1; k <= DEEP; k++) {
    const inset = Math.min(k, DEEP - 1 - k), level = 7 + inset;
    for (let i = -1; i <= WIDE; i++) {
      house.put([i, level, k], steps ? 'roof' : `slant:${k < DEEP / 2 ? 'pz' : 'nz'}`);
      if (inset < 0 || i < 0 || i >= WIDE) continue;
      if (inset === 0) house.put([i, 6, k], 'outer');
      else if (i === 0 || i === WIDE - 1) for (let j = 6; j < level; j++) {
        const pane = i === 0 && k >= 4 && k < 8;
        house.put([i, j, k], pane && j < 8 ? 'sill' : pane && j < 10 ? 'window' : 'gable');
      }
    }
  }
  if (!extras) return house;
  for (let i = 5; i < 14; i++) for (let k = DEEP; k < DEEP + 3; k++) { house.put([i, -1, k], 'deck'); for (const j of [-2, -3]) house.put([i, j, k], 'foundation'); }
  for (const i of [WIDE, WIDE + 1]) for (let j = -4; j < 15; j++) for (let k = j < 5 ? 4 : 5; k < (j < 5 ? 8 : 7); k++) house.put([i, j, k], 'chimney');
  for (const i of [5, 9, 13]) for (let j = 0; j < 4; j++) house.put([i, j, DEEP + 2], 'post');
  // The leaves, inside, flat on the wall beside each door.
  for (const i of [8, 9]) for (let j = 0; j < 4; j++) { house.put([i, j, 1], 'panel:nz'); house.put([i, j, DEEP - 2], 'panel:pz'); }
  return house;
}

/** The ground is level and lies under blocks of this height: faces against it do not show. */
const GROUND = -1;

/** What a block covers of its side toward `dir`: 'full', 'half <uphill>', or nothing. */
function cover(house, cell, dir) {
  if (house.wall(cell)) return 'full';
  if (!house.slant(cell)) return undefined;
  const way = WAYS[house.way(cell)], along = dir[0] * way[0] + dir[2] * way[2];
  if (dir[1] !== 0) return dir[1] < 0 ? 'full' : undefined;
  return along > 0 ? 'full' : along < 0 ? undefined : `half ${house.way(cell)}`;
}

/** The faces that show, by coverage from both sides: { cell, dir, kind, shape }. Thin blocks are counted by `thin`. */
function faces(house) {
  const out = [];
  for (const cell of house.cells()) {
    const kind = house.kind(cell);
    if (['post', 'panel', 'ladder'].includes(kind)) continue;
    DIRS.forEach((dir, d) => {
      const own = kind === 'window' ? 'full' : cover(house, cell, dir);
      if (own === undefined) return;
      const next = add(cell, dir), against = next[1] < GROUND ? 'full' : cover(house, next, dir.map((v) => -v));
      if (against === 'full' || (against !== undefined && against === own) || (kind === 'window' && house.kind(next) === 'window')) return;
      out.push({ cell, d, kind, shape: own === 'full' ? 'square' : 'half', way: house.way(cell) });
    });
    if (kind === 'slant') out.push({ cell, d: 6 + Object.keys(WAYS).indexOf(house.way(cell)), kind, shape: 'slope' });
  }
  return out;
}

/** The records of posts and panels: ends and edges against their like are hidden. */
function thin(house) {
  let count = 0;
  for (const cell of house.cells()) {
    const kind = house.kind(cell);
    if (kind === 'post') count += 8 + 2 * [1, -1].filter((y) => house.kind(add(cell, [0, y, 0])) !== 'post' && !house.wall(add(cell, [0, y, 0]))).length;
    if (kind === 'panel') { const r = right(WAYS[house.way(cell)]); count += 4 + 2 * [r, r.map((v) => -v), [0, 1, 0], [0, -1, 0]].filter((dir) => house.get(add(cell, dir)) !== house.get(cell) && !house.wall(add(cell, dir))).length; }
  }
  return count;
}

/** The far mesh: the near one's faces, joined to the largest rectangles of one kind that a scan finds in one plane and
    one chunk. A slope joins along its course only, and a face at the ground's height or a cut side not at all. Then
    every edge is split where another's corner lies on it, and at every block on a chunk's border. Returns the records:
    each draws two triangles that share an edge, and n corners in a plane take n - 2 triangles. `at` is where the house stands. */
function merged(all, at) {
  const groups = new Map(), polys = [];
  for (const { cell: from, d, kind, shape, way } of all) {
    const cell = add(from, at), chunk = cell.map((v) => v >> 4).join(), slope = d >= 6, half = shape === 'half';
    const axis = slope ? (d % 2 === 0 ? 0 : 2) : d >> 1, u = axis === 0 ? 2 : 0, v = axis === 1 ? 2 : 1;
    if (slope || half || from[1] <= GROUND) { polys.push({ cell, d, chunk, kind, slope, half, way, axis, u, v, wide: 1, high: 1 }); continue; }
    const id = `${chunk} ${d} ${kind} ${cell[axis]}`;
    if (!groups.has(id)) groups.set(id, { axis, u, v, d, chunk, cells: new Map() });
    groups.get(id).cells.set(`${cell[u]} ${cell[v]}`, cell);
  }
  // A course's slopes: runs along the level axis.
  const courses = new Map(), out = polys.filter((p) => !p.slope);
  for (const p of polys.filter((q) => q.slope)) {
    const along = p.d % 2 === 0 ? 0 : 2, id = `${p.chunk} ${p.d} ${p.kind} ${p.cell[1]} ${p.cell[2 - along]}`;
    if (!courses.has(id)) courses.set(id, []);
    courses.get(id).push({ ...p, along });
  }
  for (const course of courses.values()) {
    course.sort((p, q) => p.cell[p.along] - q.cell[q.along]);
    for (const p of course) { const last = out.at(-1); if (last?.slope && last.id === course && last.cell[p.along] + last.wide === p.cell[p.along]) last.wide++; else out.push({ ...p, id: course }); }
  }
  for (const group of groups.values()) {
    const left = group.cells, has = (u, v) => left.has(`${u} ${v}`);
    for (const cell of [...left.values()].sort((p, q) => p[group.u] - q[group.u] || p[group.v] - q[group.v])) {
      const [u, v] = [cell[group.u], cell[group.v]];
      if (!has(u, v)) continue;
      let [wide, high] = [1, 1];
      while (has(u, v + high)) high++;
      const column = (x) => Array.from({ length: high }, (_, y) => y).every((y) => has(x, v + y));
      while (column(u + wide)) wide++;
      for (let x = 0; x < wide; x++) for (let y = 0; y < high; y++) left.delete(`${u + x} ${v + y}`);
      out.push({ ...group, cell, wide, high });
    }
  }
  // Their corners, in blocks.
  for (const p of out) {
    if (p.slope) {
      const way = WAYS[Object.keys(WAYS)[p.d - 6]], w = way.findIndex((n) => n !== 0), corner = (l, up) => { const c = [...p.cell]; c[p.along] += l; c[1] += up; c[w] += way[w] > 0 ? up : 1 - up; return c; };
      p.corners = [corner(0, 0), corner(p.wide, 0), corner(p.wide, 1), corner(0, 1)];
    } else {
      const base = [...p.cell]; if (p.d % 2 === 1) base[p.axis]++;
      const corner = (x, y) => { const c = [...base]; c[p.u] += x; c[p.v] += y; return c; };
      p.corners = [corner(0, 0), corner(p.wide, 0), corner(p.wide, p.high), corner(0, p.high)];
      // The corner a cut side lacks is the high one at its downhill end.
      if (p.half) p.corners.splice(WAYS[p.way][p.u] > 0 ? 3 : 2, 1);
    }
  }
  const points = new Map();
  for (const p of out) { if (!points.has(p.chunk)) points.set(p.chunk, new Set()); for (const c of p.corners) points.get(p.chunk).add(c.join()); }
  let records = 0;
  for (const p of out) {
    let extra = 0;
    p.corners.forEach((from, i) => {
      const to = p.corners[(i + 1) % p.corners.length], moved = [0, 1, 2].filter((axis) => from[axis] !== to[axis]);
      if (moved.length !== 1) return;
      const [axis] = moved, border = [0, 1, 2].some((other) => other !== axis && from[other] % 16 === 0);
      for (let v = Math.min(from[axis], to[axis]) + 1; v < Math.max(from[axis], to[axis]); v++) { const c = [...from]; c[axis] = v; if (border || points.get(p.chunk).has(c.join())) extra++; }
    });
    records += Math.ceil((p.corners.length + extra - 2) / 2);
  }
  return { records, joined: out.length };
}

/** The far mesh of today: a cell of a metre with any block in it is a cube, seen against cells without one. */
function today(house, at, size) {
  const cells = new Set(house.cells().filter((cell) => !['post', 'panel', 'ladder'].includes(house.kind(cell))).map((cell) => add(cell, at).map((v) => Math.floor(v / size)).join()));
  return sum([...cells], (id) => { const cell = id.split(',').map(Number); return DIRS.filter((dir) => { const next = add(cell, dir); return (next[1] + 1) * size - 1 >= at[1] + GROUND && !cells.has(next.join()); }).length; });
}

// ---- Trim, from the whole house as the plan builds it. A piece is { name, tris, home, needs }: the block that draws it,
// which is the slant for a slate and else the voxel of the piece's middle, held in the house's envelope, and the blocks
// it hangs on. A run, `run` and `n`, is cut to one block a piece; `ends` are the triangles more that each end shows when
// its neighbour in the run is gone. From afar the unbroken stretches of a run join by up to four. ----
const UP = [0, 1, 0], DOWN = [0, -1, 0], neg = (dir) => dir.map((v) => -v);

/** Out of doors: the empty cells reached from round the house, but not through a doorway. */
function outdoors(house, doorway) {
  const all = house.cells(), box = [0, 1, 2].map((i) => [Math.min(...all.map((c) => c[i])) - 1, Math.max(...all.map((c) => c[i])) + 1]);
  const todo = [box.map(([from]) => from)], open = new Set([todo[0].join()]);
  while (todo.length > 0) {
    const from = todo.pop();
    for (const dir of DIRS) { const next = add(from, dir); if (next.some((v, i) => v < box[i][0] || v > box[i][1]) || open.has(next.join()) || house.get(next) !== undefined || doorway(next)) continue; open.add(next.join()); todo.push(next); }
  }
  return (cell) => open.has(cell.join()) || cell.some((v, i) => v < box[i][0] || v > box[i][1]);
}

/** The cuts of a course into lengths of 2 or 3, none over a cut of the course below. */
function lengths(from, to, under) {
  let best;
  const go = (at, cuts, over) => {
    if (best !== undefined && over >= best.over) return;
    if (at === to) { best = { cuts, over }; return; }
    for (const long of [3, 2]) if (at + long <= to && to - at - long !== 1) go(at + long, [...cuts, at + long], over + (at + long < to && under.has(at + long) ? 1 : 0));
  };
  go(from, [from], 0);
  return best?.cuts ?? [from, to];
}

const FAR = ['gutter', 'soffit', 'barge', 'sheet', 'beam', 'shutter'];
function trim(house) {
  const all = house.cells(), low = [0, 1, 2].map((i) => Math.min(...all.map((c) => c[i]))), high = [0, 1, 2].map((i) => Math.max(...all.map((c) => c[i])));
  const out = [], put = (name, tris, middle, needs, run, n, ends = [0, 0], far = tris) => out.push({ name, tris, home: middle.map((v, i) => Math.min(Math.max(Math.floor(v), low[i]), high[i])), needs, run, n, ends, far });
  const solid = (cell) => house.wall(cell);
  const doorway = (cell) => house.get(cell) === undefined && cell[0] >= 0 && cell[0] < WIDE && cell[2] >= 0 && cell[2] < DEEP && cell[1] >= 0 && cell[1] < 4 && 'DB'.includes(ROWS[cell[2]][cell[0]]);
  const outside = outdoors(house, doorway);
  // The roof, course by course.
  for (const name of ['pz', 'nz']) {
    const way = WAYS[name], r = right(way), slants = house.cells().filter((c) => house.slant(c, name)), a = (c) => c[0], like = (c) => house.slant(c, name);
    const rows = [...new Set(slants.map((c) => c[1]))].sort((p, q) => p - q);
    let below = new Set();
    for (const y of rows) {
      const row = slants.filter((c) => c[1] === y).sort((p, q) => a(p) - a(q)), from = a(row[0]), to = a(row.at(-1)) + 1, cuts = new Set(lengths(from, to, below)), low = y === rows[0];
      const cap = like(row[0]) && house.slant(add(row[0], way), BACK[name]) && name === 'pz' ? new Set(lengths(from, to, new Set())) : undefined;
      for (const c of row) {
        const ends = (set) => [a(c), a(c) + 1].filter((v) => set.has(v)).length, bare = (set, tris) => [a(c), a(c) + 1].map((v) => set.has(v) ? 0 : tris);
        put('slate', 4 + ends(cuts) + (low ? 2 : 0), c, [c], `slate ${name} ${y}`, a(c), bare(cuts, 1));
        if (cap !== undefined) put('cap', 8 + 2 * ends(cap), add(c, UP), [c, add(c, way)], 'cap', a(c), bare(cap, 2));
        if (low) put('gutter', 8 + ends(cuts), add(c, way, -1), [c], `gutter ${name}`, a(c), [2, 2], 4);
        if (outside(add(c, DOWN))) put('soffit', 2, add(c, DOWN), [c], low ? `soffit ${name}` : undefined, a(c));
        for (const s of [1, -1]) if (house.get(add(c, r, s)) === undefined) { put('barge', 8, add(c, r, s), [c], `barge ${name} ${s}`, y, [2, 2], 4); put('side', 1, add(c, r, s), [c]); }
      }
      below = cuts;
    }
    // The pipe at the right-hand end, down the corner of the wall.
    const wall = add(add(add(slants.filter((c) => c[1] === rows[0]).sort((p, q) => dot(q, r) - dot(p, r))[0], way), DOWN), r, -1);
    put('elbow', 30, add(wall, way, -1), [wall, add(add(wall, way, -1), UP)]);
    for (let c = add(wall, DOWN); c[1] >= 0 && solid(c); c = add(c, DOWN)) put('pipe', c[1] % 2 === 0 ? 20 : 10, add(c, way, -1), [c], `pipe ${name}`, c[1], [6, 6]);
  }
  // Openings in the outer walls, as rectangles.
  for (const n of Object.values(WAYS)) for (const is of [(c) => house.kind(c) === 'window', doorway]) {
    const r = right(n), cells = [];
    for (let i = -1; i <= WIDE; i++) for (let j = 0; j < 15; j++) for (let k = -1; k <= DEEP; k++) if (is([i, j, k]) && outside(add([i, j, k], n))) cells.push([i, j, k]);
    const left = new Set(cells.map((c) => c.join())), has = (c) => left.has(c.join());
    for (const first of cells.sort((p, q) => p[1] - q[1] || dot(p, r) - dot(q, r))) {
      if (!has(first)) continue;
      let [wide, high] = [1, 1];
      while (has(add(first, r, wide))) wide++;
      while (has(add(first, UP, high))) high++;
      const at = (x, y) => add(add(first, r, x), UP, y), flush = (c) => solid(c) && house.get(add(c, n)) === undefined, list = (size) => Array.from({ length: size }, (_, i) => i);
      for (const x of list(wide)) for (const y of list(high)) left.delete(at(x, y).join());
      if (is === doorway) {
        for (const x of [-1, wide]) for (const y of list(high)) put('jamb', 8, add(at(x, y), n), [at(x, y)], `jamb ${n} ${first} ${x}`, y, [2, 2]);
        for (const x of list(wide + 2)) put('header', 8, add(at(x - 1, high), n), [at(x - 1, high)], `header ${n} ${first}`, x, [2, 2]);
        if (n === WAYS.pz) porch(high, n, r);
        continue;
      }
      for (const x of list(wide)) for (const y of list(high)) {
        put('pane', 4, at(x, y), [at(x, y)]);
        if (x > 0) put('bar', 8, at(x, y), [at(x, y), at(x - 1, y)]);
        if (y > 0) put('bar', 8, at(x, y), [at(x, y), at(x, y - 1)]);
        [x === 0 && at(-1, y), x === wide - 1 && at(wide, y), y === 0 && at(x, -1), y === high - 1 && at(x, high)].forEach((beside, side) => { if (beside) put('frame', 6, at(x, y), [beside, at(x, y)], `frame ${n} ${first} ${side}`, side < 2 ? y : x, [2, 2]); });
      }
      for (const [name, y] of [['sill', -1], ['lintel', high]]) for (const x of list(wide)) put(name, 8 + (x === 0 ? 6 : 0) + (x === wide - 1 ? 6 : 0), add(at(x, y), n), [at(x, y)], `${name} ${n} ${first}`, x, [2, 2]);
      if (high >= 2 && wide <= 3) for (const x of [-1, wide]) if (list(high).every((y) => flush(at(x, y)))) put('shutter', 30, add(at(x, high >> 1), n), list(high).map((y) => at(x, y)), undefined, 0, undefined, 2);
    }
  }
  // The porch: tin from the wall over the deck, on spars, over beams from post to post.
  function porch(high, n, r) {
    const posts = house.cells().filter((c) => house.kind(c) === 'post' && house.kind(add(c, UP)) !== 'post').sort((p, q) => dot(p, r) - dot(q, r));
    for (let i = 5; i < 14; i++) { const c = [i, high + 1, DEEP - 1]; for (const half of [0, 1]) put('sheet', 12, add(c, n, 1 + 2 * half), [c], `sheet ${half}`, i, [2, 2], 4); if (i % 4 === 1) put('spar', 10, add(c, n, 2), [c]); }
    posts.forEach((c, i) => { put('brace', 10, c, [c]); if (i > 0) put('beam', 20, add(c.map((v, k) => (v + posts[i - 1][k]) / 2), UP), [posts[i - 1], c], undefined, 0, undefined, 12); });
  }
  // The leaves' ledges, and the chimney.
  for (const cell of house.cells()) {
    if (house.kind(cell) === 'panel' && cell[1] % 2 === 0) put('ledge', 10, cell, [cell]);
    if (house.kind(cell) === 'chimney' && house.get(add(cell, UP)) === undefined) {
      const free = Object.values(WAYS).filter((dir) => house.kind(add(cell, dir)) !== 'chimney').length, goesOn = Object.values(WAYS).some((dir) => house.kind(add(add(cell, dir), UP)) === 'chimney');
      put(goesOn ? 'coping' : 'crown', goesOn ? 6 : 22 + 4 * free, add(cell, UP), [cell]);
    }
  }
  return out;
}
/** What stands of the trim on `now`: a piece while each of its blocks is what the plan put there, with an end laid bare
    where the next piece of its run is gone. */
function drawn(pieces, plan, now) {
  const at = (p, by) => `${p.run} ${p.n + by}`, planned = new Set(pieces.map((p) => at(p, 0)));
  const standing = pieces.filter((p) => p.needs.every((cell) => now.get(cell) === plan.get(cell))), left = new Set(standing.map((p) => at(p, 0)));
  return standing.map((p) => ({ ...p, tris: p.tris + (p.run === undefined ? 0 : sum([0, 1], (end) => { const next = at(p, 2 * end - 1); return planned.has(next) && !left.has(next) ? p.ends[end] : 0; })) }));
}
/** The same from afar: in one chunk, what stands of a run without a gap joined by up to four from its start. */
function afar(pieces, at = [0, 0, 0]) {
  const out = [], runs = new Map();
  for (const piece of pieces) if (FAR.includes(piece.name)) {
    if (piece.run === undefined) { out.push({ ...piece, tris: piece.far }); continue; }
    const id = `${piece.run} ${add(piece.home, at).map((v) => v >> 4)}`;
    if (!runs.has(id)) runs.set(id, []);
    runs.get(id).push(piece);
  }
  for (const run of runs.values()) {
    let long = 0, last;
    for (const piece of run.sort((p, q) => p.n - q.n)) { long = last === piece.n - 1 && long < 4 ? long + 1 : 1; last = piece.n; if (long === 1) out.push({ ...piece, tris: piece.far }); }
  }
  return out;
}
const total = (pieces) => sum(pieces, (piece) => piece.tris);

// ---- The torch. The walk from `eye` to `point` through the voxels, three ways to treat a slant: 'shape', by its exact
// solid wherever the walk meets it; 'end', shut but where the walk ends in its open half; 'moved', shut, the end moved
// into the open voxel over it. ----
function clear(house, eye, point, rule) {
  const cell = eye.map(Math.floor), to = point.map((v, i) => v - eye[i]), shut = (c) => house.wall(c) || house.slant(c);
  const end = point.map(Math.floor);
  if (rule === 'moved' && house.slant(end)) {
    const way = WAYS[house.way(end)], over = add(end, UP), before = add(end, way, -1), at = shut(over) ? before : over;
    return !shut(at) && clear(house, eye, point.map((v, i) => Math.min(Math.max(v, at[i] + 1 / 256), at[i] + 255 / 256)), 'none');
  }
  const f = (c, t) => { const way = WAYS[house.way(c)], w = way[0] !== 0 ? 0 : 2, x = eye[w] + to[w] * t - c[w]; return (way[w] > 0 ? x : 1 - x) - (eye[1] + to[1] * t - c[1]); };
  for (let from = 0, came; ;) {
    const next = [0, 1, 2].map((i) => to[i] === 0 ? Infinity : (cell[i] + (to[i] > 0 ? 1 : 0) - eye[i]) / to[i]);
    const last = cell.join() === end.join(), axis = next.indexOf(Math.min(...next)), till = last ? 1 : Math.min(next[axis], 1);
    if (house.wall(cell)) return false;
    if (house.slant(cell)) {
      if (rule === 'none' || (rule !== 'shape' && !last)) return false;
      const leaves = last ? undefined : DIRS[2 * axis + (to[axis] > 0 ? 1 : 0)], walls = [DOWN, WAYS[house.way(cell)]].map(String);
      if ((came && walls.includes(String(came))) || (leaves && walls.includes(String(leaves))) || f(cell, from) > 1e-9 || f(cell, till) > 1e-9) return false;
    }
    if (last || next[axis] >= 1) return true;
    came = DIRS[2 * axis + (to[axis] > 0 ? 0 : 1)]; cell[axis] += Math.sign(to[axis]); from = next[axis];
  }
}

// ---- The numbers ----
const house = built(), blocks = (h, kind) => h.cells().filter((cell) => h.kind(cell) === kind).length;
console.log('blocks', house.at.size, 'slants', blocks(house, 'slant'));
const near = (h) => faces(h).filter((face) => face.kind !== 'window').length;
console.log('near, without windows: steps', near(built(true, false)), '| slants', near(built(false, false)), '| slants, deck, chimney', near(house), '| posts and leaves', thin(house));

const hole = (i0, i1, k0, k1) => (h) => h.without(h.cells().filter((c) => h.slant(c) && c[0] >= i0 && c[0] < i1 && c[2] >= k0 && c[2] < k1));
const states = { whole: (h) => h, 'one block out': hole(5, 6, 8, 9), '4 x 4 at the gable': hole(-1, 3, 7, 11), '8 x 4 at the gable': hole(-1, 7, 7, 11), 'half the roof, every second block': (h) => h.without(h.cells().filter((c) => h.slant(c) && (c[0] + c[2]) % 2 === 0)) };
/** Every place in a chunk that a house may have: plans stand on even blocks. */
const places = []; for (let x = 0; x < 16; x += 2) for (let y = 0; y < 16; y += 2) for (let z = 0; z < 16; z += 2) places.push([x + 32, y + 32, z + 32]);
const spread = (values) => { const all = [...values].sort((a, b) => a - b); return `${all[0]} to ${all.at(-1)}, middle ${all[all.length >> 1]}`; };
for (const [name, break_] of Object.entries(states)) {
  const shown = faces(break_(house)), counts = places.map((at) => merged(shown, at));
  console.log(`far, ${name}: records ${spread(counts.map((c) => c.records))}; rectangles alone ${spread(counts.map((c) => c.joined))}`);
}
for (const size of [2, 4]) console.log(`far ${size / 2} m, steps, today's rule: ${spread(places.map((at) => today(built(true), at, size)))}`);

const pieces = trim(house), by = {};
for (const { name, tris } of pieces) { by[name] ??= [0, 0]; by[name][0]++; by[name][1] += tris; }
console.log('trim near', pieces.length, 'pieces', total(pieces), 'triangles', JSON.stringify(by));
console.log('trim far', spread(places.map((at) => total(afar(pieces, at)))), 'triangles');
const loads = (at, of) => { const load = new Map(); for (const piece of pieces) { const id = add(piece.home, at).map((v) => v >> 4).join(); load.set(id, (load.get(id) ?? 0) + of(piece)); } return [...load.values()]; };
console.log('pages of 64 for the trim', spread(places.map((at) => sum(loads(at, (p) => p.tris), (n) => Math.ceil(n / 64)))));
console.log('trim triangles in the fullest chunk: whole', spread(places.map((at) => Math.max(...loads(at, (p) => p.tris)))), '| every end bare', spread(places.map((at) => Math.max(...loads(at, (p) => p.tris + p.ends[0] + p.ends[1])))));
console.log('blocks a piece hangs on, at most', Math.max(...pieces.map((p) => p.needs.length)), '| farthest from the one that draws it', Math.max(...pieces.flatMap((p) => p.needs.map((c) => Math.max(...c.map((v, i) => Math.abs(v - p.home[i])))))), '| hung on nothing', pieces.filter((p) => p.needs.some((c) => house.get(c) === undefined)).length);
for (const [name, break_] of Object.entries(states)) { const now = drawn(pieces, house, break_(house)); console.log(`trim, ${name}:`, now.length, 'pieces', total(now), 'triangles'); }
for (const [name, break_] of Object.entries(states)) { const now = drawn(pieces, house, break_(house)); console.log(`trim far, ${name}:`, spread(places.map((at) => total(afar(now, at))))); }

// The torch on the roof, from the eye of a body in the yard, 1.6 m up, so far from the eave: of the points of the slope
// that the exact shapes leave clear, those that each rule leaves dark.
const facing = house.cells().filter((c) => house.slant(c, 'nz')), dots = facing.flatMap((c) => [0.1, 0.3, 0.5, 0.7, 0.9].flatMap((x) => [0.1, 0.3, 0.5, 0.7, 0.9].map((u) => [c[0] + x, c[1] + u + 0.003, c[2] + 1 - u + 0.003])));
for (const away of [4, 8, 12, 16]) {
  const eye = [8.3, 3.2, DEEP + 1 + 2 * away], seen = dots.filter((p) => clear(house, eye, p, 'shape'));
  console.log(`torch ${away} m from the eave: ${seen.length} of ${dots.length} points clear; left dark by 'end'`, seen.filter((p) => !clear(house, eye, p, 'end')).length, "by 'moved'", seen.filter((p) => !clear(house, eye, p, 'moved')).length);
}
const loft = [[3.3, 9.2, 5.6], [8.2, 8.7, 4.1], [13.1, 9.9, 7.2], [2.5, 7.5, 2.9]];
console.log('from the loft, points of the closed roof lit', loft.map((eye) => dots.filter((p) => clear(house, eye, p, 'shape')).length).join());
const small = (blocks) => { const h = new House(); for (const [cell, kind] of blocks) h.put(cell, kind); return h; };
const bone = [small([[[0, 0, 0], 'slant:px']]), [-0.5, -0.7, 0.5], [0.1, 0.11, 0.5]], parapet = [small([[[0, 0, 0], 'slant:px'], [[-2, 0, 0], 'outer']]), [-4, 1.5, 0.5], [0.5, 0.51, 0.5]];
for (const [name, [h, eye, point]] of [['breach', bone], ['parapet', parapet]]) console.log(`${name}: lit`, ['shape', 'end', 'moved'].map((rule) => `${rule} ${clear(h, eye, point, rule)}`).join(', '));
const groups = []; for (let x = 0; x < 4; x++) for (let y = 0; y < 4; y++) for (let z = 0; z < 4; z++) groups.push(new Set(house.cells().filter((c) => house.slant(c)).map((c) => add(c, [x, y, z]).map((v) => v >> 2).join())).size);
console.log('groups of 4 x 4 x 4 voxels that hold a slant', spread(groups));
