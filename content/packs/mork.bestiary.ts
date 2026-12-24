// The monsters, each drawn as a model of an asset pack, with a habitus of the size its model is drawn
// at and the speed its model's run is drawn for.
export default {
  actors: {
    bogling: {
      model: 'skelly.bestiary/bogling',
      habitus: {
        walk_speed: 2.8,
        ground_acceleration: 30.0,
        air_acceleration: 4.0,
        gravity: 24.0,
        jump_speed: 6.0,
        terminal_speed: 50.0,
        step_height: 0.6,
        radius: 0.35,
        height: 1.8,
        eye_height: 1.6,
        reach: 1.5,
      },
    },
    gorehorn: {
      model: 'skelly.bestiary/gorehorn',
      habitus: {
        walk_speed: 1.4,
        ground_acceleration: 20.0,
        air_acceleration: 2.0,
        gravity: 24.0,
        jump_speed: 4.0,
        terminal_speed: 50.0,
        step_height: 0.6,
        radius: 0.5,
        height: 2.2,
        eye_height: 1.95,
        reach: 2.0,
      },
    },
    zombie_1: {
      model: 'skelly.bestiary/shambler',
      habitus: {
        walk_speed: 3.0,
        ground_acceleration: 30.0,
        air_acceleration: 4.0,
        gravity: 24.0,
        jump_speed: 6.0,
        terminal_speed: 50.0,
        step_height: 0.6,
        radius: 0.35,
        height: 1.8,
        eye_height: 1.6,
        reach: 1.5,
      },
      sight: { range_m: 12.0, field_of_view_deg: 120.0 },
      // A hunter that has not got 0.15 m on from where it was for half a second is getting nowhere: a slide along a
      // wall at that pace is still a way on.
      hunt: { give_up_s: 5.0, stuck_m: 0.15, stuck_s: 0.5 },
      // A pack keeps half a metre apart (bodies are 0.7 m wide and soft, so they overlap a little), each pushed by
      // the others it reads, at most eight, so a pack in one spot costs eight reads a zombie. A push of strength 4
      // is what holds a convoy at its minimum while every member wishes ahead: a weaker one lets a pair close on
      // one another.
      spacing: { separation_m: 0.5, separation_weight: 4.0, separation_candidates: 8 },
      // Routes round what steering stalls at: a drop of up to three voxels is walked off, a rise or a drop
      // costs a little more than level ground, and a diagonal what a straight step's diagonal is.
      navigation: {
        drop_limit_m: 1.5,
        walk_cost: 10,
        diagonal_cost: 14,
        rise_cost: 6,
        drop_cost: 2,
        squeeze_cells: 2,
      },
      // It takes a noise within the noise's own radius: a scale of one leaves the players' radii the whole of it.
      hearing: { range_scale: 1.0 },
      // Speed and pauses tell wandering from the 3.0 m/s chase (owner, 2026-12-13, speed-tells):
      // 0.9 m/s stays well above the 0.3 m/s walk clip threshold while clearly below chase speed,
      // and 2.5–5.5 s pauses hold the slack idle stance long enough to read as idle.
      wander: { pace_m_per_s: 0.9, pause_min_s: 2.5, pause_max_s: 5.5, radius_m: 6.0 },
    },
  },
};
