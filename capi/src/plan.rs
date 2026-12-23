//! The session's view distance, decided before the join (D-VJ4AJBXXRDPTBKNA): the farthest of content's offers that
//! the server lets the client see and the client's memory and GPU hold.

use std::fmt;

use mork_core::content::{ExtentContent, MorkExtent, MorkSessionTuning, MorkViewOffers, ViewDistanceContent};
use mork_core::protocol::MorkDeclineDetail;
use mork_core::replica::{MorkViewDistance, MorkViewDistanceMetres};
use mork_core::session::{BLOCK_ALIGNMENT, MorkSessionSpec};
use mork_core::shared::DeclineDetails;
use mork_core::view_choice::ViewChoice;

use crate::actors::Drawn;
use crate::settings::{MORK_COARSE_LEVELS, MORK_MAX_COARSE_OPTIONS, MORK_MAX_FOG_OPTIONS, MORK_MAX_VIEW_OFFERS};
use crate::state::{MorkFootprint, MorkResult};

/// What the client's machine gives a session, and what the client draws.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkSessionLimits {
    /// The memory the session block and the client's own bytes of the session may take together.
    pub allowance_bytes: u64,
    /// What the client holds of its own for each mesh page and each resident chunk of a session.
    pub client_bytes_per_page: u32,
    pub client_bytes_per_chunk: u32,
    /// What the client is yet to hold of its own for each slot of the actors' table, and for the loaded kinds as a
    /// whole: counted of a session that draws actors. Both 0 once it holds them, as what the allowance leaves is short
    /// of them already.
    pub client_bytes_per_actor: u32,
    pub client_bytes_of_kinds: u64,
    /// The most mesh pages one GPU buffer holds.
    pub gpu_mesh_pages: u32,
    /// The shortest view distance on the ground the client can use: `MIN_RENDERED_VIEW_METRES` for a window, 0 for a
    /// client that draws nothing.
    pub least_horizontal_m: u32,
}

/// What kept a session's view distance under the player's.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MorkViewBound {
    #[default]
    Nothing = 0,
    Server = 1,
    Memory = 2,
    Gpu = 3,
}

impl MorkViewBound {
    /// The bound as a profile names it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Server => "server",
            Self::Memory => "memory",
            Self::Gpu => "gpu",
        }
    }
}

/// A session that fits.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkSessionPlan {
    /// The spec, sized for the finest coarse option.
    pub spec: MorkSessionSpec,
    /// What the session block must be like, and the bytes of it that the actors take.
    pub footprint: MorkFootprint,
    pub actors_bytes: usize,
    /// The slots of the actors' table, what the client holds of its own for them is sized by; 0 for a session that
    /// draws none.
    pub actor_slots: u32,
    /// The view distance the session starts with, at the player's coarse option, in metres and in chunks.
    pub view: MorkViewDistanceMetres,
    pub view_chunks: MorkViewDistance,
    pub bound: MorkViewBound,
}

/// Why there is no plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(clippy::large_enum_variant, reason = "the details are held by value, as the core allocates none")]
pub enum Unplanned {
    /// Not even the shortest view distance offered fits: what bound it, and by how much.
    NothingFits(MorkViewBound, DeclineDetails),
    /// The sizing itself failed.
    Call(MorkResult),
}

/// Walks the offers from the player's down, each clamped to what the `server` lets a client see, and takes the first
/// that fits `limits`, `footprint` being a session block's bytes.
#[expect(clippy::result_large_err, reason = "the detail is returned by value, as the core allocates none")]
pub fn plan(
    offers: &MorkViewOffers,
    choice: &ViewChoice,
    tuning: &MorkSessionTuning,
    server: ExtentContent,
    announced_actors: u32,
    limits: &MorkSessionLimits,
    footprint: impl Fn(&MorkSessionSpec) -> Result<usize, MorkResult>,
) -> Result<MorkSessionPlan, Unplanned> {
    let player = choice.distance;
    let clamped = |offer: ExtentContent| offer.within(server);
    let ExtentContent { horizontal_m: sees_h, vertical_m: sees_v } = server;
    // What kept the last offer tried out, and the words for it if it was the shortest.
    let mut kept_out = None;
    for offer in offers.distances().rev().filter(|offer| offer.horizontal_m <= player.horizontal_m) {
        let seen = clamped(offer);
        let ExtentContent { horizontal_m: h, vertical_m: v } = seen;
        if h < limits.least_horizontal_m {
            // Only the server clamps an offer under the least, and it clamps every shorter one there too.
            return Err(Unplanned::NothingFits(
                MorkViewBound::Server,
                DeclineDetails::alike(MorkDeclineDetail::of(format_args!(
                    "the view distance: the server sees {sees_h} m by {sees_v} m, under the {} m on the ground this client \
                 draws at the least",
                    limits.least_horizontal_m
                ))),
            ));
        }
        // The server is told the need and which limit it passed; the limit's amount is this computer's own.
        let short = |takes: fmt::Arguments<'_>, past_logged: fmt::Arguments<'_>, past_told: &str| {
            let said = |past: fmt::Arguments<'_>| {
                MorkDeclineDetail::of(format_args!(
                    "the view distance: {h} m by {v} m takes {takes}, {past}; the server sees {sees_h} m by {sees_v} m"
                ))
            };
            DeclineDetails { logged: said(past_logged), told: said(format_args!("{past_told}")) }
        };
        let spec = tuning.session(&ViewDistanceContent::at(seen, offers.finest_coarse()));
        if spec.mesh_pages > limits.gpu_mesh_pages {
            kept_out = Some((
                MorkViewBound::Gpu,
                short(
                    format_args!("{} mesh pages", spec.mesh_pages),
                    format_args!("past the GPU's {}", limits.gpu_mesh_pages),
                    "more than this client's GPU holds",
                ),
            ));
            continue;
        }
        let bytes = footprint(&spec).map_err(Unplanned::Call)?;
        let drawn = Drawn::of(&spec, announced_actors).map_err(Unplanned::Call)?;
        let actor_slots = drawn.map_or(0, Drawn::slots);
        let actors_own = drawn.map_or(0, |drawn| {
            limits
                .client_bytes_of_kinds
                .saturating_add(u64::from(drawn.slots()) * u64::from(limits.client_bytes_per_actor))
        });
        let own = (u64::from(spec.mesh_pages) * u64::from(limits.client_bytes_per_page)
            + u64::from(spec.resident_chunks) * u64::from(limits.client_bytes_per_chunk))
        .saturating_add(actors_own);
        let needed = own.saturating_add(bytes as u64);
        if needed > limits.allowance_bytes {
            kept_out = Some((
                MorkViewBound::Memory,
                short(
                    format_args!("{needed} bytes"),
                    format_args!("past the allowance of {}", limits.allowance_bytes),
                    "more than this client's memory allowance",
                ),
            ));
            continue;
        }
        let without_actors =
            footprint(&MorkSessionSpec { actors: 0, remote_actors: 0, ..spec }).map_err(Unplanned::Call)?;
        let bound = match kept_out {
            Some((bound, _)) if seen != clamped(player) => bound,
            _ if seen != player => MorkViewBound::Server,
            _ => MorkViewBound::Nothing,
        };
        let view = ViewDistanceContent::at(seen, choice.coarse);
        return Ok(MorkSessionPlan {
            spec,
            footprint: MorkFootprint { bytes, alignment: BLOCK_ALIGNMENT },
            actors_bytes: bytes - without_actors,
            actor_slots,
            view,
            view_chunks: view.in_chunks(),
            bound,
        });
    }
    let (bound, why) = kept_out.expect("the player's view distance is one of the offers");
    Err(Unplanned::NothingFits(bound, why))
}

/// One view distance offered, and what a join would make of it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkViewOffer {
    /// The offer, as content states it.
    pub asked: MorkExtent,
    /// The view distance a join would hold for it; zero when a join would hold none.
    pub had: MorkExtent,
    /// What keeps `had` under the offer. An offer can be had, and picked, when this is `Nothing`.
    pub bound: MorkViewBound,
    /// 1 when `had` is farther, on either axis, than the session sees, so that having it takes a rejoin.
    pub rejoin: u8,
}

/// The player's choice of view and the offers it is of, each list in content's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkViewChoices {
    pub distances: [MorkViewOffer; MORK_MAX_VIEW_OFFERS],
    /// Where each coarse option's steps begin, in metres, at the view distance in use.
    pub coarse_beyond: [[u32; MORK_COARSE_LEVELS]; MORK_MAX_COARSE_OPTIONS],
    /// Where the fog begins with each option, in metres, at the view distance in use.
    pub fog_from_m: [f32; MORK_MAX_FOG_OPTIONS],
    pub distance_count: u32,
    pub coarse_count: u32,
    pub fog_count: u32,
    /// The player's choice in each list.
    pub distance: u32,
    pub coarse: u32,
    pub fog: u32,
    /// 1 when having the chosen view distance takes a rejoin.
    pub rejoin_owed: u8,
}

/// What a join would make of each view distance offered, by the offers' places.
pub type Verdicts = [(MorkExtent, MorkViewBound); MORK_MAX_VIEW_OFFERS];

fn extent(view: ExtentContent) -> MorkExtent {
    MorkExtent { horizontal_m: view.horizontal_m, vertical_m: view.vertical_m }
}

/// Every offer as it stands before a server has been planned for: itself.
#[must_use]
pub fn unplanned(offers: &MorkViewOffers) -> Verdicts {
    let mut verdicts = [(MorkExtent::default(), MorkViewBound::Nothing); MORK_MAX_VIEW_OFFERS];
    for (verdict, offer) in verdicts.iter_mut().zip(offers.distances()) {
        verdict.0 = extent(offer);
    }
    verdicts
}

/// Runs the join's plan on each view distance offered, so that the pane and a join never disagree.
#[must_use]
pub fn verdicts(
    offers: &MorkViewOffers,
    choice: &ViewChoice,
    tuning: &MorkSessionTuning,
    server: ExtentContent,
    announced_actors: u32,
    limits: &MorkSessionLimits,
    footprint: impl Fn(&MorkSessionSpec) -> Result<usize, MorkResult>,
) -> Verdicts {
    let mut verdicts = unplanned(offers);
    for (verdict, distance) in verdicts.iter_mut().zip(offers.distances()) {
        let asked = ViewChoice { distance, ..*choice };
        *verdict = match plan(offers, &asked, tuning, server, announced_actors, limits, &footprint) {
            Ok(plan) => (MorkExtent { horizontal_m: plan.view.horizontal, vertical_m: plan.view.vertical }, plan.bound),
            Err(Unplanned::NothingFits(bound, _)) => (MorkExtent::default(), bound),
            // A session past what can be sized is past the memory.
            Err(Unplanned::Call(_)) => (MorkExtent::default(), MorkViewBound::Memory),
        };
    }
    verdicts
}

/// The choices as the view shows them, in a session that sees `session`, or before any, with `seen` in use.
#[must_use]
pub fn choices(
    offers: &MorkViewOffers,
    choice: &ViewChoice,
    verdicts: &Verdicts,
    session: Option<ExtentContent>,
    seen: &MorkViewDistanceMetres,
) -> MorkViewChoices {
    let place = |found: Option<usize>| u32::try_from(found.expect("the choice is offered")).expect("a list of a few");
    let mut shown = MorkViewChoices {
        distance_count: offers.distance_count,
        coarse_count: offers.coarse_count,
        fog_count: offers.fog_count,
        distance: place(offers.distances().position(|offer| offer == choice.distance)),
        coarse: place(offers.coarse().iter().position(|&shares| choice.is_coarse(shares))),
        fog: place(offers.fog_starts().iter().position(|&start| choice.is_fog(start))),
        ..MorkViewChoices::default()
    };
    for ((shown, asked), &(had, bound)) in shown.distances.iter_mut().zip(offers.distances()).zip(verdicts) {
        let farther = session
            .is_some_and(|session| had.horizontal_m > session.horizontal_m || had.vertical_m > session.vertical_m);
        *shown = MorkViewOffer { asked: extent(asked), had, bound, rejoin: u8::from(farther) };
    }
    let in_use = ExtentContent { horizontal_m: seen.horizontal, vertical_m: seen.vertical };
    for (shown, &coarse) in shown.coarse_beyond.iter_mut().zip(offers.coarse()) {
        *shown = ViewDistanceContent::at(in_use, coarse).coarse_beyond;
    }
    for (shown, &start) in shown.fog_from_m.iter_mut().zip(offers.fog_starts()) {
        *shown = ViewChoice { fog_start: start, ..*choice }.fog_start_m(seen.horizontal);
    }
    shown.rejoin_owed = shown.distances[shown.distance as usize].rejoin;
    shown
}

#[cfg(test)]
mod tests {
    use mork_core::session;

    use super::*;

    const fn view(horizontal_m: u32, vertical_m: u32) -> ExtentContent {
        ExtentContent { horizontal_m, vertical_m }
    }

    /// The default coarse option and the two beside it.
    const COARSE: [[f64; 2]; 3] = [[0.375, 0.625], [0.5625, 0.75], [0.75, 0.875]];

    /// Content offering 64, 128 and 184 m, a player at `player`.
    fn views(player: ExtentContent) -> (MorkViewOffers, ViewChoice) {
        let offers = MorkViewOffers::of(&ViewDistanceContent {
            offers: vec![view(64, 48), view(128, 96), view(184, 96)],
            default: player,
            coarse: COARSE.to_vec(),
            default_coarse: COARSE[1],
            fog_starts: vec![0.625],
            default_fog_start: 0.625,
        });
        let choice = ViewChoice::default_of(&offers);
        (offers, choice)
    }

    fn tuning() -> MorkSessionTuning {
        MorkSessionTuning {
            spare_slots: 64,
            actors: 2,
            remote_actors: 3,
            predicted_builds: 8,
            predicted_slots: 54,
            mesh_pages_per_column: [72, 21, 13],
        }
    }

    /// A machine that limits nothing, with a window.
    const AMPLE: MorkSessionLimits = MorkSessionLimits {
        allowance_bytes: u64::MAX,
        client_bytes_per_page: 0,
        client_bytes_per_chunk: 0,
        client_bytes_per_actor: 0,
        client_bytes_of_kinds: 0,
        gpu_mesh_pages: u32::MAX,
        least_horizontal_m: 8,
    };

    /// The world's block, and 100 bytes an actor in place of the actors' table.
    fn footprint(spec: &MorkSessionSpec) -> Result<usize, MorkResult> {
        let actors = (spec.actors + spec.remote_actors) as usize * 100;
        Ok(session::footprint(spec).ok_or(MorkResult::BadArgument)? + actors)
    }

    #[expect(clippy::result_large_err, reason = "`plan`'s own result")]
    fn planned(server: ExtentContent, limits: MorkSessionLimits) -> Result<MorkSessionPlan, Unplanned> {
        let (offers, choice) = views(view(128, 96));
        plan(&offers, &choice, &tuning(), server, u32::MAX, &limits, footprint)
    }

    /// The session block's spec of `seen`, at the finest option.
    fn sized(seen: ExtentContent) -> MorkSessionSpec {
        tuning().session(&ViewDistanceContent::at(seen, COARSE[2]))
    }

    /// The offer a plan settled on, and what bound it.
    fn taken(plan: &MorkSessionPlan) -> (ExtentContent, MorkViewBound) {
        (view(plan.view.horizontal, plan.view.vertical), plan.bound)
    }

    /// What is logged and what the server is told of a plan that found nothing.
    fn nothing_fits(result: &Result<MorkSessionPlan, Unplanned>) -> [String; 2] {
        match result {
            Err(Unplanned::NothingFits(_, details)) => [details.logged, details.told].map(|d| d.text().to_owned()),
            other => panic!("expected nothing to fit, got {other:?}"),
        }
    }

    const ALL: ExtentContent = view(184, 96);

    #[test]
    fn the_players_view_distance_is_planned_and_no_farther_offer() {
        let plan = planned(ALL, AMPLE).expect("fits");
        assert_eq!(taken(&plan), (view(128, 96), MorkViewBound::Nothing));
        assert_eq!(plan.spec, sized(view(128, 96)));
        assert_eq!(plan.view.coarse_beyond, [72, 96], "the player's coarse option");
        assert_eq!((plan.footprint.bytes, plan.actors_bytes), (footprint(&plan.spec).expect("sized"), 500));
        assert_eq!(plan.view_chunks, plan.view.in_chunks());
    }

    #[test]
    fn the_server_shortens_either_way_on_its_own() {
        for (server, seen) in [(view(96, 200), view(96, 96)), (view(200, 48), view(128, 48))] {
            let plan = planned(server, AMPLE).expect("fits");
            assert_eq!(taken(&plan), (seen, MorkViewBound::Server), "{server:?}");
            assert_eq!(plan.spec, sized(seen));
        }
    }

    #[test]
    fn the_memory_allowance_takes_the_next_offer_down_counting_the_clients_own_bytes() {
        let spec = sized(view(128, 96));
        let block = footprint(&spec).expect("sized") as u64;
        let terrain = MorkSessionLimits { client_bytes_per_page: 3, client_bytes_per_chunk: 5, ..AMPLE };
        let own = block + u64::from(spec.mesh_pages) * 3 + u64::from(spec.resident_chunks) * 5;
        // The crowd of 2 and the server's 3 actors, and the kinds once.
        let actors = MorkSessionLimits { client_bytes_per_actor: 7, client_bytes_of_kinds: 1000, ..terrain };
        for (limits, all) in [(AMPLE, block), (terrain, own), (actors, own + 1000 + 5 * 7)] {
            let with = |allowance_bytes| planned(ALL, MorkSessionLimits { allowance_bytes, ..limits }).expect("fits");
            assert_eq!(taken(&with(all)), (view(128, 96), MorkViewBound::Nothing), "{limits:?}");
            assert_eq!(taken(&with(all - 1)), (view(64, 48), MorkViewBound::Memory), "{limits:?}");
            assert_eq!(with(all).actor_slots, 5);
        }
        // A rejoin: the client holds the actors' bytes, so it asks for none and the budget leaves as much less, which
        // bounds the session at the same byte.
        let held = 1000 + 5 * 7;
        let budget = own + held;
        let rejoin = |allowance_bytes| planned(ALL, MorkSessionLimits { allowance_bytes, ..terrain }).expect("fits");
        assert_eq!(taken(&rejoin(budget - held)), (view(128, 96), MorkViewBound::Nothing));
        assert_eq!(taken(&rejoin(budget - 1 - held)), (view(64, 48), MorkViewBound::Memory));
    }

    #[test]
    fn the_actors_are_counted_by_the_slots_the_server_announces_and_by_none_of_a_session_drawing_none() {
        let limits = MorkSessionLimits { client_bytes_per_actor: 7, client_bytes_of_kinds: 1000, ..AMPLE };
        let spec = sized(view(128, 96));
        let (offers, choice) = views(view(128, 96));
        #[expect(clippy::result_large_err, reason = "`plan`'s own result")]
        let needed = |tuning: MorkSessionTuning, announced, allowance_bytes| {
            let limits = MorkSessionLimits { allowance_bytes, ..limits };
            plan(&offers, &choice, &tuning, ALL, announced, &limits, footprint)
                .map(|plan| (taken(&plan).0, plan.actor_slots))
        };
        let block = footprint(&spec).expect("sized") as u64;
        // One actor announced: the crowd's 2 and 1.
        assert_eq!(needed(tuning(), 1, block + 1000 + 3 * 7), Ok((view(128, 96), 3)));
        assert_eq!(needed(tuning(), 1, block + 1000 + 3 * 7 - 1), Ok((view(64, 48), 3)));
        let none = MorkSessionTuning { actors: 0, remote_actors: 0, ..tuning() };
        let block = footprint(&none.session(&ViewDistanceContent::at(view(128, 96), COARSE[2]))).expect("sized");
        assert_eq!(needed(none, 1, block as u64), Ok((view(128, 96), 0)));
    }

    #[test]
    fn the_gpus_pages_take_the_next_offer_down() {
        let pages = sized(view(128, 96)).mesh_pages;
        let with = |gpu_mesh_pages| planned(ALL, MorkSessionLimits { gpu_mesh_pages, ..AMPLE }).expect("fits");
        assert_eq!(taken(&with(pages)), (view(128, 96), MorkViewBound::Nothing));
        assert_eq!(taken(&with(pages - 1)), (view(64, 48), MorkViewBound::Gpu));
    }

    #[test]
    fn a_clamped_offer_the_machine_refuses_names_the_machine_and_not_the_server() {
        let pages = sized(view(96, 96)).mesh_pages;
        let plan = planned(view(96, 96), MorkSessionLimits { gpu_mesh_pages: pages - 1, ..AMPLE }).expect("fits");
        assert_eq!(taken(&plan), (view(64, 48), MorkViewBound::Gpu));
    }

    #[test]
    fn when_nothing_fits_the_detail_names_what_bound_it_and_the_server() {
        let shortest = sized(view(64, 48));
        let short =
            MorkSessionLimits { allowance_bytes: 1000, client_bytes_per_actor: 7, client_bytes_of_kinds: 300, ..AMPLE };
        let memory = nothing_fits(&planned(ALL, short));
        let needed = footprint(&shortest).expect("sized") + 300 + 5 * 7;
        let said = |takes: String, past| {
            format!("the view distance: 64 m by 48 m takes {takes}, {past}; the server sees 184 m by 96 m")
        };
        assert_eq!(
            memory,
            [
                said(format!("{needed} bytes"), "past the allowance of 1000"),
                said(format!("{needed} bytes"), "more than this client's memory allowance"),
            ]
        );
        let gpu = nothing_fits(&planned(ALL, MorkSessionLimits { gpu_mesh_pages: 10, ..AMPLE }));
        let pages = format!("{} mesh pages", shortest.mesh_pages);
        assert_eq!(gpu, [said(pages.clone(), "past the GPU's 10"), said(pages, "more than this client's GPU holds")]);
    }

    #[test]
    fn a_server_that_sees_no_farther_than_its_chunk_is_no_session_for_a_window_and_one_of_9_chunks_without() {
        let said =
            "the view distance: the server sees 0 m by 0 m, under the 8 m on the ground this client draws at the least";
        assert_eq!(nothing_fits(&planned(view(0, 0), AMPLE)), [said, said]);
        let plan = planned(view(0, 0), MorkSessionLimits { least_horizontal_m: 0, ..AMPLE }).expect("draws nothing");
        assert_eq!((taken(&plan), plan.spec.resident_chunks), ((view(0, 0), MorkViewBound::Server), 9));
        assert_eq!(taken(&planned(view(8, 0), AMPLE).expect("a chunk's edge")), (view(8, 0), MorkViewBound::Server));
    }

    #[test]
    fn every_coarse_option_fits_the_planned_block() {
        let plan = planned(ALL, AMPLE).expect("fits");
        for shares in COARSE {
            let option = tuning().session(&ViewDistanceContent::at(view(128, 96), shares));
            assert!(option.mesh_pages <= plan.spec.mesh_pages, "{shares:?}");
            assert_eq!((option.resident_chunks, option.columns), (plan.spec.resident_chunks, plan.spec.columns));
        }
    }

    #[test]
    fn a_spec_that_cannot_be_sized_is_the_calls_failure() {
        let (offers, choice) = views(ALL);
        let failed = plan(&offers, &choice, &tuning(), ALL, u32::MAX, &AMPLE, |_| Err(MorkResult::OtherContent));
        assert_eq!(failed, Err(Unplanned::Call(MorkResult::OtherContent)));
    }
}
