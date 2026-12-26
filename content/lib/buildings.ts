// Building plan content types (mork shared content: buildings.json).
// Every sum type uses Rust serde's externally tagged representation so
// core/src/content/named.rs accepts it with #[serde(deny_unknown_fields)]
// and no flatten/untagged attributes.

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
  depth: number;
  role: string;
}

export interface FoundationDef {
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
  /** Even [from, to) voxel heights above top_y. */
  dy: [number, number];
  /** Role key for the window pane block. */
  role: string;
  /** Optional role key for the sill below dy[0] (wood apron in brick gables). */
  sill_role: string | null;
}

export type RoofDef =
  | {
      flat: {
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
        run: number;
        overhang: number;
        roof_role: string;
        gable_role: string;
        eave_role: string;
        /** Whether players/horde enter the loft cavity above top_y. */
        accessible: boolean;
        loft_windows: Record<string, LoftWindowDef>;
      };
    };

export interface StoreyDef {
  /** rows[z] from z = 0 (north, -z) to D - 1 (south, +z); char x from 0 (-x) to W - 1 (+x). */
  rows: string[];
}

export interface LayoutDef {
  weight: number;
  /** Ordered from ground storey (index 0) upward; keys into plan.storeys. */
  storeys: string[];
  roof: RoofDef;
}

export interface LookDef {
  weight: number;
  /** Role key -> block entry key (<pack>:<block>). */
  blocks: Record<string, string>;
}

export interface BuildingPlan {
  /** Base width in voxels along X (even, >= 4). */
  width: number;
  /** Base depth in voxels along Z (even, >= 4). */
  depth: number;
  /** Voxels per storey (even, >= 6). */
  storey_height: number;
  /** Whether the seed may mirror the plan across X. */
  allow_mirror: boolean;
  /** Cardinal side of the base plan that faces the road (must carry at least one ground-storey exterior entrance). */
  front: Dir;
  slab: SlabDef;
  foundation: FoundationDef;
  stretches: Record<string, StretchBand>;
  letters: Record<string, LetterDef>;
  storeys: Record<string, StoreyDef>;
  layouts: Record<string, LayoutDef>;
  looks: Record<string, LookDef>;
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
  capacities: BuildingCapacities;
  plans: Record<string, BuildingPlan>;
}
