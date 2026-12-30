// Surface variation and corner sliding for a built wall, as `core/src/content/blocks.rs` reads it.
export interface BlockFinish {
  panel: [number, number];
  rows: [number, number];
  upright: boolean;
  tone_percent: number;
  dirt_colour: [number, number, number];
  dirt_percent: number;
  slide_mm: number;
}

// The shape of a block, as `core/src/content/blocks.rs` reads it: every field is required, so that a
// block that stays square says so (D-4DJW22T654YXHX4K keeps hard edges stepped).
export interface Block {
  opaque: boolean;
  emission: number;
  solid: boolean;
  // A ladder is told into its four facings at load (`BlocksContent`). A slant is a 45° wedge, a post an
  // upright bar and a panel a board against one side; which way each lies is told by who lays it, and only
  // faceted ground holds them.
  shape: 'cube' | 'ladder' | 'slant' | 'post' | 'panel';
  colour: number[];
  // How many cells a one-block rise eases into a slope over the block; 0 for a hard edge. Content
  // may not give a nonzero one before the ramps slice's tracer opens the gate.
  ramp_length: number;
  // Whose slopes the block takes as ground: any raised block's, or its own block's alone.
  slopes_from: 'any' | 'own';
  // A hit does damage only if it is stronger than `threshold`, and `durability` of damage breaks the
  // block; null for one nothing can damage.
  toughness: { threshold: number; durability: number } | null;
  // Wall finish parameters; null for a block that stays plain.
  finish: BlockFinish | null;
}
