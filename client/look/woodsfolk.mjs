// Two people on the wooded slope of the trial of task/woods-and-rocks (never merged), to see what hides them:
//
//   node client/look/figures.mjs <UAL1_Standard.glb> client/look/scenes/woodsfolk.bin --stage woodsfolk
//
// They stand on the drawn ground 15 and 40 m up a 19 degree slope from voxel (3592, -8696), the far one a little to
// the side so that the near one does not cover them. The ground there dips under the line between the ends; at the
// spot `slope` of woods-spots.txt it bulges over it and hides the far one by itself.
import { pose, stance } from './modelling.mjs';
import { survivorFacet } from './people.mjs';
import { poses } from './modelling.mjs';

export function woodsfolk() {
  const at = stance(pose('Idle_Loop', 0.4));
  const person = survivorFacet([poses[at]], { torch: false });
  return { models: { person }, show: [[person, at, 1796, -4333, 180, 0], [person, at, 1800, -4308, 180, 0]] };
}
