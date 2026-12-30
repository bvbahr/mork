// A pine and a boulder of `new-ground` at arm's length, side by side, without zombies (`harness run
// frame-struck-near`, which draws both struck and the pine aimed at; `harness run frame-unsynced
// trial-struck-near` the two unhurt). The eye stands 2.5 m off the middle between them, looking there,
// and the bench player behind it, where its own doll blocks nothing. The two stand where the
// terrain's seed puts them: another seed needs another pair.
import newGround from './new-ground.ts';
import { trialSet } from './trial.ts';

const BETWEEN_M = { x: 302.33, y: 7.64, z: 1350.47 };
const eye = [304.44, BETWEEN_M.y + 1.7, 1349.13];
const target = [BETWEEN_M.x, BETWEEN_M.y + 0.8, BETWEEN_M.z];
const centre = eye.map((metres) => Math.floor(metres / 8));

export default trialSet(
  { name: 'struck-near', eye_m: eye, target_m: target },
  {
    'client.json': { visit: { centre }, world: { actors: 0 } },
    'server.json': { players: { spawn_x: 610, spawn_z: 2697 } },
  },
  newGround,
);
