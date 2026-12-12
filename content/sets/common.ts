// The files every set has besides those its content packs make: each host's own settings, the UI, and the
// assets the peers share. Each field is a file of the compiled folder, a string written as it is
// and anything else as JSON.
import server from '../local/server.ts';
import client from '../local/client.ts';
import view from '../local/view.ts';
import declines from '../local/declines.ts';
import startFailures from '../local/start_failures.ts';
import en from '../local/en.ts';
import ui from '../local/ui.ts';
import baseLuau from '../ui/base.luau';
import typesLuau from '../ui/types.luau';
import assets from '../shared/assets.ts';

export default {
  'server.json': server,
  'client.json': client,
  'view.json': view,
  'declines.json': declines,
  'start_failures.json': startFailures,
  'text.json': { language: 'en', languages: { en } },
  'ui.json': ui,
  'ui/base.luau': baseLuau,
  'ui/types.luau': typesLuau,
  'assets.json': assets,
};
