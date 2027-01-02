// The game's zombie (`mork.bestiary:zombie_1`, mork's own figure) standing beside the one it took the place of, drawn as
// the shambler with the body and the wind-up it had, by day on the level road stage (`places.stage`), so that both are
// met side by side at once.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import bestiary from '../packs/mork.bestiary.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const shambler = `${ids.bestiary}:shambler`;
const [X, Z] = places.stage.spawn;
const Y = places.stage.ground;

export default change(newGround, {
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
  'client.json': { visit: { centre: [Math.floor(X / 16), Math.floor(Y / 16), Math.floor(Z / 16)] } },
  'server.json': {
    world: {
      mobs: {
        // Both stand 4 m ahead of spawn, 2 m apart, turned just outside sight so they stand for inspection
        // first and then wander or chase as soon as the player steps in.
        'demo:shambler': added({
          kind: shambler,
          x: X + 2,
          z: Z,
          heading_deg: 265,
        }),
        'demo:own': added({
          kind: `${ids.bestiary}:zombie_1`,
          x: X - 2,
          z: Z,
          heading_deg: 95,
        }),
      },
    },
    players: { spawn_x: X, spawn_z: Z - 8 },
  },
  'time.json': { day: { start_hour: 12 } },
});
