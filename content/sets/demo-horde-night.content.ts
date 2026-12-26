// A horde night for two players: demo-hordes' laid ground with the start at its middle, begun at nightfall. Game time
// runs at the wall's pace, so a server started in the afternoon still has its night when the players sit down to it.
// Four hordes of 60 have their homes 75 m off, one on each side, so what comes at the players may come from anywhere.
// Their trips, up to 115 m from home, can cross the start and stay, with those who trail behind, on the laid ground.
// They rest only 10 to 25 s, so that something is always on its way. A player who walks a round past the homes has a
// zombie within 20 m after half a minute to three and a half, on a server just started as on one hours old. One who
// goes to a single home may find it empty, since none comes out near a player and all wander, and one who stands and
// waits may see none for ten minutes. All four at once are 240 zombies, which the set's 256 slots hold beside eight
// players. The scattered hordes stay beyond them on the land, one fewer than there, so that all fit the 2,048 a world
// holds.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import hordes from './demo-hordes.content.ts';

const ZOMBIE = `${ids.bestiary}:zombie_1`;
const HOME_M = 75;
const COUNT = { min_count: 60, max_count: 60 };

const { stepped } = hordes['worldgen.json'] as unknown as { stepped: { x: number; z: number } };
const START_M = { x: stepped.x / 2, z: stepped.z / 2 };

function home(dx: number, dz: number) {
  return { place: { x_m: START_M.x + dx * HOME_M, z_m: START_M.z + dz * HOME_M } };
}

function horde(dx: number, dz: number) {
  return added({ kind: ZOMBIE, ...COUNT, placement: home(dx, dz) });
}

// Not written inline: the base's worldgen has no `stepped`, which a literal's excess check would refuse.
const worldgen = { 'worldgen.json': { stepped: { flat_x: stepped.x + 14, flat_z: stepped.z } } };

export default change(hordes, {
  ...worldgen,
  'actors.json': {
    kinds: { [ZOMBIE]: { herd: { rest_min_s: 10.0, rest_max_s: 25.0, roam_radius_m: 115.0 } } },
  },
  'server.json': {
    world: {
      herd_seeds: {
        'demo:first': { ...COUNT, placement: home(0, 1) },
        'demo:east': horde(1, 0),
        'demo:north': horde(0, -1),
        'demo:west': horde(-1, 0),
        'demo:scattered': { placement: { area: { count: 18 } } },
      },
    },
    players: { spawn_x: stepped.x, spawn_z: stepped.z },
  },
  'time.json': { game_time_factor: 1, day: { start_hour: 20.5 } },
});
