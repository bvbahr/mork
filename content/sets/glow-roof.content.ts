// Carried light by night on a roof of slants (`harness run glow-roof`): glow-slates.content.ts's loft house at
// midnight, a player with the spawn kit's glowstick on its roof, seen from close by, so that most of what the light
// check judges is the slants' slopes, for too little light and for too much, and little is natural ground, whose
// facets it leaves out where they lie in the ground's own voxel. The roof is without its trim, whose slates would hide
// the slants.
import { change } from '../lib/overlay.ts';
import slates from './glow-slates.content.ts';
import { HOUSE } from './trial-slate-house.content.ts';

export default change(slates, { 'buildings.json': { plans: { [HOUSE]: { trim: { roof: false } } } } });
