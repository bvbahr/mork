// The server of client-test.sh's abrupt ends: a session that ends abruptly is counted lost sooner,
// so the scenario does not wait the base set's while for it.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'base.jsonnet', {
  'server.json': { idle_timeout_ms: 2000 },
})
