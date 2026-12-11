// The eight players' frame (scripts/frame-players.sh players): players.libsonnet's eight seats, framed whole from
// in front and above by the one viewpoint, where the camera stays for the visit, so that the frame holds eight
// animated dolls in view, the windowed client's own drawn whole as a camera path draws it. No viewpoint measures a
// window: the builders' edits keep a chunk of the view being meshed again, which would hold a window's warm-up off
// for good, so the run reads the frame over its whole visit, as the standing frame scenario does.
local base = import 'base.jsonnet';
local overlay = import '../lib/overlay.libsonnet';
local players = import 'players.libsonnet';

overlay.change(overlay.change(base, players.changes), {
  'view.json': {
    camera: {
      viewpoints: [{
        name: 'players',
        eye_m: [players.middle_x, -2.5, players.row_z + 8.75],
        target_m: [players.middle_x, players.hips, players.row_z],
        hold_ms: 1500,
      }],
    },
  },
})
