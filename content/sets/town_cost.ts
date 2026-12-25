// Trial town-cost content sets (U-WB2EKVRLZREYLTEB): builds the 40 combinations of
// setting (m = measured 128 m H / 48 m V coarse 48/96 m; s = shipped 128 m H / 96 m V coarse 72/96 m),
// variant (full 72 buildings, flat empty ground, half 36 buildings, ext48 exterior-only beyond 48 m),
// and viewpoint (street-day, street-night, walk, roof, outside).
import { added, change } from '../lib/overlay.ts';
import { viewDistance } from '../lib/view_distance.ts';
import base from './base.content.ts';

export type TownSetting = 'm' | 's';
export type TownVariant = 'full' | 'flat' | 'half' | 'ext48';
export type TownViewpoint = 'street-day' | 'street-night' | 'walk' | 'roof' | 'outside';

const VIEW_BY_SETTING: Record<TownSetting, ReturnType<typeof viewDistance>> = {
  // Reference-machine measured settings (D-CBCY4M2MH23FPM7A): 128 m H / 48 m V, coarse 48/96 m.
  m: viewDistance({ horizontal_m: 128, vertical_m: 48, coarse: [3 / 8, 3 / 4], fog_start: 5 / 8 }),
  // Shipped default settings (content/local/view_distance.ts): 128 m H / 96 m V, coarse 72/96 m.
  s: viewDistance({ horizontal_m: 128, vertical_m: 96, coarse: [9 / 16, 3 / 4], fog_start: 5 / 8 }),
};

const TOWN_BY_VARIANT: Record<TownVariant, { mode: number; exterior_beyond_chunks: number }> = {
  flat: { mode: 1, exterior_beyond_chunks: 0 },
  full: { mode: 2, exterior_beyond_chunks: 0 },
  half: { mode: 3, exterior_beyond_chunks: 0 },
  ext48: { mode: 2, exterior_beyond_chunks: 6 },
};

const measure = { warmup_ms: 3000, window_ms: 10000, least_frames: 600, longest_ms: 45000 };

interface StaticViewpoint {
  name: string;
  eye_m: [number, number, number];
  target_m: [number, number, number];
  start_hour: number;
  spawn_x: number;
  spawn_z: number;
}

const STATIC_VIEWPOINTS: Record<Exclude<TownViewpoint, 'walk'>, StaticViewpoint> = {
  // Standing at eye height in the core Main Avenue looking north down the longest unobstructed canyon.
  'street-day': {
    name: 'street-day',
    eye_m: [0, 1.7, -58],
    target_m: [0, 6, 60],
    start_hour: 12,
    spawn_x: 0,
    spawn_z: -260,
  },
  'street-night': {
    name: 'street-night',
    eye_m: [0, 1.7, -58],
    target_m: [0, 6, 60],
    start_hour: 0,
    spawn_x: 0,
    spawn_z: -260,
  },
  // Standing on the open NW flat roof of core block_5 at (0, 0), above the 1 m parapet, looking
  // north-northeast across the core blocks, Main Avenue, and outer pitched-roof houses.
  roof: {
    name: 'roof',
    eye_m: [5.5, 17.5, 15.0],
    target_m: [10, 0, 65],
    start_hour: 12,
    spawn_x: 0,
    spawn_z: -260,
  },
  // Outside the SW town envelope, 39.5 m high (< 48 m vertical view distance) looking across the whole town.
  outside: {
    name: 'outside',
    eye_m: [-78, 39.5, -78],
    target_m: [-16, 0, -16],
    start_hour: 12,
    spawn_x: -260,
    spawn_z: -260,
  },
};

function chunkOf(eye_m: [number, number, number]): [number, number, number] {
  return [Math.floor(eye_m[0] / 8), Math.floor(eye_m[1] / 8), Math.floor(eye_m[2] / 8)];
}

export function townCostSet(setting: TownSetting, variant: TownVariant, viewpoint: TownViewpoint) {
  const { server: serverView, client: clientView } = VIEW_BY_SETTING[setting];
  const town = TOWN_BY_VARIANT[variant];
  const worldgenChanges = { 'worldgen.json': { town: added(town) } };

  if (viewpoint === 'walk') {
    return change(
      change(base, {
        'server.json': {
          world: { view_distance: serverView },
          // Spawns at (0, -68 m) facing +z straight down Main Avenue; stands still while settling,
          // then walks 100 m over 600 ticks at 5 m/s straight through the core (-68 m to +32 m).
          players: { spawn_x: 0, spawn_z: -136 },
        },
        'client.json': {
          visit: { timeout_ms: 45000, centre: [0, 0, -9] },
          world: { actors: 0, view_distance: clientView },
        },
        'time.json': { day: { start_hour: 12 } },
      }),
      worldgenChanges,
    );
  }

  const vp = STATIC_VIEWPOINTS[viewpoint];
  const measured = { name: vp.name, eye_m: vp.eye_m, target_m: vp.target_m, hold_ms: 1500, measure };
  return change(
    change(base, {
      'view.json': { camera: { viewpoints: [measured] } },
      'server.json': {
        world: { view_distance: serverView },
        players: { spawn_x: vp.spawn_x, spawn_z: vp.spawn_z },
      },
      'client.json': {
        visit: { timeout_ms: 45000, centre: chunkOf(vp.eye_m) },
        world: { actors: 0, view_distance: clientView },
      },
      'time.json': { day: { start_hour: vp.start_hour } },
    }),
    worldgenChanges,
  );
}
