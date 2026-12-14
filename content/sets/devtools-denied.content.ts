// A server that grants the devtools' mechanisms to nobody: `harness run window-ui`'s client opens its panel
// there and must find each tool denied, and say so.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'server.json': { devtools: { grant: 'nobody' } },
});
