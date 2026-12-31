// The playable faceted ground with its player able to lie down and crawl.
import { ids } from '../packs.ts';
import { change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';
import { lyingPlayer } from './prone.ts';

export default change(newGround, { 'actors.json': { kinds: { [`${ids.body}:player`]: { habitus: lyingPlayer } } } });
