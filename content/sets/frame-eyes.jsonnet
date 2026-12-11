// The eight players' frame from the eyes (scripts/frame-players.sh eyes): players.libsonnet's eight seats, with no
// measured viewpoint, so that the windowed client, given --eyes, sees from its own player's eyes in the eighth seat,
// its own body drawn below them.
local base = import 'base.jsonnet';
local overlay = import '../lib/overlay.libsonnet';
local players = import 'players.libsonnet';

overlay.change(base, players.changes)
