// The game's zombie (`mork.bestiary:zombie_1`, mork's own figure) standing beside the one it took the place of, drawn as
// the shambler with the body and the wind-up it had, by day on the flat roof stage (`walkers.content.ts`: voxels
// x 36..67, z -204..-177 on the base terrain seed), so that both are met side by side at once.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import bestiary from '../packs/mork.bestiary.ts';
import base from './base.content.ts';

const shambler = `${ids.bestiary}:shambler`;

export default change(base, {
  'actors.json': {
    kinds: {
      [shambler]: added(
        change(bestiary.actors.zombie_1, {
          model: 'skelly.bestiary/shambler',
          // It stands upright, and its strike hits 0.45 s into its clip.
          habitus: { height: 1.8, eye_height: 1.6 },
          bash: { windup_s: 0.45 },
        }),
      ),
    },
  },
  'server.json': {
    world: {
      mobs: {
        // Both stand 8 m ahead of spawn, 4 m apart, turned just outside sight so they stand for inspection
        // first and then wander or chase as soon as the player steps in.
        'demo:shambler': added({
          kind: shambler,
          x: 52,
          z: -190,
          heading_deg: 265,
        }),
        'demo:own': added({
          kind: `${ids.bestiary}:zombie_1`,
          x: 48,
          z: -190,
          heading_deg: 95,
        }),
      },
    },
    players: { spawn_x: 50, spawn_z: -198 },
  },
  'time.json': { day: { start_hour: 12 } },
});
