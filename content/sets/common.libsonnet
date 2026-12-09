// The files every set has besides those its content packs make: each host's own settings, the UI, and the
// assets the peers share. Each field is a file of the compiled folder, a string written as it is
// and anything else as JSON.
{
  'server.json': import '../local/server.libsonnet',
  'client.json': import '../local/client.libsonnet',
  'view.json': import '../local/view.libsonnet',
  'declines.json': import '../local/declines.libsonnet',
  'start_failures.json': import '../local/start_failures.libsonnet',
  'ui.json': import '../local/ui.libsonnet',
  'ui/base.luau': importstr '../ui/base.luau',
  'ui/types.luau': importstr '../ui/types.luau',
  'assets.json': import '../shared/assets.libsonnet',
}
