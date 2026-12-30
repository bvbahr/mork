// A walk down to a village from the fields above it (`harness run village-walk`): the slate house's world at noon, its
// player joining 75 m short of the village's crossing and facing +z, on open ground that falls to the first houses. The
// run's 90 m end between the last of them.
// It has no measured viewpoint, for the reason trial-town-street-walk.content.ts gives.
import { change } from '../lib/overlay.ts';
import { joinedAt } from './stills.ts';

export default change(joinedAt([3441, 2, 1350]), { 'time.json': { day: { start_hour: 12 } } });
