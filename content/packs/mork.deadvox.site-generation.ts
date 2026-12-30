import { ids } from '../packs.ts';
import { keyed } from '../lib/pack.ts';
import { walkSlope } from '../lib/slope.ts';

const natural = (name: string) => `${ids.naturalWorld}:${name}`;
const building = (name: string) => `${ids.buildingBlocks}:${name}`;
const manufactured = (name: string) => `${ids.manufacturedBlocks}:${name}`;
const structures = (name: string) => `${ids.structures}:${name}`;
const site = (name: string) => `${ids.deadvoxSiteGeneration}:${name}`;
const plan = (name: string) => `mork.deadvox:${name}`;

// Bare rock from the skin down, for the countries whose ground is rock however flat it lies, but for soil round their
// farms and villages. The others have the roles' grass over dirt.
const bareRock = {
  surface: natural('stone'),
  subsoil: natural('stone'),
  place_surface: natural('grass'),
  place_subsoil: natural('dirt'),
};

// The map's lengths are voxels, two to a metre.
const map = {
  countries: keyed(ids.deadvoxSiteGeneration, {
    farmland: {
      home: [96, 104],
      base: 0,
      octaves: [10, 10, 2, 0],
      push: 77,
      settled: 200,
      sizes: { [site('farm')]: 166, [site('village')]: 90 },
    },
    wooded_hills: {
      home: [154, 104],
      base: 24,
      octaves: [26, 30, 7, 1],
      push: 115,
      settled: 120,
      sizes: { [site('farm')]: 193, [site('village')]: 47 },
    },
    gullies: {
      home: [84, 200],
      base: -4,
      octaves: [8, 14, 20, 3],
      push: 190,
      settled: 50,
      sizes: { [site('farm')]: 92, [site('village')]: 8 },
    },
    crags: {
      home: [152, 192],
      base: 32,
      octaves: [26, 34, 16, 3],
      push: 230,
      settled: 60,
      sizes: { [site('farm')]: 111, [site('village')]: 9 },
      ...bareRock,
    },
    mountains: {
      home: [212, 128],
      base: 190,
      octaves: [150, 96, 24, 3],
      push: 230,
      settled: 20,
      sizes: { [site('farm')]: 40 },
      ...bareRock,
    },
  }),
  blend: 28,
  fray: 6,
  start: { country: site('farmland'), calm: 1024, fade: 6144 },
  places: keyed(ids.deadvoxSiteGeneration, {
    farm: {
      level_radius: 48,
      rank: 1,
      asks: site('dirt'),
      buildings: {
        plot_step: 28,
        max_buildings: 5,
        plans: {
          [plan('house')]: 4,
          [plan('hut')]: 3,
          [plan('barn')]: 2,
        },
      },
    },
    village: {
      level_radius: 112,
      rank: 2,
      asks: site('gravel'),
      buildings: {
        plot_step: 32,
        max_buildings: 14,
        main_road_reach: 28,
        along_road: {
          [plan('shop')]: 4,
          [plan('house')]: 4,
          [plan('hut')]: 1,
        },
        plans: {
          [plan('house')]: 5,
          [plan('hut')]: 3,
          [plan('barn')]: 2,
          [plan('shop')]: 1,
        },
      },
    },
    town: {
      level_radius: 256,
      rank: 3,
      asks: site('gravel'),
      buildings: {
        plot_step: 36,
        max_buildings: 36,
        main_road_reach: 44,
        along_road: {
          [plan('shop')]: 5,
          [plan('block')]: 4,
        },
        plans: {
          [plan('house')]: 6,
          [plan('shop')]: 2,
          [plan('hut')]: 1,
        },
      },
    },
  }),
  crossroads: { level_radius: 16, asks: site('dirt') },
  spacing: { least: 900, more: 1200, stretch: 16 },
  centre: { place: site('town'), joined_by: site('asphalt') },
  way: {
    steep: 160,
    across: 6,
    turn: 24,
    lean: 400,
    wild: 1020,
    climb: 8,
    bend_reach: 160,
    bend_length: 1700,
    bend: 12,
  },
  lone: keyed(ids.deadvoxSiteGeneration, {
    hut: {
      plan: plan('hut'),
      odds: {
        [site('farmland')]: 3,
        [site('wooded_hills')]: 5,
        [site('gullies')]: 4,
        [site('crags')]: 4,
        [site('mountains')]: 4,
      },
    },
    cottage: {
      plan: plan('house'),
      odds: {
        [site('farmland')]: 4,
        [site('wooded_hills')]: 2,
        [site('gullies')]: 1,
      },
    },
    barn: {
      plan: plan('barn'),
      odds: {
        [site('farmland')]: 4,
        [site('wooded_hills')]: 1,
      },
    },
  }),
  // Eight plots of a hundred ask for one.
  lone_density: 20,
  roads: keyed(ids.deadvoxSiteGeneration, {
    asphalt: {
      half_width: 7,
      rise: 9,
      cut: 32,
      tunnel: 500,
      surface: manufactured('concrete'),
      else: site('gravel'),
    },
    gravel: { half_width: 5, rise: 14, cut: 32, tunnel: 500, surface: natural('gravel'), else: site('dirt') },
    dirt: { half_width: 4, rise: 22, cut: 32, tunnel: 500, surface: natural('dirt') },
  }),
};

const st = (name: string) => site(name);

const leafTrees = [{ kind: st('leaf'), weight: 256 }];
const smallStones = [
  { kind: st('stone_low'), weight: 128 },
  { kind: st('stone_high'), weight: 128 },
];
const largeStones = [
  { kind: st('boulder'), weight: 128 },
  { kind: st('rock_high'), weight: 128 },
];

// Generic plant kinds (small collision radii capped <= 500 mm, toughness tunable) and per-country
// round-3 placement rules. Inactive unless `worldgen.faceted` is set.
// A large rock's threshold is an ordinary zombie's strength, which must be over it to do any harm: they
// don't break boulders (D-W534LTJ5CJ2BDDWG).
const plants = {
  kinds: keyed(ids.deadvoxSiteGeneration, {
    pine_low: { shape: 'pine_low', radius_mm: 500, height_mm: 5210, tree: true, toughness: { threshold: 6, durability: 80 } },
    pine_mid: { shape: 'pine_mid', radius_mm: 500, height_mm: 7810, tree: true, toughness: { threshold: 6, durability: 80 } },
    pine_tall: { shape: 'pine_tall', radius_mm: 470, height_mm: 10420, tree: true, toughness: { threshold: 6, durability: 120 } },
    leaf: { shape: 'leaf', radius_mm: 320, height_mm: 4710, tree: true, toughness: { threshold: 6, durability: 80 } },
    dead: { shape: 'dead', radius_mm: 500, height_mm: 6030, tree: true, toughness: { threshold: 4, durability: 50 } },
    rock_low: { shape: 'rock_low', radius_mm: 500, height_mm: 440, tree: false, toughness: { threshold: 8, durability: 100 } },
    rock_mid: { shape: 'rock_mid', radius_mm: 500, height_mm: 490, tree: false, toughness: { threshold: 8, durability: 100 } },
    rock_high: { shape: 'rock_high', radius_mm: 1500, height_mm: 1730, tree: false, toughness: { threshold: 10, durability: 160 } },
    boulder: { shape: 'boulder', radius_mm: 1500, height_mm: 1800, tree: false, toughness: { threshold: 10, durability: 180 } },
    crooked_pine: { shape: 'crooked_pine', radius_mm: 380, height_mm: 4500, tree: true, toughness: { threshold: 6, durability: 80 } },
    thin_pine: { shape: 'thin_pine', radius_mm: 480, height_mm: 6800, tree: true, toughness: { threshold: 6, durability: 80 } },
    snag: { shape: 'snag', radius_mm: 370, height_mm: 4400, tree: true, toughness: { threshold: 4, durability: 50 } },
    stone_low: { shape: 'stone_low', radius_mm: 500, height_mm: 700, tree: false, toughness: { threshold: 8, durability: 100 } },
    stone_high: { shape: 'stone_high', radius_mm: 500, height_mm: 1000, tree: false, toughness: { threshold: 8, durability: 100 } },
    block: { shape: 'block', radius_mm: 1500, height_mm: 2500, tree: false, toughness: { threshold: 10, durability: 200 } },
    tor: { shape: 'tor', radius_mm: 1500, height_mm: 4000, tree: false, toughness: { threshold: 10, durability: 240 } },
  }),
  countries: keyed(ids.deadvoxSiteGeneration, {
    crags: {
      edge: 188,
      thick: 110,
      lone: 2,
      rock: 24,
      steep: 232,
      dead: 62,
      small_trees: [
        { kind: st('pine_low'), weight: 90 },
        { kind: st('pine_mid'), weight: 166 },
      ],
      large_trees: [{ kind: st('pine_mid'), weight: 256 }],
      dead_tree: st('dead'),
      small_rocks: smallStones,
      large_rocks: [
        { kind: st('block'), weight: 150 },
        { kind: st('tor'), weight: 106 },
      ],
    },
    farmland: {
      edge: 178,
      thick: 200,
      lone: 1,
      rock: 0,
      steep: 4,
      dead: 22,
      small_trees: leafTrees,
      large_trees: leafTrees,
      dead_tree: st('dead'),
      small_rocks: smallStones,
      large_rocks: largeStones,
    },
    gullies: {
      edge: 164,
      thick: 90,
      lone: 8,
      rock: 3,
      steep: 20,
      dead: 166,
      small_trees: [
        { kind: st('pine_mid'), weight: 95 },
        { kind: st('pine_low'), weight: 161 },
      ],
      large_trees: [{ kind: st('pine_tall'), weight: 256 }],
      dead_tree: st('dead'),
      small_rocks: smallStones,
      large_rocks: largeStones,
    },
    mountains: {
      edge: 146,
      thick: 130,
      lone: 10,
      rock: 26,
      steep: 72,
      dead: 126,
      treeline: { from: 170, to: 230 },
      small_trees: [
        { kind: st('crooked_pine'), weight: 49 },
        { kind: st('thin_pine'), weight: 207 },
      ],
      large_trees: [
        { kind: st('crooked_pine'), weight: 49 },
        { kind: st('thin_pine'), weight: 207 },
      ],
      dead_tree: st('snag'),
      small_rocks: [
        { kind: st('rock_low'), weight: 85 },
        { kind: st('stone_low'), weight: 85 },
        { kind: st('stone_high'), weight: 86 },
      ],
      large_rocks: [
        { kind: st('block'), weight: 128 },
        { kind: st('rock_high'), weight: 128 },
      ],
    },
    wooded_hills: {
      edge: 112,
      thick: 235,
      lone: 6,
      rock: 1,
      steep: 12,
      dead: 31,
      small_trees: [
        { kind: st('pine_mid'), weight: 194 },
        { kind: st('pine_low'), weight: 62 },
      ],
      large_trees: [{ kind: st('pine_tall'), weight: 256 }],
      dead_tree: st('dead'),
      small_rocks: smallStones,
      large_rocks: largeStones,
    },
  }),
};

export default {
  worldgen: {
    roles: {
      surface: natural('grass'),
      subsoil: natural('dirt'),
      rock: natural('stone'),
      slab: manufactured('concrete'),
      ladder: structures('ladder'),
      window: structures('glass'),
      lamp: structures('lamp'),
      walls: [building('brick'), manufactured('concrete')],
    },
    shape: {
      overhang: 32,
      cave_skin: 8,
      subsoil_depth: 3,
      plot_margin: 8,
      storey: 8,
      foundation: 6,
      door_height: 4,
      roof_wall_rise: 2,
    },
    // The steepest natural ground that is walked up, the same for every kind of body; asked on faceted ground only.
    walk_slope_sq: walkSlope(50),
    map,
    plants,
  },
};
