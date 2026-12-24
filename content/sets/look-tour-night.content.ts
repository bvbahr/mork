// The night the look's cost tour measures (task/look-study, never merged): the player, who holds the study's
// torch and whom the tour draws nowhere, stands where the scene's torch bearer does, so that the torch lights
// the ground round the models as one held there would.
import { change } from '../lib/overlay.ts';
import { lookStudy } from './look-study.ts';

export default change(lookStudy(23), { 'server.json': { players: { spawn_x: 107, spawn_z: 344 } } });
