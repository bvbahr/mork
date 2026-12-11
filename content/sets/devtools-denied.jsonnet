// A server that grants the devtools' mechanisms to nobody: window-ui.sh's client opens its panel
// there and must find each tool denied, and say so.
local overlay = import '../lib/overlay.libsonnet';
local base = import 'base.jsonnet';

overlay.change(base, {
  'server.json': { devtools: { grant: 'nobody' } },
})
