// The look study's stage (task/look-study, never merged): ground, slopes, a building and actors in one
// frame, on the base set's terrain seed, whose heights these viewpoints hold for. The plot's one-storey
// building spans voxels x 92 to 109, z 326 to 361; the player stands south of it on the level ground.
import { ids } from '../packs.ts';
import { keyed } from '../lib/pack.ts';
import { added, change } from '../lib/overlay.ts';
import lookWalls from '../packs/mork.look-walls.ts';
import base from './base.content.ts';

const walls = Object.entries(keyed(ids.lookWalls, lookWalls)).map(([name, block]) => [name, added(block)]);

const hold = 4000;
const torch = `${ids.chemicalLights}:look_torch`;

type Spot = [number, number, number];
const viewpoint = (name: string, eye_m: Spot, target_m: Spot) => ({ name, eye_m, target_m, hold_ms: hold });

// The study's cave: the cavern round x 154, z 125 m, whose floor lies some 20 m under the sea's level and
// 31 m under the player, seen by a camera that flies. Its only daylight comes in at the east end.
export function lookCave() {
  return change(base, {
    'time.json': { day: { start_hour: 12 } },
    'server.json': { idle_timeout_ms: 2000, players: { spawn_x: 308, spawn_z: 250 } },
    'client.json': { visit: { centre: [19, -3, 15], timeout_ms: 240_000 }, world: { actors: 0 } },
    'view.json': {
      camera: {
        travel_ms: 500,
        viewpoints: [
          viewpoint('cave', [145.4, -18.6, 121.6], [154, -19, 124]),
          viewpoint('cave-wall', [150, -18.2, 129], [156, -18.4, 118]),
        ],
      },
    },
  });
}

export function lookStudy(startHour: number) {
  return change(base, {
    'time.json': { day: { start_hour: startHour } },
    'server.json': {
      idle_timeout_ms: 2000,
      players: { spawn_x: 104, spawn_z: 379 },
      world: {
        mobs: {
          'look:zombie': added({ kind: 'mork.bestiary:zombie_1', x: 51, z: 185, heading_deg: 160 }),
        },
      },
    },
    // The study's buildings' walls, which the world holds as blocks under MORK_LOOK_WALLS (core/src/look_walls).
    'blocks.json': Object.fromEntries(walls),
    // The player's light burns as a torch would, where the study's own figure stands with one.
    'items.json': {
      kinds: { [torch]: added({ light: { shape: 'point', level: 13, colour: [255, 189, 107] } }) },
      spawn_kit: [torch],
    },
    'client.json': { visit: { centre: [6, -4, 23], timeout_ms: 240_000 }, world: { actors: 0 } },
    'view.json': {
      camera: {
        travel_ms: 500,
        viewpoints: [
          viewpoint('ground', [47.6, -6.8, 195.8], [52.6, -8, 185]),
          viewpoint('actor', [50.6, -6.9, 193.3], [52, -8, 188.6]),
          viewpoint('slope', [44, -4, 200], [70, -7.5, 178]),
          viewpoint('far', [30, 9, 209], [85, -8, 145]),
          // Where the shipped relief is seen best: over its cliffs, from 72 m on meshed coarse.
          viewpoint('wild', [28, 8, 214], [110, -34, 150]),
        ],
      },
    },
  });
}
