/* The terrain's surfaces under `facets`: a facet of the ground is one flat colour, and so is a built block
   but for what is worn into it, each with hard borders. */
#ifndef FIELD
flat in uvec4 v_ground;
SPAN in vec4 v_air;
/* The natural ground's drawn colour. `light` is v_light. Where the open sky alone lights it, as over nearly
   all of it, the facet's colour in the sun or out of it was worked out with its vertices, and so was the
   haze. */
vec3 look_ground_drawn(vec4 curve, vec4 fog, vec3 seen, vec3 light, float carried) {
  float fake = look_more.w > 0.0 ? look_torch_level(seen) : 0.0;
  float most = max(carried, fake);
  float past = look_past_bodies(seen, look_sun.xyz * 4.0, true, 0);
  if (light.x > 14.9 && light.y <= 0.0 && most <= 0.0) {
    return mix(look_unpacked(v_ground.z), look_unpacked(v_ground.w), past) * v_air.a + v_air.rgb;
  }
  vec3 albedo = look_unpacked(v_ground.x);
  float by_body = most > 0.0 ? look_past_bodies(seen, look_torch.xyz - seen, false, 1) : 1.0;
  vec3 lit = look_light(curve, look_unfolded(v_ground.y), seen, float(v_ground.y >> 16) / 255.0 * past, light.x, light.y, most, by_body);
  float level = max(max(sky_lit(light.x), light.y), most);
  return look_fade(curve, fog, look_encoded(albedo * albedo * lit * look_open(light.z)), level, light.x, seen);
}
#endif
#ifndef NATURAL
/* A block's own shift of value and hue. */
vec3 look_varied(vec3 c, uint h, float value, float hue) {
  return look_shifted(c, vec2(look_unit(h), look_unit(look_hashed(h + 5u))) * 2.0 - 1.0, value, hue);
}
/* A built block's colour at `p`, in voxels, on a face of `axis` and outward side `out_of`, `away` metres
   off: what is worn into single blocks calms with distance, where it would only be spots. */
vec3 look_built(vec3 base, float layer, vec3 p, uint axis, vec3 out_of, float away) {
  float worn = 1.0 - 0.85 * smoothstep(8.0, 45.0, away);
  ivec3 block = ivec3(floor(p - out_of * 0.25));
  uint h = look_hash_at(block + ivec3(0, 512, 0));
  uint h2 = look_hashed(h + 3u);
  vec2 uv = axis == 1u ? fract(p.xz) : axis == 0u ? vec2(fract(p.z), fract(p.y)) : vec2(fract(p.x), fract(p.y));
  bool pane = layer > 8.5;
  vec3 c = layer > 3.5 && layer < 4.5 ? T_brick : layer < 3.5 ? T_concrete : pane ? T_pane : mix(vec3(dot(base, vec3(0.3, 0.6, 0.1))), base, 0.5) * 0.7;
  float ground = uintBitsToFloat(look_columns[look_at(ivec2(floor(p.xz + out_of.xz * 0.5))) + 1].x);
  if (pane) {
    bool frame = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)) < 0.07;
    /* One in four is boarded over; the rest are dull, some of them broken along a slant. */
    if (look_unit(h) < T_boarded) {
      float plank = floor(uv.y * 3.0);
      float gap = abs(fract(uv.y * 3.0) - 0.5);
      return gap > 0.44 ? T_pane * 0.6 : look_varied(T_board, look_hashed(h + uint(plank)), 0.28, 0.05);
    }
    bool broken = look_unit(h2) < 0.35 && uv.x * (0.6 + look_unit(h2 >> 8)) + uv.y > 1.0;
    return frame ? T_frame : broken ? T_pane * 0.45 : T_pane * (uv.x + uv.y > 0.9 + look_unit(h2 >> 4) * 0.4 ? 1.35 : 1.0);
  }
  if (axis == 1u) {
    /* A roof or a floor lies in slabs of four by three blocks, seams between them, with broad stains cut
       along slants. */
    vec2 slab = p.xz / vec2(4.0, 3.0);
    uint hs = look_hash_at(ivec3(floor(slab.x), 640 + block.y, floor(slab.y)));
    vec2 seam = min(fract(slab), 1.0 - fract(slab)) * vec2(4.0, 3.0);
    float damp = look_drift(floor(p.xz + vec2(fract(p.z), 0.0)) / 6.0 + 9.0);
    c = look_varied(c, hs, 0.055, T_block_hue) * (1.0 - 0.14 * worn * step(min(seam.x, seam.y), 0.05));
    return mix(c, T_stain * 0.8, damp > 0.68 ? 0.38 : damp > 0.58 ? 0.18 : 0.0);
  }
  /* Whole courses drift, blocks differ, and one in nine is stained. */
  float broad = look_drift(vec2(p.x + p.z, p.y * 1.6) / 9.0);
  c *= 1.0 + (broad > 0.62 ? -1.0 : broad < 0.36 ? 0.6 : 0.0) * T_wall_patch;
  c = look_varied(c, h, T_block_value * worn, T_block_hue * worn);
  float odd = look_unit(h2);
  c = mix(c, odd < T_stained ? c * T_stain * 1.6 : odd > 1.0 - T_stained * 0.6 ? c * 1.28 : c, worn);
  /* A knocked-off corner: a slanted piece of another value. */
  uint h3 = look_hashed(h2 + 9u);
  if (look_unit(h3) < T_chipped) {
    vec2 to = vec2((h3 >> 17 & 1u) != 0u ? uv.x : 1.0 - uv.x, (h3 >> 18 & 1u) != 0u ? uv.y : 1.0 - uv.y);
    float cut = 0.28 + 0.4 * look_unit(h3 >> 4);
    c *= to.x + to.y * (0.7 + 0.6 * look_unit(h3 >> 9)) < cut ? mix(1.0, (h3 >> 19 & 1u) != 0u ? 0.62 : 1.35, worn) : 1.0;
  }
  /* Damp and dirt off the ground, its edge a slant in each block. */
  float along = axis == 0u ? p.z : p.x;
  uint hb = look_hashed(uint(int(floor(along * 0.5))) * 31u + axis * 7u);
  float slant = mix(look_unit(hb), look_unit(look_hashed(uint(int(floor(along * 0.5)) + 1) * 31u + axis * 7u)), fract(along * 0.5));
  float above = p.y - ground;
  float band = T_damp_tall * (0.45 + 1.1 * slant);
  c = above < band * 0.45 ? mix(c, T_damp, 0.80) : above < band ? mix(c, T_damp, 0.45) : c;
  /* What ran down from the sill of the window above. */
  float sill = float(look_columns[look_at(block.xz) + 1].w) - 1024.0;
  if (sill > -1000.0 && p.y < sill) {
    uint hs = look_hash_at(ivec3(block.x, 77, block.z));
    float down = sill - p.y, tall = 1.0 + 2.6 * look_unit(hs);
    float middle = 0.2 + 0.6 * look_unit(hs >> 6), wide = (0.10 + 0.16 * look_unit(hs >> 11)) * (1.0 - down / tall);
    c = down < tall && abs(uv.x - middle) < wide ? mix(c, T_streak, 0.6) : down < 0.12 ? c * 0.72 : c;
  }
  return c;
}
#ifndef FIELD
/* The terrain's drawn colour. `light` is v_light. */
vec3 look_terrain(vec4 curve, vec4 fog, vec3 seen, vec3 base, float layer, uint face, vec3 light, float carried) {
  if (layer < 2.5) { return look_ground_drawn(curve, fog, seen, light, carried); }
  uint slant = face >> 3;
  face &= 7u;
  uint axis = face >> 1;
  vec3 n = vec3(0.0);
  if (slant >= 1u && slant <= 4u) {
    const float s = 0.70710678;
    n = slant == 1u ? vec3(0.0, s, -s) : slant == 2u ? vec3(-s, s, 0.0) : slant == 3u ? vec3(0.0, s, s) : vec3(s, s, 0.0);
  } else {
    n[axis] = (face & 1u) == 1u ? 1.0 : -1.0;
  }
  /* A built block's corners never move, so its pattern is laid by the place itself. */
  vec3 p = seen * 2.0 + look_eye.xyz;
  p.xz -= 512.0 * floor(p.xz / 512.0);
  if (slant == 0u || slant >= 5u) {
    p[axis] = floor(p[axis] + 0.5);
  }
  /* A block that states a finish has its own colour, muted as the study's models of it are (figure.frag.glsl). */
  float grey = dot(base, vec3(0.30, 0.59, 0.11));
  vec3 albedo = layer > 9.5 ? mix(vec3(grey), base, T_figure_colour) * T_figure_tint * T_figure_much
    : look_built(base, layer, p, axis, n, length(seen));
  float open = 1.0 - (1.0 - light.z / 3.0) * T_ao_built;
  float sunlit = look_sunlit(seen + n * 0.3) * look_past_bodies(seen, look_sun.xyz * 4.0, true, 0);
  float fake = look_more.w > 0.0 ? look_torch_level(seen) : 0.0;
  float most = max(carried, fake);
  float by_body = most > 0.0 ? look_past_bodies(seen, look_torch.xyz - seen, false, 1) : 1.0;
  vec3 lit = look_light(curve, n, seen, sunlit, light.x, light.y, most, by_body);
  float level = max(max(sky_lit(light.x), light.y), most);
  return look_fade(curve, fog, look_encoded(albedo * lit * open), level, light.x, seen);
}
#endif
#endif
