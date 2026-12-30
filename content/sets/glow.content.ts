// Carried light by night (`harness run glow`): doll-grounded.content.ts's watched player on its level pad, the
// glowstick of the spawn kit in its hand, in a world started at midnight, so the pad is lit by the glowstick
// and the moon alone; glow-unlit.content.ts is the same with an empty spawn kit. Every kind is drawn depth first here,
// whatever its vertices, so that the never-darker check judges those draws: a pixel of an actor that the light missed is
// marked in none (`ACTOR_FS_MARK`, client/src/actors_render.c).
import { change } from '../lib/overlay.ts';
import dollGrounded from './doll-grounded.content.ts';

export default change(dollGrounded, {
  'time.json': { day: { start_hour: 0 } },
  'client.json': { window: { width: 1280, height: 720 }, world: { actor_depth_first_vertices: 1_000_000 } },
  'view.json': { render: { width: 1280, height: 720 } },
});
