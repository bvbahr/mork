// The landscape colours' trial (never merged): `new-ground` with its three natural blocks in a palette. What the trees and
// rocks are painted in stands in tools/plants/palettes.mjs, as the content holds no colour of theirs.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import newGround from './new-ground.content.ts';

type Rgb = [number, number, number];

export const palettes = {
  // The study's own (client/look, look_tune.h, warm): each the middle, in linear light, of the two tones it mixes by
  // facet: turf 5e5c3e and 7a6f55, earth 40382f and 5f564b, rock 71716c and 56544f.
  study: { grass: [109, 102, 75], dirt: [81, 73, 63], stone: [101, 100, 95] },
  // The same hues for today's light, which is flat and white.
  tuned: { grass: [131, 131, 86], dirt: [106, 76, 54], stone: [140, 139, 135] },
  greener: { grass: [109, 127, 68], dirt: [114, 81, 56], stone: [140, 140, 138] },
} satisfies Record<string, { grass: Rgb; dirt: Rgb; stone: Rgb }>;

export function landscape(name: keyof typeof palettes) {
  const { grass, dirt, stone } = palettes[name];
  return change(newGround, {
    'blocks.json': {
      [`${ids.naturalWorld}:grass`]: { colour: grass },
      [`${ids.naturalWorld}:dirt`]: { colour: dirt },
      [`${ids.naturalWorld}:stone`]: { colour: stone },
    },
  });
}
