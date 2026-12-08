// The kind every player is (D-PEN2IMC2LDAPWBO2), apart from the monsters': drawn as skelly-assets' player doll
// (D-L5Z3CAXLHO5IQNRE); its eye_height is validated against the doll's standing eye at load
// (core/src/actors/doll.rs#Doll::validate_eye_height).
{
  dolls: {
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
