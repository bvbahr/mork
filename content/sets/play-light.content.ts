// A night to play by which the game's light is judged (task/air-and-sun), without it and with it: a player starts between
// a village of dressed houses and a pine wood, at a quarter past six in the evening, and says at what distance a zombie
// was seen in time. At the game's own 8x the dusk ends 17 minutes after the server's start, and the night an hour and
// four minutes after that. The server's clock runs whether or not anyone plays.
// Zombies stand still, alone, until a player comes within the sim's 16 m of them: 26 in the wood, 18 along the village's
// walls and 3 in the fields. From each of two spots, at the wood's edge and in the village's street, one or more stand in
// open sight at about 5, 12, 24, 48 and 96 m, those within 14 m with their backs to it. Three hordes of 12 with homes some
// 140 m from the start wander through it all, so that zombies come as well. None stands within 20 m of the start.
// The places were searched for on the terrain's seed and its map: free of trunks, stones and houses. A change to either
// moves them.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import bestiary from '../packs/mork.bestiary.ts';
import house from './trial-slate-house.content.ts';

const ZOMBIE = `${ids.bestiary}:zombie_1` as const;
// The game's zombie in all but that it joins no horde. One that may does so once nobody has been near for a minute, and
// comes out of it only out of sight: a server that waits for its players would have none left where they were placed.
const LONE = 'mork.light:lone_zombie';
const { herd: _, ...lone } = bestiary.actors.zombie_1;
const START_VOXELS = { x: -1694, z: 2568 };

// Voxel columns and the heading, in degrees.
type Stood = [x: number, z: number, heading: number];
const WOOD: Stood[] = [
  [-1897, 2744, 105], [-1867, 2713, 255], [-1860, 2682, 225], [-1831, 2685, 0], [-1827, 2832, 270],
  [-1822, 2746, 165], [-1813, 2716, 90], [-1813, 2798, 225], [-1795, 2887, 285], [-1785, 2734, 330],
  [-1783, 2693, 105], [-1781, 2855, 255], [-1780, 2782, 30], [-1757, 2693, 240], [-1743, 2697, 225],
  [-1740, 2713, 330], [-1726, 2822, 120], [-1722, 2723, 30], [-1704, 2893, 255], [-1701, 2736, 60],
  [-1701, 2771, 225], [-1675, 2837, 285], [-1675, 2889, 255], [-1668, 2771, 270], [-1649, 2870, 300],
  [-1647, 2810, 225],
];
const VILLAGE: Stood[] = [
  [-1674, 2517, 180], [-1643, 2556, 180], [-1641, 2570, 165], [-1638, 2484, 300], [-1635, 2644, 240],
  [-1620, 2575, 105], [-1608, 2491, 315], [-1598, 2567, 180], [-1597, 2611, 0], [-1596, 2583, 105],
  [-1548, 2582, 300], [-1517, 2639, 60], [-1498, 2474, 270], [-1496, 2616, 30], [-1471, 2495, 75],
  [-1465, 2529, 15], [-1452, 2576, 60], [-1442, 2457, 345],
];
const FIELDS: Stood[] = [
  [-1677, 2666, 0], [-1657, 2627, 135], [-1637, 2696, 120],
];

const standing = (place: string, stood: Stood[]) =>
  stood.map(([x, z, heading_deg], n) => [`mork.light:${place}_${n}`, added({ kind: LONE, x, z, heading_deg })]);
const horde = (x_m: number, z_m: number) =>
  added({ kind: ZOMBIE, min_count: 12, max_count: 12, placement: { place: { x_m, z_m } } });

const mobs = Object.fromEntries([
  ...standing('wood', WOOD),
  ...standing('village', VILLAGE),
  ...standing('fields', FIELDS),
]);

export default change(house, {
  'actors.json': {
    kinds: { [LONE]: added(lone), [ZOMBIE]: { herd: { rest_min_s: 10, rest_max_s: 25, roam_radius_m: 115 } } },
  },
  'items.json': { spawn_kit: [`${ids.lightSources}:flashlight`, `${ids.chemicalLights}:glowstick`] },
  'server.json': {
    // Eight players, the 47 that stand and the hordes' 36.
    capacity: { actors: 96 },
    world: {
      mobs,
      herd_seeds: {
        'mork.light:beyond_the_wood': horde(-930, 1398),
        'mork.light:beyond_the_village': horde(-730, 1208),
        'mork.light:fields': horde(-986, 1262),
      },
    },
    players: { spawn_x: START_VOXELS.x, spawn_z: START_VOXELS.z },
  },
  'time.json': { day: { start_hour: 18.25 } },
});
