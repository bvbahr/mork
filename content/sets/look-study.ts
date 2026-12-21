// The look study's stage (task/look-study, never merged): ground, slopes, a building and actors in one
// frame, on the base set's terrain seed, whose heights these viewpoints hold for. The plot's one-storey
// building spans voxels x 92 to 109, z 326 to 361; the player stands south of it on the level ground.
import { ids } from '../packs.ts';
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

const hold = 4000;
const torch = `${ids.chemicalLights}:look_torch`;

export function lookStudy(startHour: number) {
  return change(base, {
    'time.json': { day: { start_hour: startHour } },
    'server.json': {
      idle_timeout_ms: 2000,
      players: { spawn_x: 104, spawn_z: 379 },
      world: {
        mobs: {
          'look:zombie': added({ kind: 'mork.bestiary:zombie_1', x: 51.4, z: 185.6, heading_deg: 160 }),
        },
      },
    },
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
          { name: 'ground', eye_m: [57, -5.2, 200], target_m: [50.5, -8.4, 180], hold_ms: hold },
          { name: 'actor', eye_m: [50.6, -6.9, 193.3], target_m: [52, -8, 188.6], hold_ms: hold },
          { name: 'slope', eye_m: [44, -4, 200], target_m: [70, -7.5, 178], hold_ms: hold },
          { name: 'far', eye_m: [30, 9, 209], target_m: [85, -8, 145], hold_ms: hold },
          // Where the shipped relief is seen best: over its cliffs, from 72 m on meshed coarse.
          { name: 'wild', eye_m: [28, 8, 214], target_m: [110, -34, 150], hold_ms: hold },
        ],
      },
    },
  });
}
