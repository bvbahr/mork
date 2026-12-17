// A set's view distance is stated once, in metres, and shaped into the pieces of the files that must agree on it:
// the server's, the client's and the fog's, which ends where the view distance does. Rounding to chunks is the
// core's (`reach_chunks`), so metres stay metres here.

export interface ViewDistanceStatement {
  /** How far the client sees on the ground. */
  horizontal_m: number;
  /** How far it sees up and down. */
  vertical_m: number;
  /** Where each step of coarser terrain begins, nearest first. */
  coarse_beyond_m: [number, number];
  /** Where the fog begins; it ends at the horizontal distance. */
  fog_start_m: number;
}

/** The pieces of `server.json`, `client.json` and `view.json` that a view distance sets. */
export function viewDistance(statement: ViewDistanceStatement) {
  const { horizontal_m, vertical_m, coarse_beyond_m, fog_start_m } = statement;
  return {
    server: { horizontal_m, vertical_m },
    client: { horizontal_m, vertical_m, coarse_beyond_m },
    fog: { start_m: fog_start_m, end_m: horizontal_m },
  };
}
