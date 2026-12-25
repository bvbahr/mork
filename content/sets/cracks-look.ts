// What the look of the cracks is judged by (`harness run cracks-look`, by night `cracks-look-night`): one brick
// building of the base world (terrain seed 1618033988749), whose +x face has brick, window glass and a concrete
// floor's edge, with the ground beside it rising and, south of it, bare dirt, and a ladder up its shaft. The runs
// give the client its cracks themselves; each viewpoint frames rows of them at all three stages, whole blocks
// between. No slope is among them: content may not yet give a block one.
// Coordinates in metres, two voxels a metre.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

const viewpoint = (name: string, eye_m: number[], target_m: number[]) => ({ name, eye_m, target_m, hold_ms: 1500 });

// The building's storeys are alike, so its views serve any of them: `lift_m` raises them above the lowest.
export const viewpoints = (lift_m: number) => [
  viewpoint('ladder-near', [-36, 7 + lift_m, -39.25], [-36, 7 + lift_m, -36.75]),
  viewpoint('ladder-far', [-42, 7.5 + lift_m, -43], [-36, 7 + lift_m, -36.75]),
  viewpoint('wall-10m', [-25, 7.75 + lift_m, -39.5], [-35, 7.75 + lift_m, -39.5]),
  viewpoint('wall-near', [-32.4, 7.75 + lift_m, -39.5], [-35, 7.75 + lift_m, -39.5]),
  viewpoint('dirt-near', [-36.5, -1.5, -32.75], [-38.75, -3.5, -32.75]),
  viewpoint('dirt-10m', [-31, 2, -32.75], [-38.75, -3.5, -32.75]),
  viewpoint('steps-near', [-33.25, -0.25, -34.25], [-33.5, -2, -36.75]),
  viewpoint('steps-10m', [-33.25, 3.5, -28], [-33.5, -1.75, -36.75]),
];

export default change(base, {
  'view.json': { camera: { viewpoints: viewpoints(0) } },
  'client.json': { visit: { centre: [-5, 0, -5] } },
  'server.json': {
    players: { spawn_x: -62, spawn_z: -70, spawn_spacing_voxels: 4 },
    world: {
      mobs: { 'demo:near': added({ kind: 'mork.bestiary:zombie_1', x: -33, z: -35, heading_deg: 0 }) },
    },
  },
});
