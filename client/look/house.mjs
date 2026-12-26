// One of the game's own houses for the dress to be tried on (task/roof-shape, never merged): the house with a loft of
// task/building-plans (content/packs/mork.deadvox.buildings.ts there: `mork.deadvox:house`, layout `loft`, look
// `plaster`), built as core/src/world/buildings builds it. Cells are half-metre blocks at [i, j, k], the plan's own
// lateral x and z and the storey's own height, its front to +z.
import { cross, random, seed } from './modelling.mjs';

/** The plan's letters, as bands of [from, to, role] over a storey of six blocks. A doorway is four high. */
const EXTERIOR = [[4, 6, 'outer']], INTERIOR = [[4, 5, 'inner'], [5, 6, 'floor']];
const PLAN = {
  rows: [
    '##ww##BB####ww##',
    '#_________+____#',
    '#_________+____w',
    '#_________+____w',
    '#_________d____#',
    '#_________d__oL#',
    '#_________+__oL#',
    '#_________+____#',
    '#_________+____w',
    '#_________+____w',
    '#_________+____#',
    '##ww##DD####ww##',
  ],
  letters: {
    '#': [[0, 2, 'foot'], [2, 6, 'outer']],
    '+': [[0, 5, 'inner'], [5, 6, 'floor']],
    _: [[5, 6, 'floor']],
    o: [],
    w: [[0, 1, 'foot'], [1, 2, 'sill'], [2, 4, 'window'], [4, 6, 'outer']],
    D: EXTERIOR,
    B: EXTERIOR,
    d: INTERIOR,
    L: [[0, 6, 'ladder']],
  },
  storey: 6,
  /** The loft's window in the west gable: [from, to] in z and in height over the loft's floor. */
  loft: { span: [4, 8], high: [2, 4] },
};
const WIDE = PLAN.rows[0].length, DEEP = PLAN.rows.length;
/** How deep the foundation goes here: the stage's ground is level, and nothing below is seen. */
const FOUNDATION = 3;

const key = (cell) => cell.join();

/** The house as the game builds it, by the roles of its blocks. */
function built() {
  const cells = new Map(), put = (at, role) => cells.set(key(at), [at, role]);
  PLAN.rows.forEach((row, k) => [...row].forEach((letter, i) => {
    put([i, -1, k], 'slab');
    for (let j = -1 - FOUNDATION; j < -1; j++) put([i, j, k], 'foundation');
    for (const [from, to, role] of PLAN.letters[letter]) for (let j = from; j < to; j++) put([i, j, k], role);
    // Before each outer doorway lies a metre's landing, as wide as the opening.
    if (letter === 'D' || letter === 'B') for (const out of [1, 2]) {
      const z = letter === 'D' ? k + out : k - out;
      put([i, -1, z], 'landing');
      put([i, -2, z], 'foundation');
    }
  }));
  // The roof, a block a column, hangs out by one all round; under its feet the walls go on, and so do the gables.
  const top = PLAN.storey, { span, high } = PLAN.loft;
  for (let k = -1; k <= DEEP; k++) {
    const inset = Math.min(k, DEEP - 1 - k), level = top + inset + 1;
    for (let i = -1; i <= WIDE; i++) {
      put([i, level, k], 'roof');
      if (inset < 0 || i < 0 || i >= WIDE) continue;
      const end = i === 0 || i === WIDE - 1;
      if (inset === 0) put([i, top, k], 'outer');
      else if (end) for (let j = top; j < level; j++) {
        const pane = i === 0 && k >= span[0] && k < span[1] ? j - top : NaN;
        put([i, j, k], pane < high[0] ? 'sill' : pane < high[1] ? 'window' : 'gable');
      }
    }
  }
  return cells;
}

/** Turns a pitched roof's blocks into slanted ones, by their neighbours alone: uphill is where the next course stands
    one higher, and at the ridge away from where it stands one lower. */
function slanted(cells) {
  const roof = (at) => cells.get(key(at))?.[1] === 'roof', turned = new Map();
  for (const [id, [[i, j, k], role]] of cells) {
    if (role !== 'roof') continue;
    const ways = [['pz', 0, 1], ['nz', 0, -1], ['px', 1, 0], ['nx', -1, 0]];
    const way = ways.find(([, x, z]) => roof([i + x, j + 1, k + z])) ?? ways.find(([, x, z]) => roof([i - x, j - 1, k - z]));
    if (way !== undefined) turned.set(id, way[0]);
  }
  for (const [id, way] of turned) cells.get(id)[1] = `roof_slant_${way}`;
}

/** What the plan lacks and the dress asks for: a deck before the front door for a porch to stand on, and a chimney
    outside the wall without a door, its shaft through the ridge's end. */
function completed(cells) {
  const door = [6, 8], clear = [5, 14];
  for (let i = clear[0]; i < clear[1]; i++) for (let k = DEEP; k < DEEP + 3; k++) {
    cells.set(key([i, -1, k]), [[i, -1, k], 'deck']);
    for (const j of [-2, -3]) cells.set(key([i, j, k]), [[i, j, k], 'foundation']);
  }
  if (door[0] < clear[0] || door[1] > clear[1]) throw new Error('the deck misses the door');
  const middle = DEEP / 2, ridge = PLAN.storey + middle + 1;
  for (const i of [WIDE, WIDE + 1]) for (let j = -1 - FOUNDATION; j < ridge + 2; j++) {
    const [from, to] = j < 5 ? [middle - 2, middle + 2] : [middle - 1, middle + 1];
    for (let k = from; k < to; k++) cells.set(key([i, j, k]), [[i, j, k], 'chimney']);
  }
}

/** What each role is of: the plan's own look, and the study's. `[kind of the lowest course, kind above]` is told apart
    by the height. */
const GAME = {
  outer: 'game_plaster', gable: 'game_plaster', foot: 'game_soiled_plaster', inner: 'game_wood', sill: 'game_wood', floor: 'game_wood', slab: 'natural_stone', landing: 'natural_stone',
  foundation: 'game_soiled_stone', roof: 'game_wood', window: 'glass', ladder: 'ladder_px', deck: 'game_wood', chimney: 'game_brick',
};
const STUDY = {
  outer: 'plaster', gable: 'boards', foot: 'soiled_plaster', inner: 'timber', sill: 'plaster', floor: 'timber', slab: 'stone', landing: 'stone',
  foundation: 'soiled_stone', roof: 'slate', window: 'glass', ladder: 'ladder_px', deck: 'timber', chimney: 'brick',
};

/** Where plaster has come off a wall and its bricks show: on each side of the house, by chance, a patch at the foot
    toward one end of every eight metres and a smaller one under the eaves toward the other. `kinds` is by cell. */
function patched(kinds) {
  const at = (cell) => kinds.get(key(cell))?.[1], of = (kind) => kind === 'plaster' || kind === 'soiled_plaster';
  for (const n of [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]]) {
    const r = cross([0, 1, 0], n), across = r.findIndex((v) => v !== 0), plane = n.findIndex((v) => v !== 0);
    const free = [...kinds.values()].filter(([cell, kind]) => of(kind) && at(cell.map((v, i) => v + n[i])) === undefined);
    // The wall is where most of what looks that way stands.
    const outer = Math.max(...free.map(([cell]) => cell[plane] * n[plane])), wall = free.filter(([cell]) => cell[plane] * n[plane] === outer).map(([cell]) => cell);
    const us = wall.map((cell) => cell[across]), [u0, u1] = [Math.min(...us), Math.max(...us) + 1], high = Math.max(...wall.map((cell) => cell[1])) + 1;
    seed(`patches ${n}`);
    const stretches = Math.max(Math.round((u1 - u0) / 16), 1);
    for (let i = 0; i < 2 * stretches; i++) {
      const low = i % 2 === 0, side = random() < 0.5 === low, share = (Math.floor(i / 2) + (side ? 0.05 + 0.2 * random() : 0.75 + 0.2 * random())) / stretches;
      const [u, v] = [u0 + share * (u1 - u0), low ? 1.6 + 0.8 * random() : high - 0.5 - 0.5 * random()];
      const [wide, tall] = low ? [1.2 + 0.5 * random(), 1.3 + 0.6 * random()] : [1.2 + 0.5 * random(), 0.6 + 0.4 * random()], lean = (random() - 0.5) * 0.8;
      for (const cell of wall) {
        const [x, y] = [cell[across] + 0.5 - u, cell[1] + 0.5 - v];
        if (((x - lean * y) / wide) ** 2 + (y / tall) ** 2 < 1) kinds.get(key(cell))[1] = 'brick';
      }
    }
  }
}

/** The house's cells, [[i, j, k], kind], at one of the trial's steps: `today` as the game has it, `slates` with slanted
    blocks for its roof, `dressed` with the deck and chimney too and windows for the dress to fill, and `study` with all
    of it in the study's materials. */
export function house(step) {
  const steps = ['today', 'slates', 'dressed', 'study'], n = steps.indexOf(step);
  if (n < 0) throw new Error(`no step ${step}`);
  const cells = built(), look = n < 3 ? GAME : STUDY;
  if (n >= 1) slanted(cells);
  if (n >= 2) completed(cells);
  const kinds = new Map();
  for (const [id, [at, role]] of cells) {
    const [part, way] = role.split('_slant_');
    let kind = look[part];
    if (kind === undefined) throw new Error(`nothing for ${role}`);
    if (way !== undefined) kind += `_slant_${way}`;
    if (n >= 2 && part === 'window') kind = 'window';
    if (n === 3 && part === 'sill' && at[1] === 1) kind = 'soiled_plaster';
    if (n === 3 && part === 'sill' && at[1] >= PLAN.storey) kind = 'boards';
    kinds.set(id, [at, kind]);
  }
  if (n === 3) patched(kinds);
  return [...kinds.values()];
}

/** The house's [x, y, z] in the squared scene, in metres from the farmhouse's own origin there: on the same spot, its
    floor half a metre over the ground. */
export const FROM_FARMHOUSE = [-4, 1, -3];
