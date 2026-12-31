// The test set with its doll player able to lie down and crawl (server/tests, capi/tests).
import { ids } from '../packs.ts';
import { change } from '../lib/overlay.ts';
import testDoll from './test-doll.content.ts';
import { lyingPlayer } from './prone.ts';

export default change(testDoll, { 'actors.json': { kinds: { [`${ids.test}:player`]: { habitus: lyingPlayer } } } });
