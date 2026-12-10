// The base set with the debug text's figures shown in a scripted run, as play shows them: one side of
// the frame run's rounds that judge what showing them costs (`frame.sh`), figures-hidden the other.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'base.jsonnet', {
  'client.json': { debug_text: { scripted_start: 'state-and-figures' } },
})
