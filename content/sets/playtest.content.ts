// The flavour a playtest runs: no player flies or passes through walls, and the client's devtools panel is
// off, so a playtester sees the game and none of its tools. Both are local files, outside the content's
// identity, so a base client joins a playtest server, and the server's grant, not the client's switch, is what
// stops a client that runs its own content from flying. `harness run window-ui` serves its denied phase with
// this set, so the flavour is tested in the shape it ships.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'client.json': { devtools: { enabled: false } },
  'server.json': { devtools: { grant: 'nobody' } },
});
