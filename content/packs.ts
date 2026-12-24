// Each content pack's id, spelt once: an entry's key is its content pack's id and its own name
// (D-KXNRJ3JUHPPXMNEZ), and renaming a content pack renumbers what it holds.
export const ids = {
  naturalWorld: 'mork.natural-world',
  buildingBlocks: 'mork.building-blocks',
  manufacturedBlocks: 'mork.manufactured-blocks',
  structures: 'mork.structures',
  deadvoxSiteGeneration: 'mork.deadvox.site-generation',
  body: 'mork.body',
  bestiary: 'mork.bestiary',
  dayCycle: 'mork.day-cycle',
  chemicalLights: 'mork.chemical-lights',
  lightSources: 'mork.light-sources',
  ui: 'mork.ui',
  test: 'mork.test',
  lookWalls: 'mork.look-walls',
} as const;
