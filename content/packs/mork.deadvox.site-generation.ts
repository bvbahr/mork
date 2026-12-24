import { ids } from '../packs.ts';
import { keyed } from '../lib/pack.ts';

const natural = (name: string) => `${ids.naturalWorld}:${name}`;
const building = (name: string) => `${ids.buildingBlocks}:${name}`;
const manufactured = (name: string) => `${ids.manufacturedBlocks}:${name}`;
const structures = (name: string) => `${ids.structures}:${name}`;
const site = (name: string) => `${ids.deadvoxSiteGeneration}:${name}`;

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
    farm: { level_radius: 48, rank: 1, asks: site('dirt') },
    village: { level_radius: 112, rank: 2, asks: site('gravel') },
    town: { level_radius: 256, rank: 3, asks: site('gravel') },
  }),
  crossroads: { level_radius: 16, asks: site('dirt') },
  spacing: { least: 900, more: 1000, stretch: 12 },
  centre: { place: site('town'), joined_by: site('asphalt') },
  way: { steep: 160, across: 6, turn: 24, lean: 400, wild: 1020, climb: 8 },
  lone: keyed(ids.deadvoxSiteGeneration, {
    shed: {
      sides: [6, 8],
      odds: {
        [site('farmland')]: 3,
        [site('wooded_hills')]: 3,
        [site('gullies')]: 2,
        [site('crags')]: 1,
        [site('mountains')]: 1,
      },
    },
    cattle_shack: { sides: [10, 16], odds: { [site('farmland')]: 5, [site('wooded_hills')]: 1 } },
    hay_store: { sides: [12, 20], odds: { [site('farmland')]: 3 } },
    hut: {
      sides: [10, 12],
      odds: {
        [site('farmland')]: 1,
        [site('wooded_hills')]: 5,
        [site('gullies')]: 4,
        [site('crags')]: 4,
        [site('mountains')]: 4,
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
      surface: site('road_asphalt'),
      else: site('gravel'),
    },
    gravel: { half_width: 5, rise: 14, cut: 32, tunnel: 500, surface: site('road_gravel'), else: site('dirt') },
    dirt: { half_width: 4, rise: 22, cut: 32, tunnel: 500, surface: site('road_dirt') },
  }),
};

// The map walk's treads (task/map-walk): content's own blocks for roads, concrete, stone and dirt, cannot be told
// from what stands and lies beside them in the look's colours. The client knows these three by their colours.
const block = (colour: number[]) => ({ opaque: true, emission: 0, solid: true, shape: 'cube', colour });
const blocks = {
  road_asphalt: block([58, 58, 62]),
  road_gravel: block([184, 172, 148]),
  road_dirt: block([156, 104, 62]),
};

export default {
  blocks,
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
    map,
  },
};
