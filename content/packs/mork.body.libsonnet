// The kind every player is (D-PEN2IMC2LDAPWBO2), apart from the monsters': drawn as skelly-assets' player doll
// (D-L5Z3CAXLHO5IQNRE); its eye_height is checked against the doll's standing eye at load
// (core/src/actors/doll.rs#Doll::check_eye).
{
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
