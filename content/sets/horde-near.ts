// A horde of `mork.bestiary:zombie_1` the server tells, standing about the camera as the client's own crowd does in the
// near framing (trial.ts): the same bands of distance, the same share of each in front. The zombies walk about where
// they stand and hunt nobody, so that the framing holds for as long as it is measured.
import type { Changes } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';
import { facing, type SpawnVoxels, zombies } from './horde.ts';

// Metres a band is left short at each end, so that no walk takes a zombie into the next: CROWD_WALK_REACH_M
// (core/src/content/crowd.rs), which holds the walk below, a quarter of a metre along each axis to the voxel's middle a
// zombie starts at, and what the eye's height adds to a distance.
const WALK_REACH_M = 2.5;
const WANDER_RADIUS_M = 2;
// The turn from one zombie to the next within its band's arc, framed_at's (capi/src/crowd.rs).
const BEARING_STEP = 0.618034;
const VOXELS_PER_M = 2;

const { world } = base['client.json'];

// The metres the bands run between, as the core draws them up (CrowdBandsContent::framing): from the nearest, over the
// distances the levels and the far pose change at, to past the last.
function edges() {
  const { nearest_m, depth_m } = world.crowd_bands;
  const changes = world.actor_lod.map(({ from_m }) => from_m);
  if (world.actor_pose.every > 1) {
    changes.push(world.actor_pose.far_from_m);
  }
  const inner = [...new Set(changes)].sort((a, b) => a - b);
  return [nearest_m, ...inner, Math.max(0, ...inner) + depth_m];
}

// Where the crowd's framing stands `count` actors in bands of `percent`, in metres from the camera along x and z, nearest
// band first and those in front, toward +z, first within it: framed_at's places, which
// capi/src/crowd/tests.rs#the_told_horde_stands_where_the_framed_crowd_does holds these to.
function places(count: number, percent: number[]) {
  const { front_percent, front_degrees } = world.crowd_bands;
  const bounds = edges();
  let [share, before] = [0, 0];
  return percent.flatMap((part, band) => {
    share += part;
    const upto = Math.floor((count * share) / 100);
    const [from, to] = [bounds[band], bounds[band + 1]];
    if (from === undefined || to === undefined) {
      throw new Error(`the crowd's shares ${percent} are not one for each band between ${bounds} m`);
    }
    const [near, far] = [from + WALK_REACH_M, to - WALK_REACH_M];
    const inBand = upto - before;
    before = upto;
    const inFront = Math.floor((inBand * front_percent) / 100);
    const arc = (of: number, middle: number, width: number) =>
      Array.from({ length: of }, (_, at): [number, number] => {
        const radius = Math.sqrt(near ** 2 + (far ** 2 - near ** 2) * ((at + 0.5) / of));
        const bearing = middle + width * ((((at + 0.5) * BEARING_STEP) % 1) - 0.5);
        return [radius * Math.sin(bearing), radius * Math.cos(bearing)];
      });
    return [...arc(inFront, 0, (front_degrees * Math.PI) / 180), ...arc(inBand - inFront, Math.PI, Math.PI)];
  });
}

/** The mobs of a horde of `count` framed in bands of `percent` about the corner of the voxel `about`, facing it. */
export function framedZombies(count: number, percent: number[], about: SpawnVoxels) {
  return zombies(
    places(count, percent).map((place) => {
      const [x, z] = place.map((metres) => Math.floor(metres * VOXELS_PER_M)) as [number, number];
      return { x: about.x + x, z: about.z + z, heading_deg: facing(place) };
    }),
  );
}

// The zombie of such a horde: the kind it is in play, whose hunt an overlay cannot take away, with a sight and a hearing
// that reach no player. It is nearly always on its way, its pause the shortest it can come to rest in at the server's
// rate.
export const WALKS_ABOUT: Changes<typeof base> = {
  'actors.json': {
    kinds: {
      [`${ids.bestiary}:zombie_1` as const]: {
        sight: { range_m: 0.1 },
        hearing: { range_scale: 0.01 },
        wander: { pause_min_s: 0.1, pause_max_s: 0.1, radius_m: WANDER_RADIUS_M },
      },
    },
  },
};
