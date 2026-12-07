// The shipped content: each field is a file of the compiled folder, a string written as it is and
// anything else as JSON.
{
  'server.json': import '../local/server.libsonnet',
  'client.json': import '../local/client.libsonnet',
  'view.json': import '../local/view.libsonnet',
  'refusals.json': import '../local/refusals.libsonnet',
  'ui.json': import '../local/ui.libsonnet',
  'ui/base.luau': importstr '../ui/base.luau',
  'ui/types.luau': importstr '../ui/types.luau',
  'actors.json': import '../shared/actors.libsonnet',
  'assets.json': import '../shared/assets.libsonnet',
  'blocks.json': import '../shared/blocks.libsonnet',
  'movement.json': import '../shared/movement.libsonnet',
}
