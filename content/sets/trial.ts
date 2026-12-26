// What the trial sets share (trial-actors, trial-view-<m>): the base set, held on one measured viewpoint. A trial
// raises one dimension rung by rung and reads the frame over a steady window at that viewpoint (view.json's
// `measure`): it opens once the view distance is whole and meshed and the warm-up has passed, and closes after the
// window and the least frames, whichever is later, or at the longest, short. The viewpoint's hold is within the
// warm-up, so its shot is drawn before the window opens.
import { added, change, type Changes } from '../lib/overlay.ts';
import { viewDistance } from '../lib/view_distance.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';
import { hordeServer, SPAWN_VOXELS, type SpawnVoxels } from './horde.ts';

// The ground at the horde's spawn, in metres: the terrain's height there is -5.5 to 2.5 m within the ring (worldgen).
const GROUND_M = -2;

const measure = { warmup_ms: 3000, window_ms: 20000, least_frames: 1200, longest_ms: 60000 };

interface Viewpoint {
  name: string;
  eye_m: number[];
  target_m: number[];
}

// `source` (the base set by default) with `changes` laid over it, held on the one measured viewpoint `viewpoint`.
export function trialSet(viewpoint: Viewpoint, changes: Changes<typeof base> = {}, source: typeof base = base) {
  // Not written inline: the base's viewpoints have no `measure`, which a literal's excess check would refuse.
  const measured = { ...viewpoint, hold_ms: 1500, measure };
  return change(change(source, { 'view.json': { camera: { viewpoints: [measured] } } }), changes);
}

// The actors trial: the crowd stands on its grid from the visit's centre chunk's corner, all of one kind, the
// horde's mob, framed from above one corner. The count is the rung's, given to `harness run crowd`;
// the set's is the one a run without a count draws, whose grid of 2.6 m (capi/src/crowd.rs) the
// viewpoint frames whole.
export const actors = trialSet({ name: 'crowd', eye_m: [-14, 40, -14], target_m: [21, 9, 21] }, {
  'client.json': { world: { actors: 256, actor_kind: 'mork.bestiary:bogling' } },
});

// The horde milestone's D128 and D256 workloads, drawn through the crowd (`harness run crowd-d128` and the like): the
// crowd's zombies (the owner's call: zombie-only), one crowd doll of the player's kind, and the bench's own doll, 128
// and 256 drawn in all. In the far framing the crowd stands on its grid as the actors trial's does and is framed
// whole from above one corner, the viewpoint following the grid's side, 2.6 m an actor (capi/src/crowd.rs).
const zombieKind = `${ids.bestiary}:zombie_1`;
const dollKind = `${ids.body}:player`;

// The near framing, around the player: the crowd stands in bands of distance about the visit's centre chunk's
// corner, most of it in front (toward +z, `world.crowd_bands`), and the camera stands there at a player's eyes, as a
// horde closing in on a player is seen. The shares, nearest first: half of the crowd has reached the player, under the
// first distance its levels change at, a fifth is still past the last, and the rest is between.
type Corner = { x: number; y: number; z: number };
const CORNER_M: Corner = { x: 0, y: 8, z: 0 };
const EYE_M = 1.6;
const NEAR_PERCENT = [50, 30, 20];

function nearViewpoint(corner: Corner): Viewpoint {
  return {
    name: 'crowd',
    eye_m: [corner.x, corner.y + EYE_M, corner.z],
    target_m: [corner.x, corner.y + 1, corner.z + 20],
  };
}

// A corner over a building whose roof is the crowd's plane, half a metre under it, where the near framing's own stands
// tens of metres over a valley: the bench's player stands on the roof among the horde, so that the beam it carries,
// level along +z from its eyes, crosses the nearest band (`harness run crowd-d256-night-near-lit`). About as much of
// the far bands is behind terrain as from CORNER_M. A corner is a chunk's, 8 m.
const LEVEL_CORNER_M: Corner = { x: -336, y: 24, z: -208 };
// The bench's player, the second to join, a metre behind the camera so that its doll does not fill the view, and the
// other doll 4 m beside it as in the other night runs; in voxels, two a metre.
const LEVEL_SPAWN = {
  spawn_x: LEVEL_CORNER_M.x * 2 - 8,
  spawn_z: LEVEL_CORNER_M.z * 2 - 2,
};

// The workload's viewpoint over a grid of `columns` actors a row.
function framing(columns: number): Viewpoint {
  const middle = (columns * 2.6) / 2;
  return {
    name: 'crowd',
    eye_m: [middle - 35, 40, middle - 35],
    target_m: [middle, 9, middle],
  };
}

// By night the world starts at midnight and the crowd's doll is a second player instead, which joins the bench first
// and carries the spawn kit's glowstick in view, beside the bench's own flashlight (the run's `--hand 1`): the two dolls
// stand among the crowd, 4 m apart, so the drawn counts are the day's.
export function workload(zombies: number, columns: number, night: boolean, near = false, corner = CORNER_M) {
  const counts = {
    [zombieKind]: added(zombies),
    ...(night ? {} : { [dollKind]: added(1) }),
  };
  const actors = zombies + (night ? 0 : 1);
  return trialSet(near ? nearViewpoint(corner) : framing(columns), {
    'client.json': {
      ...(near ? { visit: { centre: [corner.x / 8, corner.y / 8, corner.z / 8] } } : {}),
      world: { actors, actor_counts: counts, ...(near ? { crowd_bands: { percent: NEAR_PERCENT } } : {}) },
    },
    ...(night
      ? {
          'time.json': { day: { start_hour: 0 } },
          'server.json': { players: { spawn_x: 24, spawn_z: 24, spawn_spacing_voxels: 8 } },
        }
      : { 'time.json': { day: { start_hour: 12 } } }),
  });
}

// The near framing by night where the beam falls on the horde (LEVEL_CORNER_M).
export function lit(zombies: number, columns: number) {
  return change(workload(zombies, columns, true, true, LEVEL_CORNER_M), { 'server.json': { players: LEVEL_SPAWN } });
}

// `lit` with the horde on uneven ground, since beams walked over it are what a night's horde is met on: over the
// roof's plane, out to past the farthest band, squares of 2 m stand a step of 0.5 m up or not. The ground is flat about
// the bench's own player, so that its eyes and beam are where `lit` has them.
export function litRough(zombies: number, columns: number) {
  const [x, z] = [LEVEL_CORNER_M.x * 2, LEVEL_CORNER_M.z * 2];
  const stepped = {
    x,
    z,
    reach: 112,
    floor: LEVEL_CORNER_M.y * 2 - 1,
    tile: 4,
    flat_x: x,
    flat_z: z - 2,
    flat_reach: 3,
  };
  // Not written inline: the base's worldgen has no `stepped`, which a literal's excess check would refuse.
  const changes = { 'worldgen.json': { stepped: added(stepped) } };
  return change(lit(zombies, columns), changes);
}

interface ToldOptions {
  source?: typeof base;
  spawn?: SpawnVoxels;
  groundM?: number;
  centreAtEye?: boolean;
}

// A daytime horde told by the server (`harness run crowd-d128-told`, `harness run frame-unsynced trial-new-ground-d256`):
// the zombies of a horde (horde.ts) standing about `spawn`, hunting the players who join there, so the horde and the
// joined players are what the server tells and the client draws; the client's crowd is none. The camera stands 52 m
// off, past the 35 m where the far level starts, as the crowd's does (every actor at level 2), and looks down at where
// the horde closes on the players.
export function told(
  zombies: number,
  { source = base, spawn = SPAWN_VOXELS, groundM = GROUND_M, centreAtEye = false }: ToldOptions = {},
) {
  const [x, z] = [spawn.x / 2, spawn.z / 2];
  const eye_m = [x - 30, groundM + 30, z - 30];
  const visit = centreAtEye ? { 'client.json': { visit: { centre: eye_m.map((m) => Math.floor(m / 8)) } } } : {};
  return trialSet(
    { name: 'horde', eye_m, target_m: [x, groundM, z] },
    {
      ...visit,
      'server.json': hordeServer(zombies, spawn),
      'time.json': { day: { start_hour: 12 } },
    },
    source,
  );
}

// The view trial's frame of a view statement: no crowd, so the frame is the terrain's, on a viewpoint that stands
// over the visit's centre and looks along the horizon.
export function horizon({ server, client }: ReturnType<typeof viewDistance>) {
  return trialSet({ name: 'horizon', eye_m: [8, 30, 8], target_m: [8 + 200, 22, 8] }, {
    'server.json': { world: { view_distance: server } },
    'client.json': { world: { actors: 0, view_distance: client } },
  });
}

// The view trial's rung of `metres` on the ground: the client sees that far and the server lets it, 48 m up and
// down unless `verticalM` says otherwise (D-CBCY4M2MH23FPM7A's, stated here so that the base set's view distance
// moves no rung), the coarse rings from `coarseShares` of the distance (the base set's before its default moved)
// and the fog from 5/8 of it, the base set's.
export function view(
  metres: number,
  { verticalM = 48, coarseShares = [3 / 8, 3 / 4] as [number, number] } = {},
) {
  return horizon(
    viewDistance({ horizontal_m: metres, vertical_m: verticalM, coarse: coarseShares, fog_start: 5 / 8 }),
  );
}
