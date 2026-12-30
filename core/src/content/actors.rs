use std::collections::BTreeMap;

use serde::Deserialize;

use super::MorkHabitus;
use crate::content::{Identified, Structural};
use crate::identity::IdentityHasher;

#[deny(clippy::disallowed_methods, clippy::disallowed_types)]
mod kinds;
mod validate;

pub use kinds::*;

/// `actors.json`: the actor kinds, keyed `<content pack>:<name>` and numbered by their rank among the keys
/// (D-KXNRJ3JUHPPXMNEZ), each with its own habitus and drawn as a model of an asset pack of skelly-assets.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ActorsContent {
    pub kinds: BTreeMap<String, KindContent>,
    /// The kind every player is, one of `kinds` (D-PEN2IMC2LDAPWBO2: a player is an actor like any
    /// other, so it has a kind like any other).
    pub player: String,
    /// The lowest perceived light level at which a body voxel can be seen, `1..=MAX_LIGHT`
    /// (D-IKUFEJPLYD5D3JUI).
    pub seen_from_level: u8,
    /// The share of a viewer's full sight range at which a voxel lit at exactly `seen_from_level`
    /// is seen, in `(0, 1]`.
    pub seen_range_at_threshold: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct KindContent {
    /// What the kind is drawn as.
    pub model: KindModel,
    /// How an actor of the kind moves, how large it is, and where it sees and reaches from.
    pub habitus: MorkHabitus,
    /// How far and wide the kind sees; `None` for a kind without sight.
    #[serde(default)]
    pub sight: Option<SightContent>,
    /// How the kind hunts what it sees; requires `sight`, `None` for a kind that does not hunt.
    #[serde(default)]
    pub hunt: Option<HuntContent>,
    /// How the kind's hunters keep from standing on one another; requires `hunt`, `None` for a kind that is not
    /// spaced: it is not pushed and pushes nobody.
    #[serde(default)]
    pub spacing: Option<SpacingContent>,
    /// How the kind routes to where it remembers its target; requires `hunt`, `None` for a kind that steers
    /// straight at it.
    #[serde(default)]
    pub navigation: Option<NavigationContent>,
    /// How far the kind hears the noises players make; requires `hunt`, `None` for a kind that hears nothing.
    #[serde(default)]
    pub hearing: Option<HearingContent>,
    /// What the noises of an actor of the kind are; the player kind's alone, `None` for a kind that is silent.
    #[serde(default)]
    pub noise: Option<NoiseContent>,
    /// What a player's bare-handed strike on a standing plant deals and how often it may land; the player kind's
    /// alone, `None` for a kind that cannot strike plants.
    #[serde(default)]
    pub strike: Option<StrikeContent>,
    /// How an idle mob wanders around its home; `None` for a kind that stands still when idle.
    #[serde(default)]
    pub wander: Option<WanderContent>,
    /// How the kind hits the block that stops it on its way to what it hunts; requires `hunt`, `None` for a kind
    /// that leaves blocks alone.
    #[serde(default)]
    pub bash: Option<BashContent>,
    /// How the kind travels and rests when folded into a herd; requires `wander`, `None` for a kind that stays a
    /// live body forever.
    #[serde(default)]
    pub herd: Option<HerdContent>,
}

/// A kind's herd: the pace its folded herds walk at, how long they rest between trips, and how far from home a trip
/// may go. Requires `wander`, so live members can keep to their herd.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HerdContent {
    /// Walking speed of a folded herd across the world, in metres a second, in
    /// `[MIN_HERD_PACE_M_PER_S, habitus.walk_speed]`. Bounds the per-tick straight-line travel step.
    pub pace_m_per_s: f32,
    /// Shortest rest at a trip's goal before the next is drawn, in seconds, in `(0, MAX_HERD_REST_S]` and at least
    /// one server tick. Bounds the lower end of each drawn rest, including a new world's initial rest.
    pub rest_min_s: f32,
    /// Longest rest at a trip's goal before the next is drawn, in seconds, in `[rest_min_s, MAX_HERD_REST_S]`.
    /// Bounds the upper end of each drawn rest, including a new world's initial rest.
    pub rest_max_s: f32,
    /// Farthest from home a trip's goal may be drawn, in metres, in `(0, MAX_HERD_ROAM_RADIUS_M]`. Bounds how far
    /// from its home a herd's travels may reach.
    pub roam_radius_m: f32,
}

/// A kind's bashing: what each of its hits takes off a block, how often it can hit and how long it winds up.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BashContent {
    /// The damage of one hit, which does nothing to a block whose `toughness.threshold` it is not over;
    /// `1..=MAX_TOUGHNESS`.
    pub strength: u32,
    /// The least seconds between one actor's hits, in `(0, MAX_BASH_INTERVAL_S]` and at least one server tick.
    pub interval_s: f32,
    /// The seconds from a swing's start, which its age is told from, to the hit it deals, in `(0, interval_s]` and
    /// at most `MORK_MAX_WINDUP_SECONDS`: the time a player told of it at once has to see it coming.
    pub windup_s: f32,
}

/// A player's bare-handed strike on a standing plant: what each strike takes off, how often it may land, and how long
/// a held break pauses on the client once a plant breaks.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StrikeContent {
    /// The damage of one strike, which does nothing to a plant whose `toughness.threshold` it is not over;
    /// `1..=MAX_TOUGHNESS`.
    pub strength: u32,
    /// The least seconds between one player's strikes, in `(0, MAX_BASH_INTERVAL_S]` and at least one server tick.
    pub interval_s: f32,
    /// How many seconds a held break pauses on the client after a plant breaks so the same press does not run on into
    /// the ground behind; `0..=MAX_BASH_INTERVAL_S`, where `0` disables the pause.
    pub after_break_s: f32,
}

/// A kind's hearing: how far a hearer takes a noise, as a share of the noise's own radius.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HearingContent {
    /// The share of a noise's radius the hearer takes it within, positive and finite.
    pub range_scale: f32,
}

/// The noises an actor of a kind makes, each by its radius in metres: what a hearer within it, scaled by its own
/// `range_scale`, takes the actor to have done.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NoiseContent {
    /// The ground speed in metres a second from which walking is heard, so that creeping is silent; positive and
    /// finite.
    pub step_min_speed_m_per_s: f32,
    /// How far a step is heard, positive and finite.
    pub step_radius_m: f32,
    /// How far a landing from the air is heard, positive and finite.
    pub land_radius_m: f32,
    /// How far a place or a break is heard, positive and finite.
    pub build_radius_m: f32,
}

/// A kind's sight: how far it sees at full light and how wide its field of view is.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SightContent {
    /// Sight range in metres at full light (`MAX_LIGHT`), in `(0, MAX_SIGHT_METRES]`.
    pub range_m: f32,
    /// Full horizontal field of view around yaw, in degrees, in `(0, 360]`.
    pub field_of_view_deg: f32,
}

/// A kind's hunt: how long it keeps pursuing without seeing, hearing or damaging its way toward its target, how
/// near it goes to a remembered place, and when it counts as getting nowhere.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HuntContent {
    /// Seconds without sight, hearing its target, or a hit that does damage before giving up; at least one server
    /// tick.
    pub give_up_s: f32,
    /// Metres across within which a hunter counts as at a remembered place, stops walking to it, judges itself
    /// under or over it, and ignores axes nearer than this when picking a block to hit; above zero, at least what
    /// the kind walks in one server tick (so a full-pace tick cannot step across the circle and back for ever even
    /// with position rounding), and no farther than `habitus.reach`.
    pub arrive_m: f32,
    /// Metres across a hunter is to get from a place to have got on from it; above zero and under what its kind
    /// walks in `stuck_s`.
    pub stuck_m: f32,
    /// Seconds without getting `stuck_m` on before a hunter is stuck; at least one server tick and under `give_up_s`,
    /// past which it has no target to be stuck on the way to.
    pub stuck_s: f32,
}

/// A kind's spacing: how its hunters keep from standing on one another, whether they follow routes or not.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SpacingContent {
    /// The distance, in metres, the pack aims to keep between pursuers, in `[MIN_SEPARATION_M,
    /// MAX_SEPARATION_M]`. It is soft: actors still pass through one another, and a pursuer is pushed from another
    /// from half as far again as this, the push falling from a whole at no distance to nothing there.
    pub separation_m: f32,
    /// How strongly the push weighs against the hunter's own wish, in `[0, MAX_SEPARATION_WEIGHT]`; zero
    /// is no push. The push at this distance is a third of a whole, so a pursuer wishing to go on at full speed
    /// against one neighbour dead ahead settles at this distance for a weight of three, nearer for less and
    /// farther for more.
    pub separation_weight: f32,
    /// The most other pursuers one reads to be pushed by, in `1..=MAX_SEPARATION_CANDIDATES`: what bounds a pack
    /// in one bucket to pursuers × candidates reads a tick. Under the number that stands about one at
    /// `separation_m`, in the nine cells it reads, a crowd does not keep that distance.
    pub separation_candidates: u16,
    /// How far along the wall that stops it a hunter without a route steps to a door, in metres, in
    /// `[0, MAX_DOOR_REACH_M]`, measured from the opening's edges to the hunter's centre. Zero still steps into an
    /// opening whose columns already contain the hunter's centre (edges included) when a jamb catches the side of
    /// its body, and never to an opening beside it along the wall.
    pub door_reach_m: f32,
    /// How far what it goes to must move from where the remembered walls were anchored before it may step to a door
    /// it took before, in metres, in `[MIN_DOOR_AGAIN_M, MAX_DOOR_AGAIN_M]`.
    pub door_again_m: f32,
}

/// A kind's navigation: what its graph admits and what a route through it costs, in the integer units a flow
/// field adds up. Two kinds of one box, step and these values share one graph and its fields.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NavigationContent {
    /// The farthest a route drops, in metres, in `[0, MAX_DROP_LIMIT_M]`.
    pub drop_limit_m: f32,
    /// A straight step over level ground, in `1..=MAX_EDGE_COST`.
    pub walk_cost: u16,
    /// A diagonal step over level ground, in `1..=MAX_EDGE_COST`: every step costs something, or a route
    /// would not end.
    pub diagonal_cost: u16,
    /// What a rise adds to a step, in `0..=MAX_EDGE_COST`.
    pub rise_cost: u16,
    /// What a drop adds to a step, in `0..=MAX_EDGE_COST`.
    pub drop_cost: u16,
    /// How many route steps ahead of a one-lane passage a pursuer gives way, in `0..=MAX_SQUEEZE_CELLS`: from
    /// that far, a pursuer of a spaced kind that the pack pushes moves by its wish alone instead of holding itself
    /// in a force balance at the mouth. Zero gives way only in the passage's own cells.
    pub squeeze_cells: u8,
}

/// A kind's idle wander: its slow pace, the pause range in its slack stance between legs, and how
/// far from home it roams.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WanderContent {
    /// Walking speed while wandering, in metres a second, in `(0, habitus.walk_speed]`.
    pub pace_m_per_s: f32,
    /// Shortest idle pause between wander legs, in seconds; at least one server tick.
    pub pause_min_s: f32,
    /// Longest idle pause between wander legs, in seconds, in `[pause_min_s, MAX_WANDER_PAUSE_S]`.
    pub pause_max_s: f32,
    /// Maximum distance from home for a wander goal, in metres, in `(WANDER_ARRIVAL_M, MAX_WANDER_RADIUS_M]`
    /// and wide enough past stopping distance to leave goal room above `WANDER_ARRIVAL_M`.
    pub radius_m: f32,
}

/// A model of an unpacked asset pack of skelly-assets, written `<asset pack>/<name>` in content: each part one plain
/// file name, so that a content value never reaches outside the asset folder.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct KindModel {
    /// The asset pack the model is unpacked from, one of those the assets list.
    pub asset_pack: String,
    /// The model's name in the asset pack.
    pub name: String,
}

impl ActorsContent {
    /// The number of the kind keyed `key`, its rank among the keys; `None` when no kind has it.
    pub fn kind_number(&self, key: &str) -> Option<u8> {
        let at = self.kinds.keys().position(|kind| kind == key)?;
        Some(u8::try_from(at).expect("a kind number is below MORK_MAX_ACTOR_KINDS"))
    }
}

impl Structural for ActorsContent {
    fn feed_structural(&self, into: &mut IdentityHasher) {
        let Self { kinds, player: _, seen_from_level: _, seen_range_at_threshold: _ } = self;
        // A kind is told by its number, which its key gives, and which mechanisms it selects
        // (D-JVZKFAZKHJMQBQBJ). Its model, habitus and mechanism values are tuning (D-X2RP3UPR2HQ62XAI).
        into.u32(u32::try_from(kinds.len()).expect("a content list is short"));
        for (key, kind) in kinds {
            let KindContent {
                model: _,
                habitus: _,
                sight,
                hunt,
                spacing,
                navigation,
                hearing,
                noise,
                strike,
                wander,
                bash,
                herd,
            } = kind;
            into.text(key);
            into.u32(u32::from(sight.is_some()));
            into.u32(u32::from(hunt.is_some()));
            into.u32(u32::from(spacing.is_some()));
            into.u32(u32::from(navigation.is_some()));
            into.u32(u32::from(hearing.is_some()));
            into.u32(u32::from(noise.is_some()));
            into.u32(u32::from(strike.is_some()));
            into.u32(u32::from(wander.is_some()));
            into.u32(u32::from(bash.is_some()));
            into.u32(u32::from(herd.is_some()));
        }
    }
}

impl Identified for ActorsContent {
    fn feed_tunable(&self, into: &mut IdentityHasher) {
        let Self { kinds, player, seen_from_level, seen_range_at_threshold } = self;
        into.text(player);
        into.u32(u32::from(*seen_from_level));
        into.f32(*seen_range_at_threshold);
        for kind in kinds.values() {
            let KindContent {
                model: KindModel { asset_pack, name },
                habitus,
                sight,
                hunt,
                spacing,
                navigation,
                hearing,
                noise,
                strike,
                wander,
                bash,
                herd,
            } = kind;
            into.text(asset_pack);
            into.text(name);
            habitus.feed_tunable(into);
            if let Some(SightContent { range_m, field_of_view_deg }) = sight {
                into.f32(*range_m);
                into.f32(*field_of_view_deg);
            }
            if let Some(HuntContent { give_up_s, arrive_m, stuck_m, stuck_s }) = hunt {
                into.f32(*give_up_s);
                into.f32(*arrive_m);
                into.f32(*stuck_m);
                into.f32(*stuck_s);
            }
            if let Some(SpacingContent {
                separation_m,
                separation_weight,
                separation_candidates,
                door_reach_m,
                door_again_m,
            }) = spacing
            {
                into.f32(*separation_m);
                into.f32(*separation_weight);
                into.u32(u32::from(*separation_candidates));
                into.f32(*door_reach_m);
                into.f32(*door_again_m);
            }
            if let Some(NavigationContent {
                drop_limit_m,
                walk_cost,
                diagonal_cost,
                rise_cost,
                drop_cost,
                squeeze_cells,
            }) = navigation
            {
                into.f32(*drop_limit_m);
                for cost in [walk_cost, diagonal_cost, rise_cost, drop_cost] {
                    into.u32(u32::from(*cost));
                }
                into.u32(u32::from(*squeeze_cells));
            }
            if let Some(HearingContent { range_scale }) = hearing {
                into.f32(*range_scale);
            }
            if let Some(NoiseContent { step_min_speed_m_per_s, step_radius_m, land_radius_m, build_radius_m }) = noise {
                for value in [step_min_speed_m_per_s, step_radius_m, land_radius_m, build_radius_m] {
                    into.f32(*value);
                }
            }
            if let Some(StrikeContent { strength, interval_s, after_break_s }) = strike {
                into.u32(*strength);
                into.f32(*interval_s);
                into.f32(*after_break_s);
            }
            if let Some(WanderContent { pace_m_per_s, pause_min_s, pause_max_s, radius_m }) = wander {
                into.f32(*pace_m_per_s);
                into.f32(*pause_min_s);
                into.f32(*pause_max_s);
                into.f32(*radius_m);
            }
            if let Some(BashContent { strength, interval_s, windup_s }) = bash {
                into.u32(*strength);
                into.f32(*interval_s);
                into.f32(*windup_s);
            }
            if let Some(HerdContent { pace_m_per_s, rest_min_s, rest_max_s, roam_radius_m }) = herd {
                for value in [pace_m_per_s, rest_min_s, rest_max_s, roam_radius_m] {
                    into.f32(*value);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
