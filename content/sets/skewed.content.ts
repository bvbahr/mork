// A server whose asset packs differ from the base set's (`harness run window-ui`, `harness run ui-screen`): a client
// with an asset folder lacks the pack and declines the join; one without loads no kinds, fetches the
// content and plays on it.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'assets.json': { asset_packs: { 'skelly.skewed': added('0'.repeat(64)) } },
});
