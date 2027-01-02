// What the look of the cracks is judged by (`harness run cracks-look`, by night `cracks-look-night`): the shops of
// `places.shops`, whose brick shop's -x face has brick and window glass with a dirt road and rising ground before it,
// a ladder on its stairs' wall seen through the room, and a concrete shop's -x face behind it (new houses hide the
// concrete floor's edge, so cracks on concrete go on the concrete shop). The runs give the client its cracks
// themselves; each viewpoint frames rows of them at all three stages, whole blocks between. The shops have one storey,
// so day and night share these views. Coordinates in metres, two voxels a metre.
import { change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.shops.spawn;
const viewpoint = (name: string, eye_m: number[], target_m: number[]) => ({ name, eye_m, target_m, hold_ms: 1500 });

const viewpoints = [
  viewpoint('ladder-near', [-5312.0, 6.25, 3839.5], [-5310.0, 6.25, 3839.5]),
  viewpoint('ladder-far', [-5317.5, 6.25, 3839.5], [-5310.0, 6.25, 3839.5]),
  viewpoint('wall-10m', [-5329.0, 6.75, 3841.5], [-5319.0, 6.75, 3841.5]),
  viewpoint('wall-near', [-5322.0, 6.75, 3841.5], [-5319.0, 6.75, 3841.5]),
  viewpoint('concrete-10m', [-5300.0, 7.25, 3841.5], [-5290.0, 7.25, 3841.75]),
  viewpoint('concrete-near', [-5292.6, 7.25, 3841.75], [-5290.0, 7.25, 3841.75]),
  viewpoint('dirt-near', [-5325.0, 6.0, 3847.25], [-5322.75, 4.0, 3847.25]),
  viewpoint('steps-near', [-5321.0, 6.25, 3842.25], [-5320.75, 4.5, 3839.75]),
];

export default change(newGround, {
  'view.json': { camera: { viewpoints } },
  'client.json': { visit: { centre: [-664, 0, 480] } },
  'server.json': {
    players: { spawn_x: X, spawn_z: Z, spawn_spacing_voxels: 4 },
  },
});
