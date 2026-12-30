// The playable new ground with the slanted roof: beside the base set's plans its villages and its town have a house
// whose roof is of slate slants, the loft house of `mork.deadvox:house` with a porch at its front door and a chimney on
// the gable that has no loft window, and nothing else changed. The base set takes the roof once it is as good from afar
// as near by (task/roof-shape).
import type { Block } from '../lib/blocks.ts';
import type { BuildingPlan } from '../lib/buildings.ts';
import { added, change } from '../lib/overlay.ts';
import buildings from '../packs/mork.deadvox.buildings.ts';
import newGround from './new-ground.ts';

export const HOUSE = 'mork.deadvox:slate_house';
const SLATE = 'mork.building-blocks:slate_slant';
const WOOD = 'mork.building-blocks:wood';
const BRICK = 'mork.building-blocks:brick';
const POST = 'mork.building-blocks:wood_post';

// Of the slates laid over the roof near by and of the roof's own blocks, which are what is seen of it from afar.
const slateColour: [number, number, number] = [77, 80, 84];

const slate: Block = {
  opaque: true,
  emission: 0,
  solid: true,
  shape: 'slant',
  colour: slateColour,
  ramp_length: 0,
  slopes_from: 'any',
  toughness: { threshold: 9, durability: 80 },
  finish: { panel: [1, 3], rows: [1, 2], upright: false, tone_percent: 17, dirt_colour: [62, 64, 66], dirt_percent: 20, slide_mm: 0 },
};

const post: Block = {
  opaque: false,
  emission: 0,
  solid: true,
  shape: 'post',
  colour: [196, 156, 108],
  ramp_length: 0,
  slopes_from: 'any',
  toughness: { threshold: 9, durability: 80 },
  finish: null,
};

// The colours the study's house wears (D-PYB3BRO67XFTAJRG).
const trimColours: Record<string, [number, number, number]> = {
  slate: slateColour,
  rust: [111, 74, 55],
  white: [169, 163, 146],
  shade: [111, 98, 81],
  zinc: [125, 130, 126],
  glass: [52, 62, 67],
  // The glass with a quarter of the bars' light.
  barred: [92, 94, 90],
  stone: [134, 131, 121],
  teal: [96, 134, 130],
  // As the porch's posts are.
  wood: [196, 156, 108],
};
const trim = {
  slate: 'slate',
  mended: 'rust',
  boards: 'white',
  under: 'shade',
  gutter: 'zinc',
  pane: 'glass',
  pane_afar: 'barred',
  frame: 'white',
  stone: 'stone',
  shutter: 'teal',
  tin: 'zinc',
  timber: 'wood',
};

const house = buildings.plans['mork.deadvox:house']!;
const looks = Object.entries(house.looks).map(([name, look]) => [
  name,
  { ...look, blocks: { ...look.blocks, roof: SLATE, deck: WOOD, post: POST, chimney: BRICK }, trim },
]);
const slateHouse: BuildingPlan = {
  ...house,
  layouts: { loft: house.layouts.loft! },
  looks: Object.fromEntries(looks),
  porch: { door: 'D', before: 2, after: 6, posts: [0, 5, 9], height: 4, deck_role: 'deck', post_role: 'post' },
  chimney: { side: 'px', span: [4, 8], shoulder: 5, role: 'chimney' },
  trim: { roof: true, windows: 'window', doors: true },
};

// Among a village's plans, whose weights come to 11, and a town's, whose come to 9, most are then the slate house.
const often = { buildings: { plans: { [HOUSE]: added(30) } } };

const changes = {
  'blocks.json': { [SLATE]: added(slate), [POST]: added(post) },
  'buildings.json': { plans: { [HOUSE]: added(slateHouse) }, trim_colours: added(trimColours) },
  'worldgen.json': {
    map: {
      places: { 'mork.deadvox.site-generation:village': often, 'mork.deadvox.site-generation:town': often },
    },
  },
};

export default change(newGround, changes);
