// The server of client-test.sh's full server: one seat, so a second player is declined while the
// first plays; the first then ends abruptly, which the scenario set counts lost soon.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'scenario.jsonnet', {
  'server.json': { capacity: { players: 1 } },
})
