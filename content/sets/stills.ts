// Still views of the slate house's world on which the game's light is compared, without a change of it and with it
// (task/air-and-sun): each set `still-<place>-<hour>` is one place at one hour. `harness run still-light <set>` holds
// its picture to the never-darker check, and `harness run frame-unsynced <set>` times it.
// The places were picked by looking at them, and stand where the terrain's seed and the map put them: a change to
// either moves them.
import { added, change, type Changes } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';
import house from './trial-slate-house.content.ts';
import { trialSet } from './trial.ts';

type Metres = [x: number, y: number, z: number];

interface Place {
  name: string;
  // Where the player stands. It joins on the top of its column: for a place inside a building, on the roof over it.
  feet_m: Metres;
  // What the eyes look at. The beam of a flashlight in the hand goes along +z, so that is where most places look.
  target_m: Metres;
  // Where the camera is, if not at the player's own eyes: the light in the player's hand is then a friend's.
  eye_m?: Metres;
  // The world the place is in, if not the slate house's.
  world?: typeof base;
  // What the place needs that the world does not have.
  changes?: Changes<typeof base>;
}

const flashlight = `${ids.lightSources}:flashlight`;

// The evening is as late as the study's pictures of it, with the sun low, and its sky stands still, as noon's and
// midnight's do anyway: the sky of 18:45 to a whole level, so that two builds are lit alike however long each takes to
// its picture. The base set's kit would put a glowstick in the hand, so the hours without a light have none.
const DUSK = { sky_level: 12, sky_floor: 1, sky_colour: [108, 133, 163], light_colour: [236, 243, 255] };
// The dusk is the sun's setting, half past seven, the sky six tenths of the way into the night: it stands still too.
const SUNSET = { sky_level: 8, sky_floor: 2, sky_colour: [66, 82, 101], light_colour: [216, 230, 255] };
const HOURS = {
  noon: { start_hour: 12, spawn_kit: [] },
  evening: {
    start_hour: 18.75,
    phases: { [`${ids.dayCycle}:dusk`]: DUSK, [`${ids.dayCycle}:night`]: DUSK },
    spawn_kit: [],
  },
  dusk: {
    start_hour: 19.5,
    phases: { [`${ids.dayCycle}:dusk`]: SUNSET, [`${ids.dayCycle}:night`]: SUNSET },
    spawn_kit: [],
  },
  night: { start_hour: 0, spawn_kit: [] },
  lit: { start_hour: 0, spawn_kit: [flashlight, flashlight] },
  'noon-lit': { start_hour: 12, spawn_kit: [flashlight, flashlight] },
};

// A player's eyes over its feet, half a metre ahead of it, so that its own doll stays behind the near plane.
const eyesOf = ([x, y, z]: Metres): Metres => [x + 0.25, y + 1.6, z + 0.75];

// `world`, the slate house's by default, with its player joining at `feet_m`, and no crowd.
export const joinedAt = (feet_m: Metres, world: typeof base = house) =>
  change(world, {
    'client.json': {
      visit: { centre: eyesOf(feet_m).map((metres) => Math.floor(metres / 8)) },
      world: { actors: 0 },
    },
    'server.json': { players: { spawn_x: 2 * feet_m[0], spawn_z: 2 * feet_m[2] } },
  });

export function still({ name, feet_m, target_m, eye_m = eyesOf(feet_m), world, changes = {} }: Place, hour: keyof typeof HOURS) {
  const { spawn_kit, ...day } = HOURS[hour];
  const place = change(joinedAt(feet_m, world), changes);
  const viewpoint = { name: `${name}-${hour}`, eye_m, target_m };
  return trialSet(viewpoint, { 'time.json': { day }, 'items.json': { spawn_kit } }, place);
}

// A village's yard: a loft house with a porch, plaster under slates, and one of brick, near enough
// for a flashlight, and a timber barn behind.
export const farm: Place = { name: 'farm', feet_m: [3428, -1, 1427], target_m: [3428, 1.6, 1445] };

// The views before a dressed house that cost terrain the most by a flashlight (D-MWGTGN6IT2ARCEVZ), `lit` alone. They
// were first timed with the beam turned by hand; here each looks along +z, as the beam goes, at a wall that faces it.
// The porch: the farm's loft house, from as far as it was timed from.
export const porch: Place = { name: 'porch', feet_m: [3431.5, -1, 1430], target_m: [3431.75, 1.1, 1439.25] };

// The same house from nearer, looking up at its roof, whose slates are red: no roof of today's is, and red is what a tone
// that takes colour away shows on the most.
export const redRoof: Place = {
  name: 'red-roof',
  feet_m: [3431.5, -1, 1431],
  target_m: [3431.75, 3.6, 1439.25],
  changes: { 'blocks.json': { 'mork.building-blocks:slate_slant': { colour: [178, 54, 38] } } },
};

// A friend's light from 11 m behind, the camera 1.5 m from the wall: the loft house of yard.ts's village, from its back.
export const friend: Place = {
  name: 'friend',
  feet_m: [-417.5, 6.6, 269.5],
  eye_m: [-417.25, 8.2, 280.75],
  target_m: [-417.25, 8.2, 290],
};

// Under a building's overhang, on the base set's ground of cubes: its wall over the eyes, and below it the hillside that
// runs on down under the building.
export const overhang: Place = {
  name: 'overhang',
  feet_m: [-37, 1, -46.5],
  target_m: [-36.75, 2.6, -36],
  world: base,
};

// The town: along the asphalt of town-street.ts, with some thirty houses ahead; a crossroads with a block, shops and a
// row of loft houses, the most kinds of building in one picture; and between two high walls, where shade falls.
export const street: Place = { name: 'street', feet_m: [-8561.5, -1.34, 1262], target_m: [-8561.25, 0.26, 1462.75] };
export const cross: Place = { name: 'cross', feet_m: [-8553, -1.34, 1341], target_m: [-8572, 1.5, 1375] };
export const lane: Place = { name: 'lane', feet_m: [-8589, -1, 1292], target_m: [-8589, 1, 1340] };

// The street with forty zombies across it, 93 to 99 m off, where a view of 128 m is hazed the most it is before the fog.
// They stand still, seeing and hearing nobody, and look at the player.
const HORDE = { across: 20, apart: 2, nearest: 93 };
const horde = Object.fromEntries(
  Array.from({ length: 2 * HORDE.across }, (_, n) => {
    const row = Math.floor(n / HORDE.across);
    const x = 2 * -8561 + (n % HORDE.across - HORDE.across / 2) * HORDE.apart;
    // No two of a row in line, so that it is a crowd and no parade.
    const z = 2 * (1262 + HORDE.nearest) + 6 * row + ((5 * n) % 7);
    return [`mork.light:horde_${n}`, added({ kind: `${ids.bestiary}:zombie_1`, x, z, heading_deg: 180 })];
  }),
);
export const streetHorde: Place = {
  ...street,
  name: 'street-horde',
  changes: {
    'server.json': { capacity: { actors: 8 + 2 * HORDE.across }, world: { mobs: horde } },
    'actors.json': {
      kinds: {
        [`${ids.bestiary}:zombie_1` as const]: {
          sight: { range_m: 0.1 },
          hearing: { range_scale: 0.01 },
          wander: { pause_min_s: 590, pause_max_s: 600 },
        },
      },
    },
  },
};

// The pine stand of wood.ts, trunks near and far.
export const wood: Place = { name: 'wood', feet_m: [-624.5, 11.6, 1577.5], target_m: [-624.25, 13.2, 1778] };

// The foot of the crags: a boulder at arm's length, pines and dead trees on bare ground, and stones up the slope.
export const crags: Place = { name: 'crags', feet_m: [-1792, 37.5, -4352], target_m: [-1792, 45.5, -4300] };

// A hillside with a hamlet: pines on both slopes, a road up between them, and the houses' shingles from below.
export const slope: Place = { name: 'slope', feet_m: [-1640, 39.5, 2243], target_m: [-1668, 48.5, 2290] };

// A height: wooded slopes that run out into the distance, under a sky that takes more than half of the picture.
// It has no `lit` hour: a flashlight reaches nothing from there.
export const height: Place = { name: 'height', feet_m: [-244, 64, 2212], target_m: [-244, 50, 2312] };

// The mouth of a road's tunnel, on its road: by day the daylight ends a few metres in and the far mouth shows, and by
// night a flashlight falls on the rock round the mouth. `still-light` fails here, with no pixel too dark: the daylight
// has edges on the ground at the tunnel's foot.
export const mouth: Place = { name: 'mouth', feet_m: [-229, 31, 2125], target_m: [-214, 32, 2147] };

// A cave: from the pit of glow-cave.content.ts, open to the sky, into the tunnel under the rock.
export const cave: Place = { name: 'cave', feet_m: [-155.5, -18, 180], target_m: [-155.25, -17, 190.7], world: base };

// The marks of damage side by side, at arm's length: a hut's wall for cracks, a pine and a boulder for wounds, and the
// pine aimed at. The run gives the client the marks (`harness run still-marks`).
export const marks: Place = { name: 'marks', feet_m: [2097.5, 36.5, 3930], target_m: [2095, 38.5, 3937] };

// A room on an upper storey of a block in the town, looking from its far corner to its doorway. No building has a room
// without a window, so the blocks' windows are boarded up; the doorways, which have no doors, lead to rooms as dark.
const boarded = { window: `${ids.buildingBlocks}:wood` };
const roomOf = (name: string, plan: Record<string, unknown>, blocks: Changes<Record<string, string>>): Place => ({
  name,
  feet_m: [-8583, 2, 1328],
  target_m: [-8578, 3, 1333],
  changes: {
    'buildings.json': {
      plans: { 'mork.deadvox:block': { ...plan, looks: { brick: { blocks }, concrete: { blocks } } } },
    },
  },
});
export const room = roomOf('room', {}, boarded);

// The same room by the light of a lamp in the lintel of a doorway across the hall, which stands in for a torch: no
// kind of block is one, and a player cannot join inside a house to carry a light. Part of the room stays dark.
const lamp = { role: 'lamp', from: 4, to: 5 };
const floor = { role: 'floor', from: 5, to: 6 };
export const lampRoom = roomOf(
  'lamp-room',
  { letters: { p: { door: { above: [lamp, floor] } } } },
  { ...boarded, lamp: added(`${ids.structures}:lamp`) },
);
