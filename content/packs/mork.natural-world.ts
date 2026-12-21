import type { Block } from '../lib/blocks.ts';

export default {
  blocks: {
    stone: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [128, 128, 132], ramp_length: 0, slopes_from: 'any' },
    dirt: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [121, 85, 58], ramp_length: 0, slopes_from: 'any' },
    grass: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [96, 140, 64], ramp_length: 0, slopes_from: 'any' },
  } satisfies Record<string, Block>,
};
