// A horde of `mork.bestiary:zombie_1` standing about the spawn, every one within the sim's 16 m reach of it, so that
// whoever joins finds the whole horde hunting and is told every one (the told slice's demo and its D128 frame).
import { added } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';

export interface SpawnVoxels {
  x: number;
  z: number;
}

export interface HordeOptions {
  // Angular spread centred on +z, in degrees; omitted places the horde all around `spawn`.
  arcDeg?: number;
}

// The sim's reach is held a chunk (8 m) at a time about the chunk a player stands in, and a mob is stepped only
// while every chunk about its own is held: so at the 16 m reach, a mob is stepped for sure only within the chunks
// next to the player's. The spawn, in voxels of half a metre, is therefore at a chunk's middle, on open ground of the
// base terrain where a zombie stands, anywhere within 11 m, in the spawn's chunk or the one above it (the ground
// about the base spawn falls away 16 m within 14 m of it).
export const SPAWN_VOXELS: SpawnVoxels = { x: -200, z: 168 };
// From the spawn: 3 m off, clear of the first player to join, out to 11 m, within the chunks next to the spawn's.
const NEAREST_VOXELS = 6;
const FARTHEST_VOXELS = 22;
// The turn from one zombie to the next, which no count of them lines up, so the horde is spread evenly over the ring.
const GOLDEN_ANGLE = Math.PI * (3 - Math.sqrt(5));
const GOLDEN_RATIO = (Math.sqrt(5) - 1) / 2;

const server = base['server.json'];

// For a bench of a told horde at arm's length, whose zombies keep their first pause until the player has come. The
// server runs before the player joins, about 135 ticks on the reference machine, whose client takes 4 s to start, and
// with the shipped pauses of 2.5 to 5.5 s many of them had wandered off and turned away by then, and never saw the
// player.
export const WAITING_ACTORS = {
  kinds: { [`${ids.bestiary}:zombie_1` as const]: { wander: { pause_min_s: 30, pause_max_s: 60 } } },
};

/** A zombie of a horde: its voxel column and the way it faces. */
export interface Stood {
  x: number;
  z: number;
  heading_deg: number;
}

/** The mobs of `world.mobs`: a zombie at each of `places`. */
export function zombies(places: Stood[]) {
  return Object.fromEntries(
    places.map((place, n) => [
      `demo:horde_${String(n + 1).padStart(2, '0')}`,
      added({ kind: `${ids.bestiary}:zombie_1`, ...place }),
    ]),
  );
}

/** The heading, in whole degrees, of a mob `[dx, dz]` from what it faces. */
export function facing([dx, dz]: readonly [number, number]) {
  // `+ 0` makes a rounded -0 the 0 JSON can hold.
  return Math.round((Math.atan2(-dx, -dz) * 180) / Math.PI) + 0;
}

// Zombie `n` of `count`, spread evenly over the ring (or forward arc) about `spawn`, facing the spawn.
function zombie(n: number, count: number, spawn: SpawnVoxels, arcDeg?: number): Stood {
  const radius = NEAREST_VOXELS + (FARTHEST_VOXELS - NEAREST_VOXELS) * Math.sqrt((n + 0.5) / count);
  const turn =
    arcDeg === undefined
      ? n * GOLDEN_ANGLE
      : (((((n + 0.5) * GOLDEN_RATIO) % 1) - 0.5) * arcDeg * Math.PI) / 180;
  const [dx, dz] = [Math.round(radius * Math.sin(turn)), Math.round(radius * Math.cos(turn))];
  return { x: spawn.x + dx, z: spawn.z + dz, heading_deg: facing([dx, dz]) };
}

/** The server's file for a horde of `count` about `spawn`: its mobs, a slot for each beside every seat, and the spawn. */
export function hordeServer(count: number, spawn: SpawnVoxels = SPAWN_VOXELS, options?: HordeOptions) {
  return {
    capacity: { actors: server.capacity.players + count },
    world: { mobs: zombies(Array.from({ length: count }, (_, n) => zombie(n, count, spawn, options?.arcDeg))) },
    players: { spawn_x: spawn.x, spawn_z: spawn.z },
  };
}
