// What the trial sets share (trial-actors, trial-view-<m>): the new ground, held on one measured viewpoint. A trial
// raises one dimension rung by rung and reads the frame over a steady window at that viewpoint (view.json's
// `measure`): it opens once the view distance is whole and meshed and the warm-up has passed, and closes after the
// window and the least frames, whichever is later, or at the longest, short. The viewpoint's hold is within the
// warm-up, so its shot is drawn before the window opens.
import { added, change, type Changes } from '../lib/overlay.ts';
import { viewDistance } from '../lib/view_distance.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';
import { framedZombies, WALKS_ABOUT } from './horde-near.ts';
import { hordeServer, SPAWN_VOXELS, type SpawnVoxels } from './horde.ts';
import newGround, { NEW_GROUND_M, NEW_GROUND_SPAWN_VOXELS } from './new-ground.ts';
import places from './places.ts';

// The top of the open field's ground (places.ts), in metres, level within a voxel: where the crowds and hordes are.
const FIELD_M = (places.field.ground + 1) / 2;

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

// The near framing, around the player: the crowd stands in bands of distance about the visit's centre chunk's
// corner, most of it in front (toward +z, `world.crowd_bands`), and the camera stands there at a player's eyes, as a
// horde closing in on a player is seen. The shares, nearest first: half of the crowd has reached the player, under the
// first distance its levels change at, a fifth is still past the last, and the rest is between.
type Corner = { x: number; y: number; z: number };
// The chunk corner at the open field's middle. A crowd of the client's own stands on the plane at this height,
// 3.5 m over the field: a chunk's corner under it would bury the crowd.
const CORNER_M: Corner = { x: -344, y: 8, z: 392 };
const EYE_M = 1.6;
const NEAR_PERCENT = [50, 30, 20];

function nearViewpoint(corner: Corner): Viewpoint {
  return {
    name: 'crowd',
    eye_m: [corner.x, corner.y + EYE_M, corner.z],
    target_m: [corner.x, corner.y + 1, corner.z + 20],
  };
}

// The chunk of 8 m that holds `corner`, the visit's centre.
const centreOf = ({ x, y, z }: Corner) => [x, y, z].map((metres) => Math.floor(metres / 8));

// Where the players join by the chunk corner `corner`: at it, or `voxels` from it.
function playersAt({ x, z }: Corner, voxels = { x: 0, z: 0 }) {
  return { spawn_x: x * 2 + voxels.x, spawn_z: z * 2 + voxels.z };
}

// The actors trial: the crowd stands on its grid from the visit's centre chunk's corner, all of one kind, the
// horde's mob, framed from above one corner. The count is the rung's, given to `harness run crowd`;
// the set's is the one a run without a count draws, whose grid of 2.6 m (capi/src/crowd.rs) the
// viewpoint frames whole.
export const actors = trialSet(
  { name: 'crowd', eye_m: [CORNER_M.x - 14, 40, CORNER_M.z - 14], target_m: [CORNER_M.x + 21, 9, CORNER_M.z + 21] },
  {
    'client.json': { visit: { centre: centreOf(CORNER_M) }, world: { actors: 256, actor_kind: 'mork.bestiary:bogling' } },
    'server.json': { players: playersAt(CORNER_M) },
  },
  newGround,
);

// The horde milestone's D128 and D256 workloads, drawn through the crowd (`harness run crowd-d128` and the like): the
// crowd's zombies (the owner's call: zombie-only), one crowd doll of the player's kind, and the bench's own doll, 128
// and 256 drawn in all. In the far framing the crowd stands on its grid as the actors trial's does and is framed
// whole from above one corner, the viewpoint following the grid's side, 2.6 m an actor (capi/src/crowd.rs).
const zombieKind = `${ids.bestiary}:zombie_1`;
const dollKind = `${ids.body}:player`;

// The workload's viewpoint over a grid of `columns` actors a row.
function framing(columns: number): Viewpoint {
  const middle = (columns * 2.6) / 2;
  return {
    name: 'crowd',
    eye_m: [CORNER_M.x + middle - 35, 40, CORNER_M.z + middle - 35],
    target_m: [CORNER_M.x + middle, 9, CORNER_M.z + middle],
  };
}

// By night the world starts at midnight and the crowd's doll is a second player instead, which joins the bench first
// and carries the spawn kit's glowstick beside the bench's own flashlight (the run's `--hand 1`): the two dolls stand
// 4 m apart, so the drawn counts are the day's. The far framing looks down on them; in the near one they stand on the
// field, 3.5 m under the crowd's plane.
export function workload(zombies: number, columns: number, night: boolean, near = false) {
  const counts = {
    [zombieKind]: added(zombies),
    ...(night ? {} : { [dollKind]: added(1) }),
  };
  const actors = zombies + (night ? 0 : 1);
  return trialSet(
    near ? nearViewpoint(CORNER_M) : framing(columns),
    {
      'client.json': {
        visit: { centre: centreOf(CORNER_M) },
        world: { actors, actor_counts: counts, ...(near ? { crowd_bands: { percent: NEAR_PERCENT } } : {}) },
      },
      ...(night
        ? {
            'time.json': { day: { start_hour: 0 } },
            'server.json': { players: { ...playersAt(CORNER_M, { x: 24, z: 24 }), spawn_spacing_voxels: 8 } },
          }
        : { 'time.json': { day: { start_hour: 12 } }, 'server.json': { players: playersAt(CORNER_M) } }),
    },
    newGround,
  );
}

// The near framing by night where the beam falls on the horde. The bench's player stands a metre behind the camera, so
// that its doll does not fill the view, and the other one 4 m beside it as in the other night runs, where the 3.5 m its
// glowstick's light reaches end off the picture.
export function lit(zombies: number, columns: number) {
  const players = { ...playersAt(CORNER_M, { x: -8, z: -2 }), spawn_spacing_voxels: 8 };
  return change(workload(zombies, columns, true, true), { 'server.json': { players } });
}

// Where the told players join before the camera, in voxels from the corner: 3 m ahead and a metre either side of the
// middle, so that by night both the lights they carry are in view, the 3.5 m that the glowstick's reaches among them,
// and neither doll covers the horde. The bench's own, the second to join, stands at x 2.
const TOLD_JOINS = { x: -2, z: 6, spacing: 4 };

// The corner at the field's own height, where the server's zombies and players stand.
const TOLD_CORNER_M: Corner = { ...CORNER_M, y: FIELD_M };

// The D256 workload in the near framing told by the server (`harness run crowd-d256-told-near` and
// `crowd-d256-told-night-near-lit`): the zombies stand in the bands the client's own crowd stands in, on the field and
// before a camera at a player's eyes, and walk about without leaving them (horde-near.ts). With the two players they are
// what the server tells and the client draws; the client's crowd is none.
export function toldNear(zombies: number, night: boolean) {
  const [corner, seats] = [TOLD_CORNER_M, 2];
  const players = { ...playersAt(corner, TOLD_JOINS), spawn_spacing_voxels: TOLD_JOINS.spacing };
  return change(
    trialSet(
      nearViewpoint(corner),
      {
        'client.json': {
          visit: { centre: centreOf(corner) },
          world: { actors: 0, crowd_bands: { percent: NEAR_PERCENT } },
        },
        'server.json': {
          capacity: { actors: zombies + seats, players: seats },
          players,
          world: { mobs: framedZombies(zombies, NEAR_PERCENT, { x: corner.x * 2, z: corner.z * 2 }) },
        },
        'time.json': { day: { start_hour: night ? 0 : 12 } },
      },
      newGround,
    ),
    WALKS_ABOUT,
  );
}

interface ToldOptions {
  spawn?: SpawnVoxels;
  groundM?: number;
}

// A daytime horde told by the server (`harness run crowd-d128-told`, `harness run frame-unsynced trial-new-ground-d256`):
// the zombies of a horde (horde.ts) standing about `spawn`, hunting the players who join there, so the horde and the
// joined players are what the server tells and the client draws; the client's crowd is none. The camera stands 52 m
// off, past the 35 m where the far level starts, as the crowd's does (every actor at level 2), and looks down at where
// the horde closes on the players.
export function told(zombies: number, { spawn = SPAWN_VOXELS, groundM = FIELD_M }: ToldOptions = {}) {
  const [x, z] = [spawn.x / 2, spawn.z / 2];
  const eye_m = [x - 30, groundM + 30, z - 30];
  return trialSet(
    { name: 'horde', eye_m, target_m: [x, groundM, z] },
    {
      'client.json': { visit: { centre: eye_m.map((m) => Math.floor(m / 8)) } },
      'server.json': hordeServer(zombies, spawn),
      'time.json': { day: { start_hour: 12 } },
    },
    newGround,
  );
}

// The view trial's frame of a view statement: no crowd, so the frame is the terrain's, on a viewpoint 30 m over the
// road the new ground is joined on, looking along the horizon toward the first village ((-382, 302.5) m, about along
// -14 deg), so that road, hills and houses stay in view as far as the view distance reaches.
export function horizon({ server, client }: ReturnType<typeof viewDistance>) {
  const [x, z] = [NEW_GROUND_SPAWN_VOXELS.x / 2, NEW_GROUND_SPAWN_VOXELS.z / 2];
  const eye_m = [x, NEW_GROUND_M + 30, z];
  // 200 m out and 8 m down.
  const target_m = [x - 48, NEW_GROUND_M + 22, z + 194];
  // The visit starts at the camera's chunk, so that the join loads the map's squares about it and no others.
  const visit = { centre: eye_m.map((m) => Math.floor(m / 8)) };
  return trialSet(
    { name: 'horizon', eye_m, target_m },
    {
      'server.json': { world: { view_distance: server } },
      'client.json': { visit, world: { actors: 0, view_distance: client } },
    },
    newGround,
  );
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
