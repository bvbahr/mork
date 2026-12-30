// Building plan content types (mork shared content: buildings.json).
// Every sum type uses Rust serde's externally tagged representation so
// core/src/content/named.rs accepts it with #[serde(deny_unknown_fields)]
// and no flatten/untagged attributes.
//
// A client refuses a server's file that is over a limit; each field names its own. No name, key or role is longer than
// 64 bytes. The file as a whole is also limited in the voxels that checking it walks, at most 16 000 000: for each plan,
// (width + 8) x (depth + 8), both at their longest stretch, x each layout's height in voxels + 3, summed over its
// layouts, x the number of stretch choices, x the number of looks (one more if the plan has trim).

export type Dir = 'pz' | 'px' | 'nz' | 'nx';
export type Axis = 'x' | 'z';
export type GableEnd = 'low' | 'high';

/** Compiled placement stores at most this many stretch bands per axis; a third band is refused at load. */
export const MAX_STRETCH_BANDS_PER_AXIS = 2;

export interface Band {
  /** Inclusive voxel offset from storey floor (0..storey_height). */
  from: number;
  /** Exclusive voxel offset from storey floor (from < to <= storey_height). */
  to: number;
  /** Role key looked up in the active look's blocks map. */
  role: string;
}

/** A column, or what stands above a door or gate, has its bands in rising order, none overlapping, at most 254. */
export type LetterDef =
  | { column: { bands: Band[] } }
  | {
      door: {
        /** Even opening height in voxels (>= 4, <= storey_height). */
        height: number;
        /** Cardinal direction the door leaf swings into when open (180 deg flush). */
        open_toward: Dir;
        /** Cardinal direction along the wall from the doorway toward the hinge jamb. */
        hinge_toward: Dir;
        /** Role key for the door leaf block (doorways emit air until slice/doors adds operable doors). */
        role: string;
        /** Bands placed above the opening (from >= height). */
        above: Band[];
      };
    }
  | {
      gate: {
        /** Even opening height in voxels (>= 4, <= storey_height). */
        height: number;
        /** Bands placed above the opening (from >= height). */
        above: Band[];
      };
    }
  | {
      stair: {
        /** Step height in voxels (1..storey_height - 1). */
        rise: number;
        /** Cardinal direction a walker climbs toward higher steps. */
        ascend: Dir;
        /** Role key for the solid stair block. */
        role: string;
      };
    }
  | {
      ladder: {
        /** Cardinal direction the climber faces, toward the backing wall. */
        facing: Dir;
        /** Role key resolving to a shape='ladder' block. */
        role: string;
      };
    };

export interface SlabDef {
  /** Voxels (>= 1); with the foundation's max_depth at most 256. */
  depth: number;
  role: string;
}

export interface FoundationDef {
  /** Voxels under the slab; with the slab's depth at most 256. */
  max_depth: number;
  role: string;
}

export interface StretchBand {
  axis: Axis;
  /** Even start column/row in base coordinates. At most MAX_STRETCH_BANDS_PER_AXIS bands per axis. */
  from: number;
  /** Even band width in base voxels (>= 2). */
  width: number;
  min_repeats: number;
  /** At most 64; the stretched plan is at most 128 voxels along each axis. */
  max_repeats: number;
}

export interface BulkheadDef {
  /** Even base X offset on the roof footprint. */
  x: number;
  /** Even base Z offset on the roof footprint. */
  z: number;
  /** Key in plan.storeys describing the bulkhead enclosure. */
  storey: string;
}

export interface LoftWindowDef {
  /** Which gable end along the ridge axis ('low' = 0, 'high' = len - 1). */
  end: GableEnd;
  /** Even [from, to) span across the ridge in base voxels. */
  span: [number, number];
  /** Even [from, to) voxel heights above top_y, at most 254. */
  dy: [number, number];
  /** Role key for the window pane block. */
  role: string;
  /** Optional role key for the sill below dy[0] (wood apron in brick gables). */
  sill_role: string | null;
}

export type RoofDef =
  | {
      flat: {
        /** Even, at most 4. */
        parapet_height: number;
        parapet_role: string;
        bulkhead: BulkheadDef | null;
      };
    }
  | {
      pitched: {
        ridge_along: Axis;
        /** Integer slope rise per run voxels inward from eave overhang. Lowest course stands at an even world height; for 1:1 roofs an odd overhang keeps 1 m coarse slopes aligned when slanted blocks are laid over the steps later. */
        rise: number;
        /** Rise and run are 1 to 4. */
        run: number;
        /** At most 2 voxels. */
        overhang: number;
        roof_role: string;
        gable_role: string;
        eave_role: string;
        /** Whether players/horde enter the loft cavity above top_y. */
        accessible: boolean;
        /** At most 16 to a roof. */
        loft_windows: Record<string, LoftWindowDef>;
      };
    };

export interface StoreyDef {
  /** rows[z] from z = 0 (north, -z) to D - 1 (south, +z); char x from 0 (-x) to W - 1 (+x). */
  rows: string[];
}

export interface LayoutDef {
  weight: number;
  /** Ordered from ground storey (index 0) upward; keys into plan.storeys. At most 16, and the building, roof and
      chimney among it, at most 256 voxels high. */
  storeys: string[];
  roof: RoofDef;
}

export interface LookDef {
  weight: number;
  /** Role key -> block entry key (<pack>:<block>). At most 256 roles. */
  blocks: Record<string, string>;
  /** The colours of the plan's trim, which each look of a plan that has any gives. */
  trim?: TrimLook;
}

/** What a plan's houses wear over their blocks, a porch's roof and a chimney's cap among it: drawn alone, and nothing of it solid. */
export interface TrimDef {
  /** Slates, ridge caps, gutters and boards on every slant of the roof. */
  roof: boolean;
  /** The role of the window panes that stand in the outer walls: they are set back in their openings, behind bars and in
      frames, with sills, lintels and shutters. */
  windows?: string;
  /** Boards round the doorways in the outer walls. */
  doors?: boolean;
}

/** What a look paints its trim, each a name of `trim_colours`. */
export interface TrimLook {
  slate: string;
  /** The few slates that were put in for lost ones. */
  mended: string;
  boards: string;
  /** What is seen from below. */
  under: string;
  gutter: string;
  pane: string;
  /** A pane together with the bars before it, from where those are too narrow to be drawn. */
  pane_afar: string;
  /** Window frames and the bars between the panes. */
  frame: string;
  /** Sills and lintels. */
  stone: string;
  shutter: string;
  /** The roof of its porch. */
  tin: string;
  /** The beam and the spars under that, and what goes on from the porch's posts: as the block of those. */
  timber: string;
}

/** A porch at one outside door: a floor one block thick, level with the house's and three voxels deep, with its posts
    along the outer edge. It is measured from the door, which a stretch of the walls moves. */
export interface PorchDef {
  /** The letter of the door it lies before, which the ground storey's outer walls have once. */
  door: string;
  /** Columns it reaches along the wall past the door's low end. */
  before: number;
  /** Columns it reaches along the wall past the door's high end. */
  after: number;
  /** Its columns that a post stands on, counted from its low end, in rising order; none within one of the doorway.
      The deck, `before`, the door and `after` together, is at most 16 columns wide. */
  posts: number[];
  /** How many voxels high the posts stand (4 to a storey's height). */
  height: number;
  deck_role: string;
  /** The look's block for it is a post (`shape: 'post'`). */
  post_role: string;
}

/** A chimney on the outside of a gable, two voxels deep, from the ground to two over the ridge. Gables only for now:
    under a flat roof the loader refuses it, as no plan needs one there. */
export interface ChimneyDef {
  side: Dir;
  /** Its columns along the wall, `[from, to)`, at least three, before a wall without openings. */
  span: [number, number];
  /** From this height over the ground floor it is one column narrower to each side; at 0 only its foot under the floor
      is broad. At most 256. */
  shoulder: number;
  role: string;
}

export interface BuildingPlan {
  /** Base width in voxels along X (even, 4 to 128). */
  width: number;
  /** Base depth in voxels along Z (even, 4 to 128). */
  depth: number;
  /** Voxels per storey (even, 6 to 254). */
  storey_height: number;
  /** Whether the seed may mirror the plan across X. */
  allow_mirror: boolean;
  /** Cardinal side of the base plan that faces the road (must carry at least one ground-storey exterior entrance). */
  front: Dir;
  slab: SlabDef;
  foundation: FoundationDef;
  stretches: Record<string, StretchBand>;
  /** At most 64. */
  letters: Record<string, LetterDef>;
  /** At most 4096 in the whole file. */
  storeys: Record<string, StoreyDef>;
  /** At most 64 in the whole file. */
  layouts: Record<string, LayoutDef>;
  /** At most 64 in the whole file. */
  looks: Record<string, LookDef>;
  porch?: PorchDef;
  chimney?: ChimneyDef;
  trim?: TrimDef;
}

export interface BuildingCapacities {
  plans: number;
  storeys: number;
  layouts: number;
  looks: number;
  letters_per_plan: number;
  max_footprint: number;
  max_storeys: number;
  max_doors: number;
  max_variants_per_plan: number;
  max_placed_buildings: number;
}

export interface BuildingsContent {
  /** What the set says it needs, none over the code's own: plans 256, storeys 4096, layouts 64, looks 64,
      letters_per_plan 64, max_footprint 128, max_storeys 16, max_doors 64, max_variants_per_plan 1024,
      max_placed_buildings 65536. A plan has at most as many variants (layouts x looks x stretch choices x mirrors x 4
      turns) as max_variants_per_plan, and a variant at most max_doors doors. */
  capacities: BuildingCapacities;
  /** At most 256. */
  plans: Record<string, BuildingPlan>;
  /** The colours trim may have, sRGB, by name; at most 64. */
  trim_colours?: Record<string, [number, number, number]>;
}
