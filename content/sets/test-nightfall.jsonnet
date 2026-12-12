// The test set with a day short enough to watch (server/tests/night.rs): a game day a real minute, and
// night falling over the two game hours after the world's noon start, five seconds of wall time, which a
// client has joined well before.
local ids = import '../packs.libsonnet';
local overlay = import '../lib/overlay.libsonnet';
local base = import 'test.jsonnet';
local night = base['time.json'].day.phases[ids.test + ':night'];

overlay.change(base, {
  'time.json': {
    game_time_factor: 1440,
    day: {
      phases: {
        [ids.test + ':night']: { at_hour: 14 },
        [ids.test + ':night_end']: overlay.new(night { at_hour: 10 }),
      },
    },
  },
})
