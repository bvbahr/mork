// What a server sizes navigation by, which every set with a routing kind states.
import { added } from '../lib/overlay.ts';

export const navigationSizes = {
  capacity: {
    // A player in a pack's sight takes one slot, and so does each place a pack loses sight of one at; past the
    // slots the pool releases routes rather than grow (`server/src/nav`). The box is 5 chunks a side, as far
    // as the sim's reach holds ground around a player.
    nav_fields: added(8),
    nav_field_box: added([5, 5, 5]),
  },
  world: {
    // A tuning target for what builds take of a tick, not a bound on it: a predecessor direction
    // examined while a field settles a cell costs one unit, a graph column scan or edge test sixteen, each paid
    // for before it runs, across ticks. A build's look for its followers runs whole, one unit for each, and is
    // repaid from later ticks, so a tick can do more than this.
    nav_work_per_tick: added(4000),
  },
};
