// A town's street by day from a player's eyes, standing (`harness run frame-unsynced trial-town-street`).
import street, { viewpoint } from './town-street.ts';
import { trialSet } from './trial.ts';

export default trialSet(viewpoint, {}, street);
