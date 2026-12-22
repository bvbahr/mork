// A set's view distance is stated once and shaped into the pieces of the files that must agree on it: the server's,
// the client's and the fog's, which ends where the view distance in use does. Rounding to chunks is the core's
// (`reach_chunks`), so metres stay metres here. Coarse steps and fog are shares of the view distance in use, so that
// an option means the same look at every view distance.

/** A view distance, on the ground and up and down, in metres. */
export interface Extent {
  horizontal_m: number;
  vertical_m: number;
}

/**
 * Where each step of coarser terrain begins, nearest first, as shares of the view distance on the ground; past 1, it
 * begins beyond what is seen.
 */
export type CoarseShares = [number, number];

/** One view distance at one coarse option, which a set a measured run uses states, so it keeps its rung. */
export interface SingleView extends Extent {
  coarse: CoarseShares;
}

/** The view distances a player may have, and the coarse options. */
export interface OfferedViews {
  /** Each farther than the one before; the server sees the last. */
  offers: Extent[];
  default: Extent;
  /** Each starting its steps farther out than the one before, so that the last is the finest. */
  coarse: CoarseShares[];
  default_coarse: CoarseShares;
}

/**
 * The piece of a set that looks at one view distance and states where its coarse steps begin in metres, not as the
 * look of an option.
 */
export function heldView(view: Extent, coarse_beyond_m: [number, number]): OfferedViews {
  const [first, second] = coarse_beyond_m;
  return clientView({ ...view, coarse: [first / view.horizontal_m, second / view.horizontal_m] });
}

/**
 * The one view distance `view`, its coarse steps where `base` begins them at its default, in metres: for a set that
 * changes how far it looks and nothing else, so that it takes each tree's steps as that tree states them.
 */
export function narrowedView(base: OfferedViews, view: Extent): OfferedViews {
  const [first, second] = base.default_coarse;
  const { horizontal_m } = base.default;
  return heldView(view, [first * horizontal_m, second * horizontal_m]);
}

export type ViewDistanceStatement = (SingleView | OfferedViews) & {
  /** Where the fog begins, as a share of the view distance on the ground; it ends at that distance. */
  fog_start: number;
};

/** The piece of `client.json`'s world that a view distance sets. */
export function clientView(statement: SingleView | OfferedViews): OfferedViews {
  if ('offers' in statement) {
    const { offers, default: chosen, coarse, default_coarse } = statement;
    return { offers, default: chosen, coarse, default_coarse };
  }
  const { horizontal_m, vertical_m, coarse } = statement;
  const only = { horizontal_m, vertical_m };
  return { offers: [only], default: only, coarse: [coarse], default_coarse: coarse };
}

/** The pieces of `server.json`, `client.json` and `view.json` that a view distance sets. */
export function viewDistance(statement: ViewDistanceStatement) {
  const client = clientView(statement);
  return {
    // The last offer, the farthest.
    server: client.offers.reduce((_, offer) => offer),
    client,
    fog: { start: statement.fog_start },
  };
}
