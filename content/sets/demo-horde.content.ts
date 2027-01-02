// The horde to watch (the told slice's tracer): the base set with a horde of 48 zombies standing about the spawn
// (horde.ts), every one within the sim's 16 m reach of it, so that whoever joins finds the whole horde hunting and is
// told every one: more than the 31 others a client was told before the told wire. By day, so that the horde is seen
// whole and what is judged is the wire, not the dark: a fresh world starts in the morning, with more than an hour of
// daylight at the day's 8×. The base game places no mobs.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';
import { hordeServer } from './horde.ts';

export default change(base, {
  // The demo's own ground, where the base set's terrain has room for the horde.
  'server.json': hordeServer(48, { x: -200, z: 168 }),
  'time.json': { day: { start_hour: 9 } },
});
