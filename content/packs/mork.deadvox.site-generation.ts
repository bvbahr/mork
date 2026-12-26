import { ids } from '../packs.ts';
import { keyed } from '../lib/pack.ts';

const natural = (name: string) => `${ids.naturalWorld}:${name}`;
const building = (name: string) => `${ids.buildingBlocks}:${name}`;
const manufactured = (name: string) => `${ids.manufacturedBlocks}:${name}`;
const structures = (name: string) => `${ids.structures}:${name}`;
const site = (name: string) => `${ids.deadvoxSiteGeneration}:${name}`;
const plan = (name: string) => `mork.deadvox:${name}`;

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
      sizes: { [site('farm')]: 145, [site('village')]: 35 },
    },
    gullies: {
      home: [84, 200],
      base: -4,
      octaves: [8, 14, 20, 3],
      push: 190,
      settled: 50,
      sizes: { [site('farm')]: 69, [site('village')]: 6 },
    },
    crags: {
      home: [152, 192],
      base: 32,
      octaves: [26, 34, 16, 3],
      push: 230,
      settled: 60,
      sizes: { [site('farm')]: 83, [site('village')]: 7 },
    },
    mountains: {
      home: [212, 128],
      base: 190,
      octaves: [150, 96, 24, 3],
      push: 230,
      settled: 20,
      sizes: { [site('farm')]: 30 },
    },
  }),
  blend: 28,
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
  spacing: { least: 900, more: 1000, stretch: 12 },
  centre: { place: site('town'), joined_by: site('asphalt') },
  way: { steep: 160, across: 6, turn: 24, lean: 400, wild: 1020, climb: 8 },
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
    gravel: { half_width: 5, rise: 14, cut: 32, tunnel: 500, surface: natural('stone'), else: site('dirt') },
    dirt: { half_width: 4, rise: 22, cut: 32, tunnel: 500, surface: natural('dirt') },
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
      soil_angle: 50,
      rock_angle: 50,
      plot_margin: 8,
      storey: 8,
      foundation: 6,
      door_height: 4,
      roof_wall_rise: 2,
    },
    map,
  },
};
