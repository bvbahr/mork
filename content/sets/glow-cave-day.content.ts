// Carried light in a tunnel by day (`harness run glow-cave-day`), the evidence for how fog fades a lit place no sky
// light reaches (D-UHPLHWSKSBGO7K5L): glow-cave.content.ts's carrier walked into `places.tunnel` in a world started at
// noon, with a view distance of 11 m and the same fog share (`fogFrom(2 / 14)`), so that the dark floor reaching about
// 10 m lies in the fog's last stretch and still stays dark to the fog's end. The tunnel's walls and roof are lost from
// the view, as natural-ground walls and roof fail the light check (B-QYI6DDNBG4CLUAAI). No view takes in a mouth
// (B-6DO6VXXXJZ2B7AKN): `tunnel` looks steeply down over the carrier and floor and holds until it has stopped
// (L-FH5GKM55Y3M6E3HQ); `behind` is glow-cave's closer shot; `open` stands before the north mouth looking northwest
// along the open road in the same fog.
import { change } from '../lib/overlay.ts';
import { fogFrom, narrowedView } from '../lib/view_distance.ts';
import glowCave from './glow-cave.content.ts';

const view = narrowedView(glowCave['client.json'].world.view_distance, { horizontal_m: 11, vertical_m: 11 });
const [behind] = glowCave['view.json'].camera.viewpoints;
if (!behind) {
  throw new Error('glow-cave must provide a behind viewpoint');
}

export default change(glowCave, {
  'time.json': { day: { start_hour: 12 } },
  'client.json': { world: { view_distance: { ...view, ...fogFrom(2 / 14) } } },
  'view.json': {
    camera: {
      viewpoints: [
        { name: 'tunnel', eye_m: [-221.4, 32.9, 2142.2], target_m: [-220.1, 29.0, 2144.5], hold_ms: 8500 },
        { ...behind, hold_ms: 1000 },
        { name: 'open', eye_m: [-225.0, 33.0, 2126.0], target_m: [-233.0, 31.0, 2127.0], hold_ms: 1000 },
      ],
    },
  },
});
