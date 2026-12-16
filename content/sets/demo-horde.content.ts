// The horde to watch (the told slice's tracer): the base set with a horde of `mork.bestiary:zombie_1` standing about
// the spawn, every one within the sim's 16 m reach of it, so that whoever joins finds the whole horde hunting and is
// told every one: more than the 31 others a client was told before the told wire. By day, so that the horde is seen
// whole and what is judged is the wire, not the dark: a fresh world starts in the morning, with more than an hour of
// daylight at the day's 8×. The base game places no mobs.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';

const HORDE = 48;
// The sim's reach is held a chunk (8 m) at a time about the chunk a player stands in, and a mob is stepped only
// while every chunk about its own is held: so at the 16 m reach, a mob is stepped for sure only within the chunks
// next to the player's. The spawn, in voxels of half a metre, is therefore at a chunk's middle, on open ground of the
// base terrain where a zombie stands, anywhere within 11 m, in the spawn's chunk or the one above it (the ground
// about the base spawn falls away 16 m within 14 m of it).
const [spawnX, spawnZ] = [-200, 168];
// From the spawn: 3 m off, clear of the first player to join, out to 11 m, within the chunks next to the spawn's.
const NEAREST_VOXELS = 6;
const FARTHEST_VOXELS = 22;
// The turn from one zombie to the next, which no count of them lines up, so the horde is spread evenly over the ring.
const GOLDEN_ANGLE = Math.PI * (3 - Math.sqrt(5));

const server = base['server.json'];

// Zombie `n` of the horde, on a spiral evenly over the ring, facing the spawn.
function zombie(n: number) {
  const radius = NEAREST_VOXELS + (FARTHEST_VOXELS - NEAREST_VOXELS) * Math.sqrt((n + 0.5) / HORDE);
  const turn = n * GOLDEN_ANGLE;
  const [dx, dz] = [Math.round(radius * Math.sin(turn)), Math.round(radius * Math.cos(turn))];
  const heading_deg = Math.round((Math.atan2(-dx, -dz) * 180) / Math.PI);
  return added({ kind: `${ids.bestiary}:zombie_1`, x: spawnX + dx, z: spawnZ + dz, heading_deg });
}

const mobs = Object.fromEntries(
  Array.from({ length: HORDE }, (_, n) => [`demo:horde_${String(n + 1).padStart(2, '0')}`, zombie(n)]),
);
// A slot for every zombie and every seat.
const actors = server.capacity.players + HORDE;

export default change(base, {
  'server.json': { capacity: { actors }, world: { mobs }, players: { spawn_x: spawnX, spawn_z: spawnZ } },
  // The client draws every actor the server can tell it of, its own among them; the base client draws 16.
  'client.json': { world: { remote_actors: actors } },
  'time.json': { day: { start_hour: 9 } },
});
