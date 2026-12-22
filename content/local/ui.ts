import look from './look.ts';

export default {
  script: 'ui/base.luau',
  script_heap_kib: 4096,
  script_keeps_kib: 1024,
  draw_heap_kib: 8192,
  frame_budget_us: 4000,
  window_frames: 8,
  load_budget_ms: 200,
  grace_ms: 100,
  // Long enough to read once, as the world comes up around the player.
  view_notice_ms: 12000,
  look,
};
