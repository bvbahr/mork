/* The terrain's surfaces under `facets`: a facet of the ground is one flat colour, and so is a built block
   but for what is worn into it, each with hard borders. */
SPAN in vec3 v_rest;
SPAN in vec3 v_cell;
flat in uvec2 v_facet;
flat in vec3 v_centre;
flat in vec3 v_plane;
/* A facet's own shift of value and hue. */
vec3 look_varied(vec3 c, uint h, float value, float hue) {
  float a = look_unit(h) * 2.0 - 1.0, b = look_unit(look_hashed(h + 5u)) * 2.0 - 1.0;
  return c * (1.0 + a * value) * (1.0 + vec3(b, 0.0, -b) * hue);
}
/* The facets' own shifts and each coat's tones calm with distance (`away`, in metres), and farther off the
   coats draw together too, so that far hills read by their planes of light and shade. */
vec3 look_natural(uint made, uint h, vec3 centre, float away) {
  float far = smoothstep(14.0, 55.0, away);
  /* Rock lies in broader beds than turf. */
  float broad = made == 2u ? look_drift(centre.xz / 46.0 + centre.y / 26.0) : look_drift(centre.xz / 26.0 + centre.y / 40.0);
  float own = look_unit(look_hashed(h + 11u));
  float pick = mix(broad, own, 0.22 - 0.14 * far);
  float tone = made == 0u ? (pick > T_dry_from ? 1.0 : pick > T_dry_from - 0.14 ? 0.45 : 0.0)
             : made == 1u ? (pick > 0.55 ? 1.0 : pick > 0.42 ? 0.5 : 0.0)
             : (pick > 0.60 ? 1.0 : pick > 0.45 ? 0.5 : 0.0);
  tone = mix(tone, 0.5, 0.85 * far);
  vec3 c = made == 0u ? mix(T_turf, T_turf_dry, tone) : made == 1u ? mix(T_earth, T_earth_pale, tone)
         : made == 2u ? mix(T_rock, T_rock_dark, tone) : T_dust;
  c = mix(c, (T_turf + T_turf_dry + T_earth_pale + T_rock) * 0.25, T_far_calm * smoothstep(16.0, 75.0, away));
  return look_varied(c, h, T_facet_value * (1.0 - 0.85 * far), T_facet_hue * (1.0 - far));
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
/* The terrain's drawn colour. `light` is v_light. */
vec3 look_terrain(vec4 curve, vec4 fog, vec3 seen, vec3 base, float layer, uint face, vec3 light, float carried) {
  uint axis = face >> 1;
  vec3 out_of = vec3(0.0);
  out_of[axis] = (face & 1u) == 1u ? 1.0 : -1.0;
  bool natural = layer < 2.5;
  vec3 n = natural ? v_plane : out_of;
  vec3 albedo;
  if (natural) {
    albedo = look_natural(v_facet.y, v_facet.x, v_centre, length(seen));
  } else {
    vec3 p = v_cell;
    p[axis] = floor(p[axis] + 0.5);
    albedo = look_built(base, layer, p, axis, out_of, length(seen));
  }
  float open = 1.0 - (1.0 - light.z / 3.0) * (natural ? T_ao_ground : T_ao_built);
  /* A facet of the ground lies in the sun or out of it as its middle does, so that shadows are cut along
     the facets' edges. */
  vec3 shaded = v_rest + out_of * 0.3;
  if (natural) {
    vec2 aside = (v_centre.xz - look_eye.xz) * 0.5 - v_rest.xz;
    shaded = v_rest + vec3(aside.x, clamp(-dot(n.xz, aside) / max(n.y, 0.25), -1.5, 1.5), aside.y);
  }
  float sunlit = look_sunlit(shaded) * look_past_bodies(seen, look_sun.xyz * 4.0, true, 0);
  float fake = look_more.w > 0.0 ? look_torch_level(seen) : 0.0;
  float most = max(carried, fake);
  float by_body = most > 0.0 ? look_past_bodies(seen, look_torch.xyz - seen, false, 1) : 1.0;
  vec3 lit = look_light(curve, n, seen, sunlit, light.x, light.y, most, by_body);
  float level = max(max(sky_lit(light.x), light.y), most);
  return look_fade(curve, fog, look_encoded(albedo * lit * open), level, light.x, seen);
}
