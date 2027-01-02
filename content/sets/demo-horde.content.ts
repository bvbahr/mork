// The horde to watch (the told slice's tracer): `new-ground` with a horde of 48 zombies standing about the spawn on
// `places.field` (`horde.ts`), every one within the sim's 16 m reach of it, so that whoever joins finds the whole horde
// hunting and is told every one: more than the 31 others a client was told before the told wire. By day, so that the
// horde is seen whole and what is judged is the wire, not the dark: a fresh world starts in the morning, with more than
// an hour of daylight at the day's 8×. The base game places no mobs.
import { change } from '../lib/overlay.ts';
import { hordeServer, SPAWN_VOXELS } from './horde.ts';
import newGround from './new-ground.ts';

export default change(newGround, {
  'client.json': { visit: { centre: [Math.floor(SPAWN_VOXELS.x / 16), 0, Math.floor(SPAWN_VOXELS.z / 16)] } },
  'server.json': hordeServer(48),
  'time.json': { day: { start_hour: 9 } },
});
