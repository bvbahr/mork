// The kind every player is (D-PEN2IMC2LDAPWBO2), apart from the monsters': drawn as skelly-assets' player doll
// (D-L5Z3CAXLHO5IQNRE); its eye_height is validated against the doll's standing eye at load
// (core/src/actors/doll.rs#Doll::validate_eye_height).
export default {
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
      // The pitch bends the spine, the neck and the head, each stopping at its joint's limit; each direction's
      // shares make the whole of its pitch, so the head points along the look until a joint stops. Looking up
      // goes mostly to the neck and head, so a steep look up does not read as a backbend. The rig bends each of
      // the three 30 degrees back, so the neck and head take equal shares and reach their limits together, and
      // the spine's 20 keeps the head on the look to 75 degrees up, as far as the down's shares keep it down.
      // Looking down keeps the spine's lean, which shows the player their legs (60, 40, 30 forward).
      pitch: {
        up: { share_percent: { spine: 20, neck: 40, head: 40 } },
        down: { share_percent: { spine: 30, neck: 30, head: 40 } },
      },
      // A build's strike poses the spine and all above it, so the legs walk on under it; it fades in over the
      // jab's 90 ms wind-up and out over as long at the end of its recovery. The jab strikes with the left
      // fist, so the left shoulder takes the pitch the spine leaves, up to 25 degrees above level: aimed more
      // steeply up, the jab swings the arm across the eye, nearer it than the near plane (the owner's cap-aim,
      // 2026-12-10; 25 is the steepest the first-person sweep finds clear, core/tests/first_person.rs).
      action: {
        bone: 'spine',
        fade_ms: 90,
        aim: { breaking: 'upperArm.L', placing: 'upperArm.L', up_limit_degrees: 25 },
      },
      // Seen from its own eyes the doll draws no neck and no head, which the eye sits in; the chest, the arms
      // and the legs stay in view below the eye.
      first_person: { hides: ['neck', 'head'] },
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
        // Twice the walk across, a little slower up and down, and quick to stop, so a flier is placed
        // where it is wanted; feel is the owner's to judge in play.
        flight: { speed: 10.0, climb_speed: 6.0, acceleration: 30.0 },
        // Twice the flight, since passing through blocks is for getting somewhere that flight must go
        // around; feel is the owner's to judge in play.
        fly_through: { speed: 20.0, climb_speed: 12.0, acceleration: 60.0 },
        // Pulled onto a ladder at a walking pace, then up and down it a little faster; a ladder is taken from half a
        // metre off. Feel is the owner's to judge in play.
        climbing: { speed: 1.5, climb_speed: 2.0, acceleration: 20.0, reach: 0.5 },
      },
      // What a zombie hears of a player: a walk, a landing and a build, each from as far as a hearing zombie
      // takes it. Starting values, tuned in play; the walk is heard from a pace a creeping player stays under.
      noise: { step_min_speed_m_per_s: 2.0, step_radius_m: 6.0, land_radius_m: 10.0, build_radius_m: 14.0 },
      // What a player's bare-handed strike on a standing plant deals, which must be over a large rock's
      // threshold to break one, how often it may land, and how long a held break pauses after a plant breaks so
      // the same press does not run on into the ground behind.
      strike: { strength: 11, interval_s: 0.5, after_break_s: 0.5 },
    },
  },
};
