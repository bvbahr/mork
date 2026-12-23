/* The sky, the haze and the light under `facets`, shared by all that is drawn. Colours of the sky are
   encoded, as the target holds them; light is linear. */
uniform sampler2DArray look_surface;
/* The clear sky's colour along `dir`: one colour round the horizon and a little above it, which the haze
   takes, so that far ground melts into it whatever stands behind. */
vec3 look_sky(vec3 dir) {
  float up = pow(smoothstep(T_sky_flat, 1.0, max(dir.y, 0.0)), 0.55);
  float to_sun = max(dot(dir, look_sun.xyz), 0.0);
  vec3 level = normalize(vec3(look_sun.x, 0.0, look_sun.z) + 1e-4);
  vec3 flat_dir = normalize(vec3(dir.x, 0.0, dir.z) + 1e-4);
  float toward = 0.5 + 0.5 * dot(level, flat_dir);
  vec3 day = mix(T_sky_low, T_sky_high, up);
  day = mix(day, T_glow, T_glow_much * (0.75 * toward * toward * (1.0 - up) + 0.5 * pow(to_sun, 6.0)));
  vec3 night = mix(T_night_low, T_night_high, up) + T_moon_glow * pow(to_sun, 10.0) * up;
  return mix(night, day, look_sun.w);
}
vec3 look_haze_colour(vec3 seen) {
  /* What stands above the horizon, a tower, melts into the sky at its own height. */
  vec3 dir = seen / max(length(seen), 0.001);
  return look_sky(normalize(vec3(dir.x, max(dir.y, 0.0), dir.z) + 1e-4));
}
/* The sky light in the air before `seen`: a place no sky light reaches fades to the dark, but from the open
   even a cave's mouth lies behind air that the sky lights. */
float look_air_lit(float sky_light_level, float metres) {
  return mix(sky_light_level, 15.0, look_eye.w * smoothstep(20.0, 60.0, metres));
}
/* The haze's colour before `seen`, and in `a` how much of it there is: SKY_GLSL's `fade`, with a haze that
   starts near. */
vec4 look_air(vec4 curve, vec4 fog, float sky_light_level, vec3 seen) {
  float metres = length(seen);
  float fogged = clamp((metres - fog.x) / (fog.y - fog.x), 0.0, 1.0);
  float air = look_air_lit(sky_light_level, metres);
  float skyward = clamp(1.0 - (1.0 - fogged) / fog.z, 0.0, 1.0) * min(air, 1.0);
  float hazed = 1.0 - (1.0 - fogged) * exp(-pow(max(metres - T_haze_from, 0.0) / T_haze_far, T_haze_power));
  return vec4(look_haze_colour(seen) * mix(pow(brightness(curve, air), 1.0 / GAMMA), 1.0, skyward), hazed);
}
vec3 look_fade(vec4 curve, vec4 fog, vec3 drawn, float level, float sky_light_level, vec3 seen) {
  vec4 air = look_air(curve, fog, sky_light_level, seen);
  return max(level, look_air_lit(sky_light_level, length(seen))) > 0.0 ? mix(drawn, air.rgb, air.a) : vec3(0.0);
}
/* How much of the sun reaches `rest`, from the eye in metres. */
float look_sunlit(vec3 rest) {
  if (look_parts[0].w == 0.0) { return 1.0; }
  vec3 p = rest * 2.0 + look_eye.xyz;
  vec2 q = p.xz - 0.5;
  ivec2 b = ivec2(floor(q));
  vec2 f = q - vec2(b);
  float h00 = uintBitsToFloat(look_columns[look_at(b) + 1].y);
  float h10 = uintBitsToFloat(look_columns[look_at(b + ivec2(1, 0)) + 1].y);
  float h01 = uintBitsToFloat(look_columns[look_at(b + ivec2(0, 1)) + 1].y);
  float h11 = uintBitsToFloat(look_columns[look_at(b + ivec2(1, 1)) + 1].y);
  float hidden = mix(mix(h00, h10, f.x), mix(h01, h11, f.x), f.y);
  return smoothstep(0.0, T_shadow_soft, p.y + T_shadow_lift - hidden);
}
/* How much of the light from `from`, a direction or a place, the study's bodies let by to `seen`; the
   first `skipped` of them cast none. */
float look_past_bodies(vec3 seen, vec3 to, bool far, int skipped) {
  float lit = 1.0;
  for (int i = skipped; i < look_bodies.length(); i++) {
    vec4 body = look_bodies[i];
    if (body.w <= 0.0) { break; }
    /* A height of more than 10 is a third of a car's, 10 less high and as wide as a car. */
    bool car = body.w > 10.0;
    float high = car ? body.w - 10.0 : body.w;
    float thin = car ? 0.32 : 1.0;
    vec3 squash = vec3(thin, 0.62 / high, thin);
    vec3 o = (seen - body.xyz - vec3(0.0, 0.5 * high, 0.0)) * squash;
    vec3 d = to * squash;
    float along = -dot(o, d) / dot(d, d);
    along = far ? max(along, 0.0) : clamp(along, 0.0, 1.0);
    lit *= along > 0.0 ? smoothstep(0.20, 0.29, length(o + d * along)) : 1.0;
  }
  return lit;
}
/* The light on a face along `n` at `seen`, linear, with its hue: the sky's by `sky_in`, a level, the
   world's blocks' by `block` and the carried by `carried`. Each is a part of its own and they add, so that
   no place is lit less than by its brightest, and a fire's hue never mixes with the moon's by channel. */
vec3 look_light(vec4 curve, vec3 n, vec3 seen, float sunlit, float sky_in, float block, float carried, float by_body) {
  float up = 0.5 + 0.5 * n.y;
  float key = max(dot(n, look_sun.xyz), 0.0) * sunlit * smoothstep(9.0, 15.0, sky_in);
  vec3 by_day = mix(T_sky_down, T_sky_up, up) * T_sky_much + T_sun * T_sun_much * key;
  vec3 by_night = mix(T_moon_down, T_moon_up, up) * T_moon_much + T_moon * T_moon_key * key;
  vec3 light = max(mix(by_night, by_day, look_sun.w), vec3(T_floor)) * brightness(curve, sky_lit(sky_in)) * pow(sky_light.rgb, vec3(GAMMA));
  vec3 fire = T_fire * T_fire_much;
  light += fire * brightness(curve, block);
  if (carried > 0.0) {
    vec3 to = look_torch.xyz - seen;
    float far = max(length(to), 0.05);
    float share = 1.0;
    if (look_more.y > 0.0 && look_torch.w > 0.0) {
      float facing = clamp(dot(n, to / far) * 1.15, 0.0, 1.0);
      share = mix(1.0, mix(T_torch_floor, 1.0, facing) * mix(T_torch_dark, 1.0, by_body), smoothstep(T_torch_reach, T_torch_reach * 0.7, far));
    }
    /* A pool of light near the flame, which the level alone would leave flat. */
    share *= 1.0 + T_torch_near * (1.0 - smoothstep(0.5, 6.0, far));
    light += fire * share * brightness(curve, carried);
  }
  return light;
}
/* The level of the study's torch as a light of its own, for what reads none of the world's. */
float look_torch_level(vec3 seen) {
  if (look_torch.w <= 0.0) { return 0.0; }
  float far = length(look_torch.xyz - seen);
  return look_more.w > 0.0 ? 15.0 * clamp(1.0 - far / T_cave_reach, 0.0, 1.0) : max(look_torch.w - 2.0 * far, 0.0);
}
vec3 look_encoded(vec3 c) { return pow(max(c, vec3(0.0)), vec3(1.0 / GAMMA)); }
#ifndef IN_VERTEX
/* What the drawn triangle faces, turned to the eye. */
vec3 look_flat_normal(vec3 seen) {
  vec3 n = normalize(cross(dFdx(seen), dFdy(seen)));
  return dot(n, seen) > 0.0 ? -n : n;
}
#endif
