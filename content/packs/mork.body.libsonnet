// The kind every player is (D-PEN2IMC2LDAPWBO2), apart from the monsters': drawn as skelly-assets' player doll
// (D-L5Z3CAXLHO5IQNRE); its eye_height is checked against the doll's standing eye at load
// (core/src/actors/doll.rs#Doll::check_eye).
{
  figures: {
    player: {
      clips: {
        idle: 'doll_locomotion/idle',
        gaits: ['doll_locomotion/walk', 'doll_locomotion/run'],
        rising: 'hold',
        falling: 'hold',
        landing: 'hold',
        breaking: 'doll_melee/unarmed_strike_jab',
        placing: 'doll_melee/unarmed_strike_jab',
      },
      // The airborne roles hold, so a jump fades into the idle and a landing out of it; 150 ms reads as a
      // settle, not a snap.
      airborne: { fade_ms: 150 },
      // The rig's spine twists 80 degrees either way; the hips take 60 of a sideways move and the spine
      // gives them back, so the chest keeps the facing.
      lower_body: { counter_bone: 'spine', yaw_limit_degrees: 60, turn_rate_degrees_per_second: 360 },
      // The look bends the spine, the neck and the head, the head most, as a body looks up without leaning. Each
      // stops at its joint's limit: the rig bends them 30 degrees each back, so straight up shows about as far as
      // a body can lean back, and straight down (60, 40, 30 forward) shows a bow.
      pitch: { share_percent: { spine: 30, neck: 30, head: 40 } },
    },
  },
  actors: {
    player: {
      model: 'skelly.body/player',
      habitus: {
        walk_speed: 5.0,
        ground_acceleration: 40.0,
        air_acceleration: 8.0,
        gravity: 24.0,
        jump_speed: 8.0,
        terminal_speed: 50.0,
        step_height: 0.6,
        radius: 0.3,
        height: 1.8,
        eye_height: 1.708,
        reach: 5.0,
      },
    },
  },
}
