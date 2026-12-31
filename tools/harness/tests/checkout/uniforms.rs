//! Sokol uploads a block in descriptor order. A successful shader link does not catch two fields
//! swapped in the C struct. Derive the expected descriptor and GLSL declaration from each member,
//! not a fourth list of uniforms. Like the lighting checks in core/src/world/mesh/tests.rs, refuse a
//! spelling we don't know rather than passing over it.

const TERRAIN: &str = include_str!("../../../../client/src/terrain.c");
const ACTORS: &str = include_str!("../../../../client/src/actors_render.c");
const PLANTS: &str = include_str!("../../../../client/src/plants_render.c");
const BLOCK_MARK: &str = include_str!("../../../../client/src/block_mark_render.c");
const SKY: &str = include_str!("../../../../client/src/sky.h");
const DAYLIGHT: &str = include_str!("../../../../client/src/daylight.h");
const DOME: &str = include_str!("../../../../client/src/dome.h");
const DOME_RENDER: &str = include_str!("../../../../client/src/dome_render.c");
const HAZE: &str = include_str!("../../../../client/src/haze.h");
const HAZE_BLOCK: &str = include_str!("../../../../client/src/haze.c");
const TONE: &str = include_str!("../../../../client/src/tone.h");
const WORLD_TARGET: &str = include_str!("../../../../client/src/world_target.c");
const CARRIED: &str = include_str!("../../../../client/src/carried.h");
const BEAMS: &str = include_str!("../../../../client/src/beams.h");

fn without_comments(mut source: &str) -> String {
    let mut code = String::new();
    while let Some((before, comment)) = source.split_once("/*") {
        code.push_str(before);
        source = comment.split_once("*/").expect("end of comment").1;
    }
    code.push_str(source);
    code
}

fn fields(source: &str, block: &str) -> Vec<String> {
    let start = format!("typedef struct {block} {{");
    let (_, body) = source.split_once(&start).unwrap_or_else(|| panic!("missing {start}"));
    let (body, _) = body.split_once('}').expect("end of struct");
    without_comments(body).split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

fn check_block(block: &str, header: &str, renderer: &str, upload: &str) {
    let start = format!(".size = sizeof({block}),");
    let (before, desc) = renderer.split_once(&start).unwrap_or_else(|| panic!("missing {start}"));
    let (_, entry) = before.rsplit_once(".uniform_blocks[").expect("block descriptor");
    let (index, _) = entry.split_once(']').expect("block index");
    let apply = format!("sg_apply_uniforms({index}, &{upload});");
    assert!(renderer.lines().any(|line| line.trim() == apply), "{block} needs {apply}");
    let desc = desc.split(".uniform_blocks[").next().expect("uniform block");
    if let Some(whole) = match block {
        "ShadeUniforms" => Some("SHADE_UNIFORMS"),
        "DomeUniforms" => Some("DOME_UNIFORMS"),
        _ => None,
    } {
        assert!(desc.contains(whole));
        return;
    }
    let (shader, prefix, members) = match block {
        "CarriedUniforms" => {
            assert!(desc.contains("CARRIED_UNIFORMS(0)"));
            (CARRIED, "carried_", CARRIED)
        }
        "BeamUniforms" => {
            assert!(desc.contains("BEAM_UNIFORMS"));
            (BEAMS, "beam_", BEAMS)
        }
        "TerrainCracks" => (renderer, "crack_", desc),
        _ => (renderer, "", desc),
    };
    let mut slots = members.lines().filter(|line| line.contains("SG_UNIFORMTYPE_"));
    let layout = fields(header, block);
    for (index, field) in layout.iter().enumerate() {
        let (ty, declarator) = field.split_once(' ').expect("type and member");
        let name = declarator.split('[').next().expect("name");
        let dimensions = &declarator[name.len()..];
        let (kind, glsl, count, array) = match (ty, dimensions) {
            ("float", "[16]") => ("MAT4", "mat4", "", ""),
            ("int32_t", "") => ("INT", "int", "", ""),
            ("int32_t", "[4]") => ("INT4", "ivec4", "", ""),
            ("float", "[4]") | ("Fog" | "LightCurve", "") => ("FLOAT4", "vec4", "", ""),
            ("float", "[8]") => ("FLOAT4", "vec4", "2", "[2]"),
            ("float", "[MORK_BLOCK_KINDS][4]") => ("FLOAT4", "vec4", "MORK_BLOCK_KINDS", "[KINDS]"),
            ("float", "[MORK_CRACK_STAGES][4]") => ("FLOAT4", "vec4", "MORK_CRACK_STAGES", "[3]"),
            ("float" | "int32_t", "[MORK_LIGHT_SLOTS][4]") => {
                let array = match prefix {
                    "carried_" => "[\" CARRIED_VALUE(MORK_LIGHT_SLOTS) \"]",
                    "beam_" => "[\" BEAMS_VALUE(MORK_LIGHT_SLOTS) \"]",
                    _ => panic!("unexpected light array in {block}"),
                };
                if ty == "float" {
                    ("FLOAT4", "vec4", "MORK_LIGHT_SLOTS", array)
                } else {
                    ("INT4", "ivec4", "MORK_LIGHT_SLOTS", array)
                }
            }
            _ => panic!("unknown uniform {block}: {field}"),
        };
        let slot = match (prefix, index) {
            ("carried_", 0) => "(first)".to_owned(),
            ("carried_", i) => format!("(first) + {i}"),
            _ => index.to_string(),
        };
        let size = if count.is_empty() { String::new() } else { format!(".array_count = {count}, ") };
        let expected = format!("[{slot}] = {{ .type = SG_UNIFORMTYPE_{kind}, {size}.glsl_name = \"{prefix}{name}\" }}");
        let actual = slots.next().unwrap_or_else(|| panic!("{block} lacks {expected}"));
        assert!(actual.trim().starts_with(&expected), "{block}: expected {expected}, got {actual}");
        let uniform = format!("\"uniform {glsl} {prefix}{name}{array};\\n\"");
        assert!(shader.contains(&uniform), "{block} lacks {uniform}");
    }
    assert_eq!(slots.next(), None, "extra descriptor in {block}");
}

/// The sky's block is described once for every world renderer (`sky_block`): the sky's two vectors, and
/// after them, with the haze, the dome's array and the air.
fn check_sky_block() {
    assert_eq!(
        fields(SKY, "SkyUniforms"),
        ["float sky[4]", "float sky_light[4]", "float dome[12]", "float air[4]", "bool hazed"]
    );
    let without_dome = HAZE_BLOCK.split_once(".size = offsetof(SkyUniforms, dome),").expect("the block without haze").1;
    let (without_dome, hazed) = without_dome.split_once("if (hazed) {").expect("what the haze adds");
    let vector = |name: &str| format!("{{ .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = \"{name}\" }}");
    for (index, name) in ["sky", "sky_light"].into_iter().enumerate() {
        assert!(without_dome.contains(&format!("[{index}] = {},", vector(name))), "the sky's block lacks {name}");
        assert!(SKY.contains(&format!("\"uniform vec4 {name};\\n\"")), "the sky's shader lacks {name}");
    }
    let (hazed, _) = hazed.split_once("    }\n").expect("end of what the haze adds");
    assert!(hazed.contains("block.size = offsetof(SkyUniforms, hazed);"));
    assert!(hazed.contains("block.glsl_uniforms[2] = (sg_glsl_shader_uniform)DOME_UNIFORMS;"));
    assert!(hazed.contains(&format!("block.glsl_uniforms[3] = (sg_glsl_shader_uniform){};", vector("air"))));
    assert!(HAZE.contains("\"uniform vec4 air;\\n\""));
    for (renderer, block) in [(TERRAIN, "2"), (ACTORS, "SKY_BLOCK"), (PLANTS, "PLANT_SKY_BLOCK")] {
        assert!(renderer.contains(&format!(".uniform_blocks[{block}] = sky_block(")), "a renderer without the block");
        let taken = ["sky_shown", "sky"].map(|range| format!("sg_apply_uniforms({block}, &{range});"));
        assert!(taken.iter().any(|apply| renderer.contains(apply)), "a renderer that does not upload the sky");
    }
}

#[test]
fn each_shader_takes_the_uniforms_in_the_layout_the_client_uploads() {
    for source in [TERRAIN, ACTORS, PLANTS, BLOCK_MARK, DAYLIGHT, DOME, DOME_RENDER, WORLD_TARGET, CARRIED, BEAMS] {
        let declared = source.matches("\"uniform ").count();
        let described = source.matches("SG_UNIFORMTYPE_").count() + source.matches(".texture_sampler_pairs[").count();
        // The actors' vertex stage reads two of its fragment stage's uniforms, for the haze. Compared and
        // not matched, as rustc takes no pattern over 100,000 bytes long.
        let read_twice = if source == ACTORS { 2 } else { 0 };
        assert_eq!(declared, described + read_twice);
    }
    // The sky's two and the air, in headers of their own.
    let declared = [SKY, HAZE].map(|source| source.matches("\"uniform ").count()).iter().sum::<usize>();
    assert_eq!(declared, HAZE_BLOCK.matches("SG_UNIFORMTYPE_").count());
    assert_eq!(fields(SKY, "Fog"), ["float fog[4]"]);
    assert_eq!(fields(SKY, "LightCurve"), ["float curve[4]"]);
    assert!(TERRAIN.contains("const uint KINDS = \" GLSL_VALUE(MORK_BLOCK_KINDS) \"u;"));
    let terrain = include_str!("../../../../client/src/terrain.h");
    let actors = include_str!("../../../../client/src/actors_render.h");
    let plants = include_str!("../../../../client/src/plants_render.h");
    check_block("TerrainPlacement", TERRAIN, TERRAIN, "SG_RANGE(placement)");
    check_block("TerrainLight", terrain, TERRAIN, "SG_RANGE(renderer->light)");
    check_block("TerrainCracks", terrain, TERRAIN, "SG_RANGE(renderer->crack_look)");
    check_block("ActorUniforms", ACTORS, ACTORS, "SG_RANGE(uniforms)");
    check_block("ActorLighting", actors, ACTORS, "SG_RANGE(renderer->lighting)");
    check_block("PlantUniforms", PLANTS, PLANTS, "SG_RANGE(uniforms)");
    check_block("PlantCrackUniforms", PLANTS, PLANTS, "SG_RANGE(cracks)");
    check_block("PlantLineUniforms", PLANTS, PLANTS, "SG_RANGE(line)");
    check_block("PlantLighting", plants, PLANTS, "SG_RANGE(renderer->lighting)");
    for renderer in [TERRAIN, ACTORS, PLANTS] {
        check_block("CarriedUniforms", CARRIED, renderer, "(sg_range){ seen, sizeof *seen }");
        // One array, whose length daylight.h itself holds to the block.
        check_block("ShadeUniforms", DAYLIGHT, renderer, "(sg_range){ shade, sizeof *shade }");
    }
    check_sky_block();
    let mark = include_str!("../../../../client/src/block_mark.h");
    check_block("BlockMarkPlacement", mark, BLOCK_MARK, "SG_RANGE(mark->placement)");
    check_block("BlockMarkShade", mark, BLOCK_MARK, "SG_RANGE(mark->shade)");
    // One array, whose length dome.h itself holds to the block.
    check_block("DomeUniforms", DOME, DOME_RENDER, "SG_RANGE(dome->uniforms)");
    check_block("CloudUniforms", DOME, DOME_RENDER, "SG_RANGE(dome->clouds)");
    check_block("ToneUniforms", TONE, WORLD_TARGET, "SG_RANGE(target->tone)");
    check_block("DomeView", DOME_RENDER, DOME_RENDER, "SG_RANGE(view)");
    for renderer in [TERRAIN, PLANTS] {
        check_block("BeamUniforms", BEAMS, renderer, "(sg_range){ beamed, sizeof *beamed }");
    }
}

#[test]
fn the_actor_sampler_reads_the_bound_palette() {
    let (_, pair) = ACTORS.split_once(".texture_sampler_pairs[0] = {").expect("palette descriptor");
    let (pair, _) = pair.split_once('}').expect("end of pair");
    let (_, name) = pair.split_once(".glsl_name = \"").expect("sampler name");
    let (name, _) = name.split_once('"').expect("end of name");
    assert!(ACTORS.contains(&format!("\"uniform sampler2D {name};\\n\"")), "actor shader lacks {name}");
    assert!(pair.contains(".stage = SG_SHADERSTAGE_VERTEX, .view_slot = 0, .sampler_slot = 0,"));
    assert!(ACTORS.contains(".views[0].texture = {"));
    assert!(ACTORS.contains(".views[0] = renderer->palette_view,"));
    assert!(ACTORS.contains(".samplers[0] = { .stage = SG_SHADERSTAGE_VERTEX,"));
    assert!(ACTORS.contains(".samplers[0] = renderer->nearest,"));
}

const GL_NEEDS: &str = include_str!("../../../../client/src/gl_needs.h");

/// The storage buffers `renderer`'s shader reads in the stage named.
fn storage_blocks(renderer: &str, stage: &str) -> usize {
    renderer
        .split("storage_buffer = {")
        .skip(1)
        .filter(|entry| entry.split('}').next().expect("an entry").contains(&format!("SG_SHADERSTAGE_{stage}")))
        .count()
}

fn needed(name: &str) -> usize {
    constant(GL_NEEDS, name)
}

/// The number `source` sets the constant `name` to.
fn constant(source: &str, name: &str) -> usize {
    let (_, after) = source.split_once(&format!("{name} = ")).unwrap_or_else(|| panic!("missing {name}"));
    after.split(';').next().expect("a value").parse().expect("a number")
}

/// Windows refuses a GL that offers fewer storage blocks than `gl_needs.h` states, so it must state what
/// the shaders read.
#[test]
fn gl_needs_states_the_storage_blocks_the_world_shaders_read() {
    for (stage, name) in [("VERTEX", "GL_NEEDS_VERTEX_BLOCKS"), ("FRAGMENT", "GL_NEEDS_FRAGMENT_BLOCKS")] {
        let most = [TERRAIN, ACTORS, PLANTS].map(|renderer| storage_blocks(renderer, stage)).into_iter().max();
        assert_eq!(most, Some(needed(name)), "{name}");
    }
}

const LIGHTS: &str = include_str!("../../../../capi/src/lights.rs");
const SETTINGS: &str = include_str!("../../../../capi/src/settings.rs");
const CONTENT: &str = include_str!("../../../../capi/src/actors.rs");

/// The uniform components `source` declares outside blocks: four to a scalar or a vector, as each takes a
/// vector's slot at worst, sixteen to a matrix, none to a sampler.
fn components(source: &str) -> usize {
    source
        .split("\"uniform ")
        .skip(1)
        .map(|declared| {
            let (declared, _) = declared.split_once(";\\n\"").expect("end of a uniform");
            let (ty, declarator) = declared.split_once(' ').expect("type and name");
            let size = match ty {
                "float" | "int" | "vec4" | "ivec4" => 4,
                "mat4" => 16,
                "sampler2D" | "sampler2DArray" => 0,
                _ => panic!("unknown uniform type: {declared}"),
            };
            let count = match declarator.split_once('[') {
                None => 1,
                Some((_, array)) => match array.strip_suffix(']').expect("end of an array") {
                    "KINDS" => constant(SETTINGS, "MORK_BLOCK_KINDS: usize"),
                    "\" CARRIED_VALUE(MORK_LIGHT_SLOTS) \"" | "\" BEAMS_VALUE(MORK_LIGHT_SLOTS) \"" => {
                        constant(LIGHTS, "MORK_LIGHT_SLOTS: u32")
                    }
                    "\" GLSL_VALUE(MORK_TRIM_COLOURS) \"" => constant(CONTENT, "MORK_TRIM_COLOURS: usize"),
                    number => number.parse().unwrap_or_else(|_| panic!("unknown array: {declared}")),
                },
            };
            size * count
        })
        .sum()
}

/// What of a shader's `source` a program is made of that defines TRIM, or that does not: the lines under
/// its `#ifdef TRIM` and `#ifndef TRIM`, one or the other. Under any other condition all are kept.
fn of_program(source: &str, trim: bool) -> String {
    let mut kept = String::new();
    // For each condition open, whether its lines are kept, and whether TRIM is what it asks.
    let mut open: Vec<(bool, bool)> = Vec::new();
    for line in source.lines() {
        let directive = line.trim().strip_prefix("\"#").and_then(|rest| rest.split_once("\\n\"")).map(|(word, _)| word);
        match directive {
            Some("ifdef TRIM") => open.push((trim, true)),
            Some("ifndef TRIM") => open.push((!trim, true)),
            Some(word) if word.starts_with("if") => {
                assert!(!word.contains("TRIM"), "a condition this count does not read: {word}");
                open.push((true, false));
            }
            Some("else") => {
                let (keeps, asks_trim) = open.last_mut().expect("an open condition");
                *keeps ^= *asks_trim;
            }
            Some("endif") => {
                open.pop().expect("an open condition");
            }
            _ if open.iter().all(|(keeps, _)| *keeps) => {
                kept.push_str(line);
                kept.push('\n');
            }
            _ => (),
        }
    }
    assert!(open.is_empty(), "a condition left open");
    kept
}

/// The components of `renderer`'s vertex and fragment stages, its vertex stages being what it writes from
/// `vertex` up to `fragment`, each from its own version line on: the most of any. The fragment stage takes the
/// rest and the shared headers', with trim's colours or with the blocks', whichever are more.
fn stage_components(renderer: &str, vertex: &str, fragment: &str) -> (usize, usize) {
    let renderer = without_comments(renderer);
    let (before, rest) = renderer.split_once(vertex).unwrap_or_else(|| panic!("missing {vertex}"));
    let (stage, after) = rest.split_once(fragment).unwrap_or_else(|| panic!("missing {fragment}"));
    for header in ["SKY_GLSL", "CARRIED_GLSL", "BEAMS_GLSL", "LIGHTING"] {
        assert!(!stage.contains(header), "the vertex stage takes {header}, which this count gives the fragment");
    }
    let (_, faces) = TERRAIN.split_once("#define FACES_GLSL ").expect("the faces' uniform");
    let faces = faces.lines().next().expect("its line");
    let stage = stage.replace("FACES_GLSL", faces);
    let own = [before, after].concat();
    let own = [true, false].map(|trim| components(&of_program(&own, trim))).into_iter().max().unwrap_or_default();
    let shared: usize = [SKY, DAYLIGHT, DOME, HAZE, CARRIED, BEAMS].into_iter().map(components).sum();
    let most = stage.split("#version").map(components).max().unwrap_or_default();
    // Every stage takes the light's trial where a part of it is on, and the need is stated for that.
    let shade = if renderer.contains("daylight_vertex(") { components(DAYLIGHT) } else { 0 };
    let haze = if stage.contains("haze_over(") { components(DOME) + components(HAZE) } else { 0 };
    let trial = shade + haze;
    (most + trial, own + shared)
}

/// Windows refuses a GL that offers fewer uniform components than `gl_needs.h` states, so it must state
/// what the shaders declare.
#[test]
fn gl_needs_states_the_uniform_components_the_world_shaders_declare() {
    let stages = [
        stage_components(TERRAIN, "const TERRAIN_VS =", "const TERRAIN_FS_HEAD ="),
        stage_components(ACTORS, "const ACTOR_VS =", "const ACTOR_FS_HEAD ="),
        stage_components(PLANTS, "const PLANT_VS =", "const PLANT_FS_HEAD ="),
        stage_components(BLOCK_MARK, "const MARK_VS =", "const MARK_FS ="),
    ];
    let vertex = stages.iter().map(|(vertex, _)| *vertex).max();
    let fragment = stages.iter().map(|(_, fragment)| *fragment).max();
    assert_eq!(vertex, Some(needed("GL_NEEDS_VERTEX_COMPONENTS")), "GL_NEEDS_VERTEX_COMPONENTS");
    assert_eq!(fragment, Some(needed("GL_NEEDS_FRAGMENT_COMPONENTS")), "GL_NEEDS_FRAGMENT_COMPONENTS");
}
