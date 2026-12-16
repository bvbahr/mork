// The horde to watch (`demo-horde.content.ts`) on a server that sends the tick's number first and paces each
// connection by BBR instead of Cubic: the owner's trial of steadier clock and told stream on the impaired link
// (task/impaired-own-feel). Only the server's own file differs, so a client of either set joins.
import { change } from '../lib/overlay.ts';
import hordeSet from './demo-horde.content.ts';

export default change(hordeSet, {
  'server.json': { sending: { congestion: 'bbr', tick_first: true } },
});
