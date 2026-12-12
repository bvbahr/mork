//! Sokol uploads a block in descriptor order. A successful shader link does not catch two fields
//! swapped in the C struct. Derive the expected descriptor and GLSL declaration from each member,
//! not a fourth list of uniforms. Like the lighting checks in core/src/world/mesh.rs, refuse a
//! spelling we don't know rather than passing over it.

const TERRAIN: &str = include_str!("../../../../client/src/terrain.c");
const ACTORS: &str = include_str!("../../../../client/src/actors_render.c");
const SKY: &str = include_str!("../../../../client/src/sky.h");
const CARRIED: &str = include_str!("../../../../client/src/carried.h");
const BEAMS: &str = include_str!("../../../../client/src/beams.h");

fn fields(source: &str, block: &str) -> Vec<String> {
    let start = format!("typedef struct {block} {{");
    let (_, body) = source.split_once(&start).unwrap_or_else(|| panic!("missing {start}"));
    let (mut body, _) = body.split_once('}').expect("end of struct");
    let mut declarations = String::new();
    while let Some((before, comment)) = body.split_once("/*") {
        declarations.push_str(before);
        body = comment.split_once("*/").expect("end of comment").1;
    }
    declarations.push_str(body);
    declarations.split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

fn check_block(block: &str, header: &str, renderer: &str) {
    let start = format!(".size = sizeof({block}),");
    let (_, desc) = renderer.split_once(&start).unwrap_or_else(|| panic!("missing {start}"));
    let desc = desc.split(".uniform_blocks[").next().expect("uniform block");
    let (shader, prefix, members) = match block {
        "CarriedUniforms" => {
            assert!(desc.contains("CARRIED_UNIFORMS(0)"));
            (CARRIED, "carried_", CARRIED)
        }
        "BeamUniforms" => {
            assert!(desc.contains("BEAM_UNIFORMS"));
            (BEAMS, "beam_", BEAMS)
        }
        "SkyUniforms" => (SKY, "", desc),
        _ => (renderer, "", desc),
    };
    let mut slots = members.lines().filter(|line| line.contains("SG_UNIFORMTYPE_"));
    let mut layout = fields(header, block);
    if block == "ActorUniforms" {
        assert_eq!(layout.pop().as_deref(), Some("int32_t pad[3]"));
    }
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

#[test]
fn each_shader_takes_the_uniforms_in_the_layout_the_client_uploads() {
    for source in [TERRAIN, ACTORS, SKY, CARRIED, BEAMS] {
        let declared = source.matches("\"uniform ").count() - source.matches("\"uniform sampler").count();
        let described = source.matches("SG_UNIFORMTYPE_").count();
        // Both renderers describe the sky uniforms from the shared header.
        let sky = SKY.matches("\"uniform ").count();
        match source {
            TERRAIN | ACTORS => assert_eq!(declared + sky, described),
            SKY => (),
            _ => assert_eq!(declared, described),
        }
    }
    assert_eq!(fields(SKY, "Fog"), ["float fog[4]"]);
    assert_eq!(fields(SKY, "LightCurve"), ["float curve[4]"]);
    assert!(TERRAIN.contains("const uint KINDS = \" GLSL_VALUE(MORK_BLOCK_KINDS) \"u;"));
    check_block("TerrainPlacement", TERRAIN, TERRAIN);
    check_block("TerrainLight", include_str!("../../../../client/src/terrain.h"), TERRAIN);
    check_block("ActorUniforms", ACTORS, ACTORS);
    check_block("ActorLighting", include_str!("../../../../client/src/actors_render.h"), ACTORS);
    for renderer in [TERRAIN, ACTORS] {
        check_block("SkyUniforms", SKY, renderer);
        check_block("CarriedUniforms", CARRIED, renderer);
    }
    check_block("BeamUniforms", BEAMS, TERRAIN);
}
