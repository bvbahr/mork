// The monsters, each drawn as a model of an asset pack or as a figure of mork's own, with a habitus of the
// size its model is drawn at and the speed its model's run is drawn for.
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
      model: 'mork.figures/zombie_1',
      habitus: {
        walk_speed: 3.0,
        ground_acceleration: 30.0,
        air_acceleration: 4.0,
        gravity: 24.0,
        jump_speed: 6.0,
        terminal_speed: 50.0,
        step_height: 0.6,
        radius: 0.35,
        // Of its stooped stance.
        height: 1.48,
        eye_height: 1.34,
        reach: 1.5,
      },
      sight: { range_m: 12.0, field_of_view_deg: 120.0 },
      // A hunter that has not got 0.15 m on from where it was for half a second is getting nowhere: a slide along a
      // wall at that pace is still a way on. It goes on for a minute to where it last saw or heard a player: a
      // value to tune in play.
      hunt: { give_up_s: 60.0, arrive_m: 0.25, stuck_m: 0.15, stuck_s: 0.5 },
      // A hit a second strong enough to damage wood and softer blocks while brick, concrete and stone hold, leaving
      // room for stronger kinds to break tougher walls first. The wind-up is how far into its clip the model's attack
      // hits, so that a swing is seen from its first key and lands as it looks to.
      bash: { strength: 10, interval_s: 1.0, windup_s: 0.4 },
      // A pack keeps half a metre apart (bodies are 0.7 m wide and soft, so they overlap a little), each pushed by
      // the others it reads, at most 24, so a pack in one spot costs 24 reads a zombie: some 23 stand about one in
      // the cells read at half a metre apart, and a crowd read short of that piles up. A push of strength 4 is what
      // holds a convoy at its minimum while every member wishes ahead: a weaker one lets a pair close on one
      // another.
      spacing: {
        separation_m: 0.5,
        separation_weight: 4.0,
        separation_candidates: 24,
        door_reach_m: 1.0,
        door_again_m: 2.0,
      },
      // It takes a noise within the noise's own radius: a scale of one leaves the players' radii the whole of it.
      hearing: { range_scale: 1.0 },
      // Speed and pauses tell wandering from the 3.0 m/s chase (owner, 2026-12-13, speed-tells):
      // 0.9 m/s stays well above the 0.3 m/s walk clip threshold while clearly below chase speed,
      // and 2.5–5.5 s pauses hold the slack idle stance long enough to read as idle.
      wander: { pace_m_per_s: 0.9, pause_min_s: 2.5, pause_max_s: 5.5, radius_m: 6.0 },
      // Folded herds walk slowly enough that live wanderers keep up (~0.52 m/s average with pauses),
      // rest 5 to 15 minutes at each goal, and roam up to 600 m from their home so the land never empties.
      herd: { pace_m_per_s: 0.5, rest_min_s: 300.0, rest_max_s: 900.0, roam_radius_m: 600.0 },
    },
  },
};
