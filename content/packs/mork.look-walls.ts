// What the look study's farmhouse and garage are built of (task/look-study, never merged). Colours, spreads, panel
// sizes and slides are those of the study's buildings (client/look/buildings.mjs: stuff, kind); the shares of soiled
// panels are its `soiled` at the height each block stands.
type Finish = {
  panel: [number, number];
  rows: [number, number];
  upright: 0 | 1;
  tone_percent: number;
  dirt_colour: [number, number, number];
  dirt_percent: number;
  slide_mm: number;
};

const rgb = (hex: number): [number, number, number] => [hex >> 16, (hex >> 8) & 255, hex & 255];

function wall(colour: number, finish: Omit<Finish, 'upright' | 'dirt_colour' | 'slide_mm'> & { dirt: number; slide_mm?: number }) {
  const { dirt, slide_mm = 70, ...rest } = finish;
  return { opaque: true, emission: 0, solid: true, shape: 'cube', colour: rgb(colour), finish: { ...rest, upright: 0 as const, dirt_colour: rgb(dirt), slide_mm } };
}

/** Of boards that stand, a block wide each. */
const upright = (block: ReturnType<typeof wall>) => ({ ...block, finish: { ...block.finish, upright: 1 as const } });

const wood = wall(0xc49c6c, { panel: [1, 3], rows: [1, 2], tone_percent: 17, dirt: 0x7f6242, dirt_percent: 20 });

export default {
  plaster: wall(0xaba189, { panel: [3, 6], rows: [1, 2], tone_percent: 7, dirt: 0x81765f, dirt_percent: 10 }),
  soiled_plaster: wall(0xaba189, { panel: [3, 6], rows: [1, 2], tone_percent: 7, dirt: 0x81765f, dirt_percent: 60 }),
  stone: wall(0x706d65, { panel: [1, 3], rows: [1, 1], tone_percent: 17, dirt: 0x4c473b, dirt_percent: 17 }),
  soiled_stone: wall(0x706d65, { panel: [1, 3], rows: [1, 1], tone_percent: 17, dirt: 0x4c473b, dirt_percent: 50 }),
  brick: wall(0x71503f, { panel: [1, 2], rows: [1, 1], tone_percent: 17, dirt: 0x54403a, dirt_percent: 25, slide_mm: 30 }),
  timber: wall(0x6f6251, { panel: [1, 3], rows: [1, 2], tone_percent: 17, dirt: 0x463c30, dirt_percent: 20 }),
  boards: upright(wall(0x8d8470, { panel: [2, 5], rows: [1, 1], tone_percent: 13, dirt: 0x5f5646, dirt_percent: 20, slide_mm: 0 })),
  concrete: wall(0x8b887d, { panel: [3, 6], rows: [1, 1], tone_percent: 7, dirt: 0x5f594c, dirt_percent: 40 }),
  wash: wall(0x9b978a, { panel: [3, 5], rows: [1, 2], tone_percent: 6, dirt: 0x726a5a, dirt_percent: 10 }),
  blue_paint: wall(0x4d6274, { panel: [3, 6], rows: [2, 2], tone_percent: 10, dirt: 0x6d6a5e, dirt_percent: 25 }),
  slate: wall(0x4d5054, { panel: [2, 3], rows: [1, 1], tone_percent: 13, dirt: 0x5c5a45, dirt_percent: 18, slide_mm: 0 }),
  slate_slant: {
    ...wall(0x4d5054, { panel: [2, 3], rows: [1, 1], tone_percent: 13, dirt: 0x5c5a45, dirt_percent: 18, slide_mm: 0 }),
    shape: 'slant' as const,
  },
  // A window for the dress to draw (client/src/look.c, `dressed_window`): told by its colour, a hair off the game's glass.
  window: { opaque: false, emission: 0, solid: true, shape: 'cube' as const, colour: rgb(0xb5d3e2) },
  // The game's own building blocks, as task/building-plans has them in mork.building-blocks: this branch is older.
  game_plaster: wall(0xe0d3b4, { panel: [3, 6], rows: [1, 2], tone_percent: 7, dirt: 0xaa9c7e, dirt_percent: 10 }),
  game_soiled_plaster: wall(0xe0d3b4, { panel: [3, 6], rows: [1, 2], tone_percent: 7, dirt: 0xaa9c7e, dirt_percent: 60 }),
  game_wood: wood,
  game_soiled_stone: wall(0x949086, { panel: [1, 3], rows: [1, 1], tone_percent: 17, dirt: 0x665f50, dirt_percent: 50 }),
  game_brick: wall(0x964637, { panel: [1, 2], rows: [1, 1], tone_percent: 17, dirt: 0x713833, dirt_percent: 25, slide_mm: 30 }),
  game_wood_slant: { ...wood, shape: 'slant' as const },
};
