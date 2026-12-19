// The rung of 128 m by 96 m, coarse from 72 and 96 m (the default the owner chose on 2026-12-18), on the view
// trial's viewpoint (trial.ts), stated on its own so that a later default moves no rung.
import { view } from './trial.ts';

export default view(128, { verticalM: 96, coarseShares: [9 / 16, 3 / 4] });
