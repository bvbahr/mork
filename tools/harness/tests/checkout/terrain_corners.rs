//! Two chunks name a corner on their border from their two sides, and it is one place in the picture
//! only when both sums are done in the order they are written: that takes every rounding but the last
//! out of them. GLSL lets a compiler reorder a sum that isn't `precise`, and a border whose two sides
//! round apart shows the sky through single pixels. The terrain's programs are compiled apart and
//! meet at these corners too, so all of them are held to one sum.

const TERRAIN: &str = include_str!("../../../../client/src/terrain.c");

/// The place of a vertex from the eye, chunks first, which are whole, and the eye's offset last.
const PLACED: [&str; 2] = [
    "v_seen = vec3(header.xyz - eye_chunk.xyz) * CHUNK_METRES + place * VOXEL_METRES - eye_offset.xyz;",
    // Trim's, whose `chunk` is that difference.
    "v_seen = vec3(chunk) * CHUNK_METRES + place * VOXEL_METRES - eye_offset.xyz;",
];
const PROJECTED: &str = "gl_Position = view_proj * vec4(v_seen, 1.0);";
/// What a stage may write besides: a vertex that draws nothing, and a ladder's panel off its wall.
const ELSE: [&str; 3] = [
    "v_seen = vec3(0.0);",
    "gl_Position = vec4(0.0, 0.0, 0.0, 1.0);",
    "v_seen[axis] += ((face & 1u) == 1u ? PANEL_GAP : -PANEL_GAP) * VOXEL_METRES;",
];

/// The GLSL lines of the string `name` in terrain.c.
fn stage(name: &str) -> Vec<&'static str> {
    let start = format!("static const char *const {name} =\n");
    let (_, from) = TERRAIN.split_once(&start).unwrap_or_else(|| panic!("terrain.c has no {name}"));
    let (source, _) = from.split_once("\\n\";\n").expect("the string's end");
    source
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('"'))
        .map(|line| line.trim_end_matches("\\n\"").trim())
        .collect()
}

#[test]
fn every_terrain_program_places_a_corner_by_one_precise_sum() {
    // The head of every program's vertex stage, before any of its functions writes a place.
    let head = stage("TERRAIN_VS");
    for said in ["precise v_seen;", "precise gl_Position;"] {
        let at = head.iter().position(|&line| line == said);
        let at = at.unwrap_or_else(|| panic!("TERRAIN_VS no longer says `{said}`: see this file's head"));
        let opened = head[..at].iter().filter(|line| line.starts_with("#if")).count();
        let closed = head[..at].iter().filter(|line| line.starts_with("#endif")).count();
        assert_eq!(opened, closed, "`{said}` is said to some of the terrain's programs only");
    }
    for name in [
        "TERRAIN_VS",
        "TERRAIN_VS_FACET",
        "TERRAIN_VS_JOINED",
        "TERRAIN_VS_MAIN",
        "TERRAIN_VS_CORNER",
        "TERRAIN_VS_TRIM",
    ] {
        let lines = stage(name);
        let mut placed = 0;
        for line in &lines {
            let writes = ["v_seen", "gl_Position"].iter().any(|out| {
                line.strip_prefix(out)
                    .is_some_and(|rest| rest.contains('=') && !rest.starts_with(char::is_alphanumeric))
            });
            if !writes {
                continue;
            }
            placed += usize::from(PLACED.contains(line));
            assert!(
                PLACED.contains(line) || *line == PROJECTED || ELSE.contains(line),
                "{name} places a vertex by `{line}`: see this file's head"
            );
        }
        // The head has none yet, and a block's quad is placed by what is joined to TERRAIN_VS_MAIN.
        let sums = usize::from(!["TERRAIN_VS", "TERRAIN_VS_MAIN"].contains(&name));
        assert_eq!(placed, sums, "{name}'s sums of a vertex's place");
    }
}
