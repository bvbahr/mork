// mork's own zombie figure (`mork.figures/zombie_1`) standing beside `zombie_1` (the shambler) by day on
// the flat roof stage (`walkers.content.ts`: voxels x 36..67, z -204..-177 on the base terrain seed), so
// both are met side by side at once while the base set keeps `zombie_1` on the shambler until the owner
// judges the finished figure.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import bestiary from '../packs/mork.bestiary.ts';
import base from './base.content.ts';

const zombieOwn = `${ids.bestiary}:zombie_own`;

export default change(base, {
  'actors.json': {
    kinds: {
      [zombieOwn]: added(
        change(bestiary.actors.zombie_1, {
          model: 'mork.figures/zombie_1',
          // Stoop body and eyes; strike hits 0.40 s into its clip, matching windup_s.
          habitus: { height: 1.48, eye_height: 1.34 },
          bash: { windup_s: 0.4 },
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
          kind: `${ids.bestiary}:zombie_1`,
          x: 52,
          z: -190,
          heading_deg: 265,
        }),
        'demo:own': added({
          kind: zombieOwn,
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
