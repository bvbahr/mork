// The base set with the debug text's state lines alone in a scripted run, the figures off, whatever
// the base set's level: the other side of figures-shown's rounds (`frame.sh`).
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'base.jsonnet', {
  'client.json': { debug_text: { scripted_start: 'state' } },
})
