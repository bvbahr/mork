//! The actors' cull (`client/src/actors_cull.c`) makes each body's box by the arithmetic the actor
//! vertex stage places its vertices with, and its test (`every_vertex_drawn_lies_in_its_box`) holds
//! the box to a copy of that arithmetic. Here the copy is held to the stage: change both, and the
//! cull, when these lines change.

const ACTORS: &str = include_str!("../../../../client/src/actors_render.c");

/// The stage's lines that place a vertex: the bone's rows from the palette, the point they make of
/// it, the actor's yaw and feet, and the projection of what comes out.
const PLACES: &[&str] = &[
    "ivec2 at = ivec2(int(bone) * 3, int(row));",
    "vec4 r0 = texelFetch(palette, at, 0);",
    "vec4 r1 = texelFetch(palette, at + ivec2(1, 0), 0);",
    "vec4 r2 = texelFetch(palette, at + ivec2(2, 0), 0);",
    "vec4 p = vec4(position, 1.0);",
    "vec3 body = vec3(dot(r0, p), dot(r1, p), dot(r2, p));",
    "vec3 n = vec3(dot(r0.xyz, normal), dot(r1.xyz, normal), dot(r2.xyz, normal));",
    "float c = cos(placement.w), s = sin(placement.w);",
    "mat3 yaw = mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c);",
    "vec3 seen = yaw * body + placement.xyz;",
];

#[test]
fn the_actor_vertex_stage_places_a_vertex_as_the_cull_reckons_it() {
    let from = ACTORS.split_once("*const ACTOR_VS").expect("the actors' vertex stage").1;
    let source = from.split_once("\"}\\n\";").expect("the stage's end").0;
    // Each line's string literal, without its newline: the line as the GPU's compiler sees it.
    let stage: Vec<&str> = source
        .lines()
        .filter_map(|line| line.split_once('"')?.1.split_once("\\n\"").map(|(glsl, _)| glsl.trim()))
        .collect();
    let at = stage.iter().position(|&line| line == PLACES[0]).expect("the stage's first placing line");
    assert_eq!(stage[at..at + PLACES.len()], *PLACES, "see this file's head");
    assert!(stage.contains(&"gl_Position = view_proj * vec4(seen, 1.0);"), "see this file's head");
}
