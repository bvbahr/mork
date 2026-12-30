//! The first pass (`validate::limits`): every count, length, coordinate, size and repeat of the format has a greatest
//! value, and the pass alone refuses more.

use std::collections::BTreeMap;

use mork_test_support::{thread_allocated_bytes, thread_allocations};

use super::tests::sample_json;
use super::validate::{CheckError, check_limits, check_voxels};
use super::*;
use crate::content::shared::parse_alone;
use crate::content::tests_support::{base_shared, test_shared};
use crate::world::buildings::CompiledLibrary;
use crate::world::buildings::trim::{TrimLibrary, TrimRefusal};
use crate::world::mesh::trim::TRIM_COLOURS;

const CABIN: &str = "mork.test:cabin";

/// The sample plan with every optional part of the format.
fn good() -> BuildingsContent {
    let mut content = parse_alone::<BuildingsContent>(&sample_json().to_string()).expect("the sample parses");
    content.trim_colours.insert("slate".into(), [1, 2, 3]);
    let cabin = cabin(&mut content);
    let colour = || "slate".to_owned();
    cabin.looks.get_mut("timber").expect("timber").trim = Some(TrimLook {
        slate: colour(),
        mended: colour(),
        boards: colour(),
        under: colour(),
        gutter: colour(),
        pane: colour(),
        pane_afar: colour(),
        frame: colour(),
        stone: colour(),
        shutter: colour(),
        tin: colour(),
        timber: colour(),
    });
    cabin.trim = Some(TrimDef { roof: true, windows: Some("window".into()), doors: true });
    cabin.porch = Some(PorchDef {
        door: "D".into(),
        before: 1,
        after: 1,
        posts: vec![0],
        height: 5,
        deck_role: "outer".into(),
        post_role: "outer".into(),
    });
    cabin.chimney = Some(ChimneyDef { side: Dir::Px, span: [2, 4], shoulder: 4, role: "outer".into() });
    content
}

fn cabin(content: &mut BuildingsContent) -> &mut BuildingPlan {
    content.plans.get_mut(CABIN).expect("the cabin")
}

fn text(length: usize) -> String {
    "n".repeat(length)
}

fn narrow<T: TryFrom<usize>>(value: usize) -> T {
    T::try_from(value).ok().expect("a case sets what its field holds")
}

/// Gives the value under `key` the name `name`.
fn rename<V>(map: &mut BTreeMap<String, V>, key: &str, name: String) {
    let value = map.remove(key).expect("the key to rename");
    map.insert(name, value);
}

/// Fills `map` with `count` copies of `value`.
fn fill<V: Clone>(map: &mut BTreeMap<String, V>, value: &V, count: usize) {
    *map = (0..count).map(|n| (format!("k{n:06}"), value.clone())).collect();
}

fn flat(content: &mut BuildingsContent) -> (&mut u8, &mut String, &mut BulkheadDef) {
    let RoofDef::Flat { parapet_height, parapet_role, bulkhead } =
        &mut cabin(content).layouts.get_mut("flat").expect("flat").roof
    else {
        panic!("the flat roof is flat")
    };
    (parapet_height, parapet_role, bulkhead.as_mut().expect("a bulkhead"))
}

struct Pitched<'a> {
    rise: &'a mut u8,
    run: &'a mut u8,
    overhang: &'a mut u8,
    roles: [&'a mut String; 3],
    windows: &'a mut BTreeMap<String, LoftWindowDef>,
}

fn pitched(content: &mut BuildingsContent) -> Pitched<'_> {
    let RoofDef::Pitched { rise, run, overhang, roof_role, gable_role, eave_role, loft_windows, .. } =
        &mut cabin(content).layouts.get_mut("pitched").expect("pitched").roof
    else {
        panic!("the pitched roof is pitched")
    };
    Pitched { rise, run, overhang, roles: [roof_role, gable_role, eave_role], windows: loft_windows }
}

fn window(content: &mut BuildingsContent) -> &mut LoftWindowDef {
    pitched(content).windows.get_mut("east").expect("east")
}

fn stretch(content: &mut BuildingsContent) -> &mut StretchBand {
    cabin(content).stretches.get_mut("mid").expect("mid")
}

fn letter<'a>(content: &'a mut BuildingsContent, key: &str) -> &'a mut LetterDef {
    cabin(content).letters.get_mut(key).expect("a letter")
}

fn porch(content: &mut BuildingsContent) -> &mut PorchDef {
    cabin(content).porch.as_mut().expect("a porch")
}

fn chimney(content: &mut BuildingsContent) -> &mut ChimneyDef {
    cabin(content).chimney.as_mut().expect("a chimney")
}

fn timber(content: &mut BuildingsContent) -> &mut LookDef {
    cabin(content).looks.get_mut("timber").expect("timber")
}

type Set = Box<dyn Fn(&mut BuildingsContent, usize)>;

/// One bounded thing of the format: where its refusal points, its limit, the greatest it can be set to, and how.
struct Case {
    spot: String,
    limit: usize,
    greatest: usize,
    set: Set,
}

fn case(spot: &str, limit: usize, greatest: usize, set: impl Fn(&mut BuildingsContent, usize) + 'static) -> Case {
    Case { spot: spot.replace('$', &text(32)), limit, greatest, set: Box::new(set) }
}

/// A name, of which the longest tried here is far over the limit and still quick.
fn name(spot: &str, set: impl Fn(&mut BuildingsContent, String) + 'static) -> Case {
    case(spot, MAX_BUILDING_NAME_BYTES, 100_000, move |c, n| set(c, text(n)))
}

/// A number held in a `u8`.
fn byte(spot: &str, limit: u8, set: impl Fn(&mut BuildingsContent, u8) + 'static) -> Case {
    case(spot, usize::from(limit), usize::from(u8::MAX), move |c, n| set(c, narrow(n)))
}

/// A number held in a `u16`.
fn short(spot: &str, limit: u16, set: impl Fn(&mut BuildingsContent, u16) + 'static) -> Case {
    case(spot, usize::from(limit), usize::from(u16::MAX), move |c, n| set(c, narrow(n)))
}

/// A list or map, of which the longest tried here is far over the limit and still quick.
fn count(spot: &str, limit: u32, set: impl Fn(&mut BuildingsContent, usize) + 'static) -> Case {
    let limit: usize = narrow(usize::try_from(limit).expect("a limit fits"));
    case(spot, limit, limit * 4 + 1000, set)
}

fn capacity(spot: &str, limit: u32, field: fn(&mut BuildingCapacities) -> &mut u32) -> Case {
    let limit = usize::try_from(limit).expect("a limit fits");
    let greatest = usize::try_from(u32::MAX).expect("a u32 fits");
    case(spot, limit, greatest, move |c, n| *field(&mut c.capacities) = narrow(n))
}

fn capacity_cases() -> Vec<Case> {
    vec![
        capacity("capacities.plans", MAX_BUILDING_PLANS, |c| &mut c.plans),
        capacity("capacities.storeys", MAX_BUILDING_TOTAL_STOREYS, |c| &mut c.storeys),
        capacity("capacities.layouts", MAX_BUILDING_LAYOUTS, |c| &mut c.layouts),
        capacity("capacities.looks", MAX_BUILDING_LOOKS, |c| &mut c.looks),
        capacity("capacities.letters_per_plan", MAX_BUILDING_LETTERS_PER_PLAN, |c| &mut c.letters_per_plan),
        short("capacities.max_footprint", MAX_BUILDING_FOOTPRINT, |c, n| c.capacities.max_footprint = n),
        byte("capacities.max_storeys", MAX_BUILDING_STOREYS, |c, n| c.capacities.max_storeys = n),
        capacity("capacities.max_doors", MAX_BUILDING_DOORS, |c| &mut c.max_doors),
        capacity("capacities.max_variants_per_plan", MAX_BUILDING_VARIANTS_PER_PLAN, |c| &mut c.max_variants_per_plan),
        capacity("capacities.max_placed_buildings", MAX_PLACED_BUILDINGS_LIMIT, |c| &mut c.max_placed_buildings),
    ]
}

/// Plans with nothing to walk, which share `count` of one kind of thing, `each` to a plan.
fn spread(
    content: &mut BuildingsContent,
    count: usize,
    each: usize,
    give: fn(&mut BuildingPlan, &BuildingPlan, usize),
) {
    let whole = cabin(content).clone();
    let mut bare = whole.clone();
    bare.storeys.clear();
    bare.layouts.clear();
    bare.looks.clear();
    content.plans.clear();
    for n in 0..count.div_ceil(each) {
        let mut plan = bare.clone();
        give(&mut plan, &whole, each.min(count - n * each));
        content.plans.insert(format!("mork.test:p{n:04}"), plan);
    }
}

fn set_cases() -> Vec<Case> {
    let colours = u32::try_from(TRIM_COLOURS).expect("few colours");
    vec![
        count("plans", MAX_BUILDING_PLANS, |c, n| {
            let mut bare = cabin(c).clone();
            bare.storeys.clear();
            bare.layouts.clear();
            bare.looks.clear();
            fill(&mut c.plans, &bare, n);
        }),
        count("trim_colours", colours, |c, n| fill(&mut c.trim_colours, &[0; 3], n)),
        name("trim_colours.$", |c, s| rename(&mut c.trim_colours, "slate", s)),
        case("storeys", usize::try_from(MAX_BUILDING_TOTAL_STOREYS).expect("a limit fits"), 10_000, |c, n| {
            spread(c, n, 64, |plan, whole, n| fill(&mut plan.storeys, &whole.storeys["bh"], n));
        }),
        count("layouts", MAX_BUILDING_LAYOUTS, |c, n| {
            spread(c, n, 40, |plan, whole, n| fill(&mut plan.layouts, &whole.layouts["flat"], n));
        }),
        count("looks", MAX_BUILDING_LOOKS, |c, n| {
            spread(c, n, 40, |plan, whole, n| fill(&mut plan.looks, &whole.looks["timber"], n));
        }),
        name("key", |c, s| rename(&mut c.plans, CABIN, s)),
    ]
}

fn plan_cases() -> Vec<Case> {
    vec![
        short("width", MAX_BUILDING_FOOTPRINT, |c, n| cabin(c).width = n),
        short("depth", MAX_BUILDING_FOOTPRINT, |c, n| cabin(c).depth = n),
        byte("storey_height", MAX_BUILDING_STOREY_HEIGHT, |c, n| cabin(c).storey_height = n),
        // The two go down together, as far as the highest building goes up: the sample's foundation is 4 deep.
        byte("foundation.max_depth", 252, |c, n| cabin(c).slab.depth = n),
        name("slab.role", |c, s| cabin(c).slab.role = s),
        byte("foundation.max_depth", 254, |c, n| (cabin(c).slab.depth, cabin(c).foundation.max_depth) = (2, n)),
        name("foundation.role", |c, s| cabin(c).foundation.role = s),
        count("stretches", MAX_BUILDING_STRETCH_BANDS, |c, n| {
            let band = stretch(c).clone();
            fill(&mut cabin(c).stretches, &band, n);
        }),
        name("stretches.$", |c, s| rename(&mut cabin(c).stretches, "mid", s)),
        short("stretches.mid.from", MAX_BUILDING_FOOTPRINT, |c, n| stretch(c).from = n),
        short("stretches.mid.width", MAX_BUILDING_FOOTPRINT, |c, n| stretch(c).width = n),
        short("stretches.mid.min_repeats", MAX_BUILDING_STRETCH_REPEATS, |c, n| stretch(c).min_repeats = n),
        short("stretches.mid.max_repeats", MAX_BUILDING_STRETCH_REPEATS, |c, n| {
            // Both directions of the longest band are more variants than a plan may have.
            cabin(c).allow_mirror = false;
            stretch(c).max_repeats = n;
        }),
        name("storeys.$", |c, s| rename(&mut cabin(c).storeys, "bh", s)),
        count("storeys.bh.rows", u32::from(MAX_BUILDING_FOOTPRINT), |c, n| {
            cabin(c).storeys.get_mut("bh").expect("bh").rows = vec!["#".into(); n];
        }),
        case("storeys.bh.row", usize::from(MAX_BUILDING_FOOTPRINT), 100_000, |c, n| {
            cabin(c).storeys.get_mut("bh").expect("bh").rows[0] = "#".repeat(n);
        }),
        name("trim.windows", |c, s| cabin(c).trim.as_mut().expect("trim").windows = Some(s)),
    ]
}

fn bands(content: &mut BuildingsContent) -> &mut Vec<Band> {
    let LetterDef::Column { bands } = letter(content, "#") else { panic!("a column") };
    bands
}

fn letter_cases() -> Vec<Case> {
    vec![
        count("letters", MAX_BUILDING_LETTERS_PER_PLAN, |c, n| {
            let def = letter(c, ".").clone();
            fill(&mut cabin(c).letters, &def, n);
        }),
        name("letters.$", |c, s| rename(&mut cabin(c).letters, "#", s)),
        count("letters.#.bands", MAX_BUILDING_BANDS, |c, n| {
            let band = bands(c)[0].clone();
            *bands(c) = vec![band; n];
        }),
        byte("letters.#.bands", MAX_BUILDING_STOREY_HEIGHT, |c, n| bands(c)[0].from = n),
        byte("letters.#.bands", MAX_BUILDING_STOREY_HEIGHT, |c, n| bands(c)[0].to = n),
        name("letters.#.bands", |c, s| bands(c)[0].role = s),
        byte("letters.D.height", MAX_BUILDING_STOREY_HEIGHT, |c, n| {
            let LetterDef::Door { height, .. } = letter(c, "D") else { panic!("a door") };
            *height = n;
        }),
        name("letters.D.role", |c, s| {
            let LetterDef::Door { role, .. } = letter(c, "D") else { panic!("a door") };
            *role = s;
        }),
        count("letters.D.above", MAX_BUILDING_BANDS, |c, n| {
            let LetterDef::Door { above, .. } = letter(c, "D") else { panic!("a door") };
            *above = vec![above[0].clone(); n];
        }),
        byte("letters.G.height", MAX_BUILDING_STOREY_HEIGHT, |c, n| {
            let LetterDef::Gate { height, .. } = letter(c, "G") else { panic!("a gate") };
            *height = n;
        }),
        count("letters.G.above", MAX_BUILDING_BANDS, |c, n| {
            let LetterDef::Gate { above, .. } = letter(c, "G") else { panic!("a gate") };
            *above = vec![above[0].clone(); n];
        }),
        byte("letters.1.rise", MAX_BUILDING_STOREY_HEIGHT, |c, n| {
            let LetterDef::Stair { rise, .. } = letter(c, "1") else { panic!("a stair") };
            *rise = n;
        }),
        name("letters.1.role", |c, s| {
            let LetterDef::Stair { role, .. } = letter(c, "1") else { panic!("a stair") };
            *role = s;
        }),
        name("letters.L.role", |c, s| {
            let LetterDef::Ladder { role, .. } = letter(c, "L") else { panic!("a ladder") };
            *role = s;
        }),
    ]
}

fn layout_cases() -> Vec<Case> {
    let storeys = |c: &mut BuildingsContent| cabin(c).layouts.get_mut("flat").expect("flat").storeys.clone();
    vec![
        count("layouts", MAX_BUILDING_LAYOUTS, |c, n| {
            let layout = cabin(c).layouts["flat"].clone();
            fill(&mut cabin(c).layouts, &layout, n);
        }),
        name("layouts.$", |c, s| rename(&mut cabin(c).layouts, "flat", s)),
        count("layouts.flat.storeys", u32::from(MAX_BUILDING_STOREYS), move |c, n| {
            let ground = storeys(c)[0].clone();
            cabin(c).layouts.get_mut("flat").expect("flat").storeys = vec![ground; n];
        }),
        name("layouts.flat.storeys", |c, s| cabin(c).layouts.get_mut("flat").expect("flat").storeys[0] = s),
        byte("flat.roof.parapet_height", MAX_BUILDING_STOREY_HEIGHT, |c, n| *flat(c).0 = n),
        name("flat.roof.parapet_role", |c, s| *flat(c).1 = s),
        short("flat.roof.bulkhead.x", MAX_BUILDING_FOOTPRINT, |c, n| flat(c).2.x = n),
        short("flat.roof.bulkhead.z", MAX_BUILDING_FOOTPRINT, |c, n| flat(c).2.z = n),
        name("flat.roof.bulkhead.storey", |c, s| flat(c).2.storey = s),
        byte("pitched.roof.rise", MAX_BUILDING_STOREY_HEIGHT, |c, n| *pitched(c).rise = n),
        byte("pitched.roof.run", MAX_BUILDING_STOREY_HEIGHT, |c, n| *pitched(c).run = n),
        case("pitched.roof.overhang", usize::from(MAX_BUILDING_FOOTPRINT), usize::from(u8::MAX), |c, n| {
            *pitched(c).overhang = narrow(n);
        }),
        name("pitched.roof.roof_role", |c, s| *pitched(c).roles[0] = s),
        name("pitched.roof.gable_role", |c, s| *pitched(c).roles[1] = s),
        name("pitched.roof.eave_role", |c, s| *pitched(c).roles[2] = s),
        count("pitched.roof.loft_windows", MAX_BUILDING_LOFT_WINDOWS, |c, n| {
            let def = window(c).clone();
            fill(pitched(c).windows, &def, n);
        }),
        name("pitched.loft_windows.$", |c, s| rename(pitched(c).windows, "east", s)),
        short("pitched.loft_windows.east.span", MAX_BUILDING_FOOTPRINT, |c, n| window(c).span[0] = n),
        short("pitched.loft_windows.east.span", MAX_BUILDING_FOOTPRINT, |c, n| window(c).span[1] = n),
        byte("pitched.loft_windows.east.dy", MAX_BUILDING_LOFT_HEIGHT, |c, n| window(c).dy[0] = n),
        byte("pitched.loft_windows.east.dy", MAX_BUILDING_LOFT_HEIGHT, |c, n| window(c).dy[1] = n),
        name("pitched.loft_windows.east.role", |c, s| window(c).role = s),
        name("pitched.loft_windows.east.sill_role", |c, s| window(c).sill_role = Some(s)),
    ]
}

fn look_cases() -> Vec<Case> {
    let mut cases = vec![
        count("looks", MAX_BUILDING_LOOKS, |c, n| {
            let look = timber(c).clone();
            // Both directions of so many looks are more variants than a plan may have.
            cabin(c).allow_mirror = false;
            fill(&mut cabin(c).looks, &look, n);
        }),
        name("looks.$", |c, s| rename(&mut cabin(c).looks, "timber", s)),
        count("looks.timber.blocks", MAX_BUILDING_ROLES, |c, n| fill(&mut timber(c).blocks, &"b".into(), n)),
        name("looks.timber.blocks", |c, s| rename(&mut timber(c).blocks, "outer", s)),
        name("looks.timber.blocks", |c, s| {
            timber(c).blocks.insert("outer".into(), s);
        }),
    ];
    let colours: [fn(&mut TrimLook) -> &mut String; 12] = [
        |t| &mut t.slate,
        |t| &mut t.mended,
        |t| &mut t.boards,
        |t| &mut t.under,
        |t| &mut t.gutter,
        |t| &mut t.pane,
        |t| &mut t.pane_afar,
        |t| &mut t.frame,
        |t| &mut t.stone,
        |t| &mut t.shutter,
        |t| &mut t.tin,
        |t| &mut t.timber,
    ];
    cases
        .extend(colours.map(|colour| {
            name("looks.timber.trim", move |c, s| *colour(timber(c).trim.as_mut().expect("a trim")) = s)
        }));
    cases
}

fn outwork_cases() -> Vec<Case> {
    let height = MAX_BUILDING_STOREY_HEIGHT;
    vec![
        name("porch.door", |c, s| porch(c).door = s),
        short("porch.before", MAX_PORCH_WIDTH, |c, n| porch(c).before = n),
        short("porch.after", MAX_PORCH_WIDTH, |c, n| porch(c).after = n),
        count("porch.posts", u32::from(MAX_PORCH_WIDTH), |c, n| porch(c).posts = vec![0; n]),
        short("porch.posts", MAX_PORCH_WIDTH, |c, n| porch(c).posts = vec![n]),
        byte("porch.height", height, |c, n| porch(c).height = n),
        name("porch.deck_role", |c, s| porch(c).deck_role = s),
        name("porch.post_role", |c, s| porch(c).post_role = s),
        short("chimney.span", MAX_BUILDING_FOOTPRINT, |c, n| chimney(c).span[0] = n),
        short("chimney.span", MAX_BUILDING_FOOTPRINT, |c, n| chimney(c).span[1] = n),
        short("chimney.shoulder", MAX_BUILDING_HEIGHT, |c, n| chimney(c).shoulder = n),
        name("chimney.role", |c, s| chimney(c).role = s),
    ]
}

fn all_cases() -> Vec<Case> {
    [capacity_cases(), set_cases(), plan_cases(), letter_cases(), layout_cases(), look_cases(), outwork_cases()]
        .into_iter()
        .flatten()
        .collect()
}

fn with(case: &Case, value: usize) -> Result<(), CheckError> {
    let mut content = good();
    (case.set)(&mut content, value);
    check_limits(&content)
}

#[test]
fn a_value_at_its_limit_passes() {
    check_limits(&good()).expect("the good file passes");
    for case in all_cases() {
        let passed = with(&case, case.limit);
        assert!(passed.is_ok(), "{} at {}: {passed:?}", case.spot, case.limit);
    }
}

#[test]
fn one_over_a_limit_and_the_greatest_value_are_refused() {
    for case in all_cases() {
        for value in [case.limit + 1, case.greatest] {
            let fault = with(&case, value).expect_err(&case.spot);
            assert_eq!((fault.code, fault.spot.as_str()), ("C00", case.spot.as_str()), "at {value}: {fault}");
            assert!(fault.to_string().len() < 300, "{fault}");
        }
    }
}

/// Both ways in refuse with the pass's fault and nothing else: nothing after it has looked at the file.
#[test]
fn both_ways_in_stop_at_the_first_pass() {
    let faults: [fn(&mut BuildingsContent); 3] = [
        |c| cabin(c).storeys.get_mut("bh").expect("bh").rows = vec!["#".repeat(2000); 100],
        |c| window(c).span = [2, u16::MAX - 1],
        |c| rename(&mut cabin(c).stretches, "mid", text(200_000)),
    ];
    for change in faults {
        let mut content = good();
        change(&mut content);
        // Faults that the later checks would report.
        content.capacities.plans = 0;
        cabin(&mut content).width = 7;
        let all = validate_all(&content, &test_shared().blocks).expect_err("refused");
        assert_eq!((all.len(), all[0].code), (1, "C00"), "{all:?}");
        let loaded = crate::content::Content::validate(&content).expect_err("refused");
        assert_eq!(loaded, all[0].to_string());
    }
}

#[test]
fn a_long_name_is_cut_at_a_character() {
    let mut content = good();
    rename(&mut content.plans, CABIN, "é€".repeat(1000));
    let fault = check_limits(&content).expect_err("refused");
    // Six pairs are 30 bytes, and the next letter is the two that fit.
    assert_eq!(fault.plan, format!("{}é", "é€".repeat(6)));
}

#[test]
fn too_many_variants_are_refused() {
    let mut content = good();
    let band = StretchBand { max_repeats: 5, ..stretch(&mut content).clone() };
    fill(&mut cabin(&mut content).stretches, &band, 3);
    // 2 layouts, 1 look, 2 mirrors, 4 turns and 6 lengths of each of 3 bands.
    let fault = check_limits(&content).expect_err("refused");
    assert_eq!((fault.code, fault.spot.as_str()), ("C00", "variants"), "{fault}");
}

#[test]
fn values_that_are_each_legal_and_multiply_past_the_work_of_a_file_are_refused() {
    let mut content = good();
    let house = cabin(&mut content);
    (house.width, house.depth, house.allow_mirror) = (MAX_BUILDING_FOOTPRINT, MAX_BUILDING_FOOTPRINT, false);
    house.stretches.clear();
    let (layout, look) = (house.layouts["flat"].clone(), house.looks["timber"].clone());
    fill(&mut house.layouts, &layout, 16);
    fill(&mut house.looks, &look, 16);
    let fault = check_limits(&content).expect_err("refused");
    assert_eq!((fault.code, fault.spot.as_str()), ("C00", "check"), "{fault}");
}

/// What we ship is far under the work a file may ask for, so a plan or a look more never meets the limit.
#[test]
fn our_sets_leave_the_work_of_a_file_room_to_grow() {
    for shared in [test_shared(), &base_shared()] {
        let voxels = check_voxels(shared.buildings());
        assert!(voxels * 16 < MAX_BUILDING_CHECK_VOXELS, "{voxels} voxels");
    }
}

/// The bytes and allocations of the pass over `content`, which refuses it.
fn cost_of_refusing(content: &BuildingsContent) -> (u64, u64) {
    let (bytes, allocations) = (thread_allocated_bytes(), thread_allocations());
    let fault = check_limits(content);
    let cost = (thread_allocated_bytes() - bytes, thread_allocations() - allocations);
    assert!(fault.is_err());
    cost
}

/// The values that stand at the edge of what a plan may say, where no single limit of the pass is what holds them.
#[test]
fn the_deepest_ground_and_every_grid_of_a_file_in_one_plan_pass() {
    for (slab, foundation) in [(255, 1), (1, 255)] {
        let mut content = good();
        (cabin(&mut content).slab.depth, cabin(&mut content).foundation.max_depth) = (slab, foundation);
        check_limits(&content).expect("they go no further down than a building goes up");
    }
    let mut content = good();
    let grid = cabin(&mut content).storeys["bh"].clone();
    fill(&mut cabin(&mut content).storeys, &grid, narrow(usize::try_from(MAX_BUILDING_TOTAL_STOREYS).expect("fits")));
    check_limits(&content).expect("one plan may draw them all");
}

#[test]
fn a_file_that_passes_costs_the_pass_no_allocation() {
    let content = good();
    let allocations = thread_allocations();
    check_limits(&content).expect("the good file passes");
    assert_eq!(thread_allocations(), allocations);
}

#[test]
fn a_refusal_costs_the_same_however_large_the_value() {
    for case in all_cases() {
        let [(little, little_count), (much, much_count)] = [case.limit + 1, case.greatest].map(|value| {
            let mut content = good();
            (case.set)(&mut content, value);
            cost_of_refusing(&content)
        });
        assert!(little < 2000 && much < 2000, "{}: {little} and {much} bytes", case.spot);
        assert!(much_count <= little_count + 1, "{}: {little_count} and {much_count} allocations", case.spot);
    }
}

/// A square room of four storeys whose three walls have a pane every `apart` blocks, along them and up.
fn all_windows(apart: usize) -> BuildingsContent {
    let (width, height, storeys) = (32, 16, 4);
    let mut content = good();
    content.capacities.max_footprint = width;
    content.capacities.max_storeys = storeys;
    let cabin = cabin(&mut content);
    (cabin.width, cabin.depth, cabin.storey_height) = (width, width, height);
    (cabin.stretches, cabin.porch, cabin.chimney) = (BTreeMap::new(), None, None);
    let band = |from, to, role: &str| Band { from, to, role: role.to_owned() };
    let is_pane = |at: u8| usize::from(at) % apart == 1;
    let panes = |y| band(y, y + 1, if is_pane(y) { "window" } else { "outer" });
    cabin.letters.retain(|key, _| key == "." || key == "D");
    cabin.letters.insert("#".to_owned(), LetterDef::Column { bands: vec![band(0, height, "outer")] });
    cabin.letters.insert("W".to_owned(), LetterDef::Column { bands: (0..height).map(panes).collect() });
    if let Some(LetterDef::Door { above, .. }) = cabin.letters.get_mut("D") {
        above[0].to = height;
    }
    let width = usize::from(width);
    let row = |z: usize| -> String {
        let cell = |x: usize| {
            let is_side = x == 0 || x + 1 == width;
            match (z, x) {
                (0, x) if !is_side && x % apart == 1 => 'W',
                (z, _) if is_side && z % apart == 1 && z + 1 < width => 'W',
                (z, 15 | 16) if z + 1 == width => 'D',
                (z, _) if is_side || z == 0 || z + 1 == width => '#',
                _ => '.',
            }
        };
        (0..width).map(cell).collect()
    };
    cabin.storeys = BTreeMap::from([("ground".to_owned(), StoreyDef { rows: (0..width).map(row).collect() })]);
    let roof = RoofDef::Flat { parapet_height: 2, parapet_role: "outer".to_owned(), bulkhead: None };
    let layout = LayoutDef { weight: 1, storeys: vec!["ground".to_owned(); usize::from(storeys)], roof };
    cabin.layouts = BTreeMap::from([("flat".to_owned(), layout)]);
    content
}

#[test]
fn trim_is_laid_no_further_than_its_library_has_room_for() {
    let blocks = &test_shared().blocks;
    let lay = |content: &BuildingsContent, max_bytes| {
        TrimLibrary::try_compile(content, blocks, &CompiledLibrary::compile(content, blocks), max_bytes)
    };

    // Its trim is some megabytes, and the refusal asks for little more than the room it had.
    let (content, max_bytes) = (all_windows(2), 256 << 10);
    let library = CompiledLibrary::compile(&content, blocks);
    let asked = thread_allocated_bytes();
    let refused = TrimLibrary::try_compile(&content, blocks, &library, max_bytes).expect_err("it does not fit");
    let asked = thread_allocated_bytes() - asked;
    assert!(asked < 8 * max_bytes as u64, "{asked} bytes asked for");
    let (name, TrimRefusal::Memory(used)) = refused else { panic!("{refused:?}") };
    assert_eq!(name, CABIN);
    assert!(used > max_bytes && used < 2 * max_bytes, "{used} bytes");

    // What has room is the same trim, and one byte less has no room for it.
    let content = all_windows(5);
    let all = lay(&content, usize::MAX).expect("it fits");
    let whole = all.memory_bytes();
    let exact = lay(&content, whole).expect("it fits");
    assert_eq!(format!("{exact:?}"), format!("{all:?}"));
    assert!(matches!(lay(&content, whole - 1), Err((_, TrimRefusal::Memory(_)))));
}
