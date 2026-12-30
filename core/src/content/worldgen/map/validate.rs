//! What is refused of a map, each beside what it would break: the arithmetic, or a proof that bounds a
//! square's work (task/map-squares).

use std::collections::BTreeMap;

use super::{MapContent, PlaceBuildingsContent, RoadContent, WayContent};
use crate::content::{at_least, between, validate_entry_key, within};
use crate::world::coords::{MAX_Y, MIN_Y};
use crate::world::map::{
    BEND_LENGTHS, MARGIN, MAX_BEND_REACH, MAX_BLEND, MAX_COUNTRIES, MAX_CUT, MAX_FADE, MAX_FRAY, MAX_HALF_WIDTH,
    MAX_LEVEL_RADIUS, MAX_LONE_DENSITY, MAX_LONE_KINDS, MAX_PLACE_BUILDINGS, MAX_PLACE_KINDS, MAX_PLACE_PLOTS,
    MAX_PLOT_STEP, MAX_ROADS, MAX_SPACING, MAX_STRETCH, MAX_TUNNEL_RISE, MAX_WAY_COST, MIN_PLOT_STEP, place_plot_count,
};

fn level_radius(radius: i32) -> Result<(), String> {
    between("level_radius", i64::from(radius), 0, MAX_LEVEL_RADIUS)
}

/// Fails with the reason when `name`, given as `what`, is not among `entries`.
fn named<T>(entries: &BTreeMap<String, T>, what: &str, name: Option<&String>) -> Result<(), String> {
    match name {
        Some(name) if !entries.contains_key(name) => Err(format!("{what} names {name}, which is not there")),
        _ => Ok(()),
    }
}

impl MapContent {
    /// Fails with the reason, naming the entry, when the map cannot be worked out from this.
    pub(crate) fn validate(&self) -> Result<(), String> {
        between("countries, their number,", self.countries.len(), 1, MAX_COUNTRIES)?;
        between("blend", i64::from(self.blend), 1, MAX_BLEND)?;
        between("fray", i64::from(self.fray), 0, MAX_FRAY)?;
        self.validate_countries()?;
        self.validate_start()?;
        self.validate_places()?;
        self.validate_roads()?;
        self.validate_way()?;
        self.validate_lone()
    }

    fn validate_lone(&self) -> Result<(), String> {
        let (lone, density) = match (&self.lone, self.lone_density) {
            (None, None) => return Ok(()),
            (Some(lone), Some(density)) => (lone, density),
            (Some(_), None) => return Err("lone is given without lone_density".to_owned()),
            (None, Some(_)) => return Err("lone_density is given without lone".to_owned()),
        };
        between("lone_density", i64::from(density), 0, MAX_LONE_DENSITY)?;
        between("lone, their number,", lone.len(), 1, MAX_LONE_KINDS)?;
        for (name, kind) in lone {
            validate_entry_key("lone", name)?;
            let of = |why: String| format!("lone {name}: {why}");
            validate_entry_key("plan", &kind.plan).map_err(of)?;
            for country in kind.odds.keys() {
                named(&self.countries, "odds", Some(country)).map_err(of)?;
            }
        }
        Ok(())
    }

    fn validate_way(&self) -> Result<(), String> {
        let Some(way) = self.way else {
            return if self.roads.is_empty() { Ok(()) } else { Err("roads are given without way".to_owned()) };
        };
        let WayContent { steep, across, turn, lean, wild, climb, bend_reach, bend_length, bend } = way;
        let [shortest, longest] = BEND_LENGTHS;
        // Past `MAX_WAY_COST` a whole way's sum may leave the search's numbers.
        let ranges = [
            ("steep", steep, 0, MAX_WAY_COST),
            ("across", across, 0, MAX_WAY_COST),
            ("turn", turn, 0, MAX_WAY_COST),
            ("lean", lean, 0, MAX_WAY_COST),
            ("wild", wild, 0, MAX_WAY_COST),
            ("climb", climb, 0, MAX_WAY_COST),
            ("bend_reach", bend_reach, 0, MAX_BEND_REACH),
            ("bend_length", bend_length, shortest, longest),
            ("bend", bend, 0, MAX_WAY_COST),
        ];
        ranges.into_iter().try_for_each(|(name, value, least, most)| {
            between(name, i64::from(value), least, most).map_err(|why| format!("way: {why}"))
        })
    }

    fn validate_countries(&self) -> Result<(), String> {
        let mut homes = BTreeMap::new();
        for (name, country) in &self.countries {
            validate_entry_key("country", name)?;
            let of = |why: String| format!("country {name}: {why}");
            for home in country.home {
                between("home", home, 0, 255).map_err(of)?;
            }
            if let Some(other) = homes.insert(country.home, name) {
                return Err(format!("countries {other} and {name} have the same home"));
            }
            between("settled", country.settled, 0, 255).map_err(of)?;
            at_least("push", country.push, 0).map_err(of)?;
            for octave in country.octaves {
                at_least("octaves", octave, 0).map_err(of)?;
            }
            for (field, block) in [
                ("surface", &country.surface),
                ("subsoil", &country.subsoil),
                ("place_surface", &country.place_surface),
                ("place_subsoil", &country.place_subsoil),
            ] {
                block.iter().try_for_each(|block| validate_entry_key(field, block)).map_err(of)?;
            }
            if country.surface.is_none() && country.subsoil.is_none() {
                for (field, block) in
                    [("place_surface", &country.place_surface), ("place_subsoil", &country.place_subsoil)]
                {
                    if block.is_some() {
                        return Err(of(format!("{field} is given without surface or subsoil")));
                    }
                }
            }
            let places = self.places.as_ref();
            for place in country.sizes.keys() {
                if !places.is_some_and(|places| places.contains_key(place)) {
                    return Err(of(format!("sizes names {place}, which is no place")));
                }
            }
            let odds = country.sizes.values().map(|&odds| u64::from(odds)).sum::<u64>();
            if odds > 256 {
                return Err(of(format!("sizes add to {odds} of 256")));
            }
        }
        self.validate_heights()
    }

    /// The finished ground stays in the world's heights. The land is a blend of the countries' and the banks of
    /// places and roads only hold it between heights of it, so before its bumps it lies between the lowest
    /// land of any country and the highest, and there any country's bumps and push may lie on it.
    fn validate_heights(&self) -> Result<(), String> {
        let (mut lowest, mut highest, mut rough) = ((i64::MAX, ""), (i64::MIN, ""), (0, ""));
        for (name, country) in &self.countries {
            let [land @ .., bumps] = country.octaves.map(i64::from);
            let (base, land) = (i64::from(country.base), land.into_iter().sum::<i64>());
            // In voxels, the push rounded up.
            let on = bumps + (i64::from(country.push) + 255) / 256;
            lowest = lowest.min((base - land, name));
            highest = highest.max((base + land, name));
            rough = rough.max((on, name));
        }
        let (low, high) = (lowest.0 - rough.0, highest.0 + rough.0);
        if low < i64::from(MIN_Y) || high >= i64::from(MAX_Y) {
            return Err(format!(
                "countries: base, octaves and push let the ground span {low}..={high}, past the world's heights \
                 {MIN_Y}..{MAX_Y}: the land of {} goes down to {} and of {} up to {}, and the bumps and push of \
                 {} reach {} farther",
                lowest.1, lowest.0, highest.1, highest.0, rough.1, rough.0
            ));
        }
        Ok(())
    }

    fn validate_start(&self) -> Result<(), String> {
        let Some(start) = &self.start else {
            return Ok(());
        };
        let of = |why: String| format!("start: {why}");
        named(&self.countries, "country", Some(&start.country)).map_err(of)?;
        between("calm", i64::from(start.calm), 0, MAX_FADE - 1).map_err(of)?;
        between("fade", i64::from(start.fade), i64::from(start.calm) + 1, MAX_FADE).map_err(of)
    }

    fn validate_places(&self) -> Result<(), String> {
        let Some(places) = &self.places else {
            let without = [
                ("crossroads", self.crossroads.is_some()),
                ("spacing", self.spacing.is_some()),
                ("centre", self.centre.is_some()),
                ("roads", !self.roads.is_empty()),
                ("way", self.way.is_some()),
                ("lone", self.lone.is_some()),
                ("lone_density", self.lone_density.is_some()),
            ];
            return match without.into_iter().find(|&(_, there)| there) {
                Some((key, _)) => Err(format!("{key} is given without places")),
                None => Ok(()),
            };
        };
        within("places, their number,", places.len(), MAX_PLACE_KINDS)?;
        for (name, place) in places {
            validate_entry_key("place", name)?;
            let of = |why: String| format!("place {name}: {why}");
            level_radius(place.level_radius).map_err(of)?;
            named(&self.roads, "asks", place.asks.as_ref()).map_err(of)?;
            if let Some(buildings) = &place.buildings {
                validate_place_buildings(place.level_radius, buildings).map_err(of)?;
            }
        }
        let Some(crossroads) = &self.crossroads else {
            return Err("places are given without crossroads".to_owned());
        };
        let of = |why: String| format!("crossroads: {why}");
        level_radius(crossroads.level_radius).map_err(of)?;
        named(&self.roads, "asks", crossroads.asks.as_ref()).map_err(of)?;

        let Some(spacing) = self.spacing else {
            return Err("places are given without spacing".to_owned());
        };
        let of = |why: String| format!("spacing: {why}");
        between("least", i64::from(spacing.least), 0, MAX_SPACING).map_err(of)?;
        between("more", i64::from(spacing.more), 0, MAX_SPACING).map_err(of)?;
        between("stretch", i64::from(spacing.stretch), 0, MAX_STRETCH).map_err(of)?;
        let most = i64::from(spacing.least) + i64::from(spacing.more);
        between("least and more together", most, 0, MAX_SPACING).map_err(of)?;

        let Some(centre) = &self.centre else {
            return Ok(());
        };
        let of = |why: String| format!("centre: {why}");
        named(places, "place", Some(&centre.place)).map_err(of)?;
        named(&self.roads, "joined_by", centre.joined_by.as_ref()).map_err(of)
    }

    fn validate_roads(&self) -> Result<(), String> {
        between("roads, their number,", self.roads.len(), 0, MAX_ROADS)?;
        for (name, road) in &self.roads {
            validate_entry_key("road", name)?;
            let of = |why: String| format!("road {name}: {why}");
            self.validate_road(road).map_err(of)?;
        }
        // Following `else` ends, and from the best road it passes every other: then each road is better
        // than the next, and that settles which yields where two meet.
        for name in self.roads.keys() {
            let mut next = Some(name);
            for _ in 0..self.roads.len() {
                next = next.and_then(|road| self.roads[road].otherwise.as_ref());
            }
            if next.is_some() {
                return Err(format!("road {name}: else leads back to itself"));
            }
        }
        let mut before = BTreeMap::new();
        for (name, road) in &self.roads {
            if let Some(other) = before.insert(road.otherwise.as_ref(), name) {
                return Err(format!("roads {other} and {name}: else does not settle which is the better"));
            }
        }
        Ok(())
    }

    fn validate_road(&self, road: &RoadContent) -> Result<(), String> {
        validate_entry_key("surface", &road.surface)?;
        // A road of 4 m has a level tread on nodes 2 m apart, and the cover's strip is counted for 7 m.
        between("half_width", i64::from(road.half_width), 4, MAX_HALF_WIDTH)?;
        between("rise", road.rise, 1, 100)?;
        // The bank steepens past the cut, and needs 16 m of the 64 m a road keeps for it.
        between("cut", i64::from(road.cut), 1, MAX_CUT)?;
        // The layer of rock is promised from 7 m behind each mouth, and the strip is counted for 250 m.
        if road.tunnel != 0 && !(36..=500).contains(&road.tunnel) {
            return Err(format!("tunnel {} is neither 0 nor inside 36..=500", road.tunnel));
        }
        // Steeper, and the walls of a tunnel would raise its floor.
        if road.tunnel != 0 && i64::from(road.rise) > MAX_TUNNEL_RISE {
            let most = format!("{MAX_TUNNEL_RISE}, the steepest a road with a tunnel climbs");
            return Err(format!("rise {} is over {most}", road.rise));
        }
        named(&self.roads, "else", road.otherwise.as_ref())
    }
}

fn validate_place_buildings(level_radius: i32, b: &PlaceBuildingsContent) -> Result<(), String> {
    between("buildings.plot_step", i64::from(b.plot_step), MIN_PLOT_STEP, MAX_PLOT_STEP)?;
    if b.plot_step % 2 != 0 {
        return Err(format!("buildings.plot_step {} must be even", b.plot_step));
    }
    let plots = place_plot_count(i64::from(level_radius), i64::from(b.plot_step));
    if plots > MAX_PLACE_PLOTS {
        return Err(format!(
            "buildings.plot_step {} with level_radius {} yields {plots} plots, above the {MAX_PLACE_PLOTS} limit",
            b.plot_step, level_radius
        ));
    }
    between("buildings.max_buildings", usize::from(b.max_buildings), 1, MAX_PLACE_BUILDINGS)?;
    between("buildings.main_road_reach", i64::from(b.main_road_reach), 0, MARGIN)?;
    if b.plans.is_empty() {
        return Err("buildings.plans must name at least one plan".to_owned());
    }
    for (plan, &weight) in &b.plans {
        validate_entry_key("buildings.plans", plan)?;
        if weight == 0 {
            return Err(format!("buildings.plans {plan}: weight 0 must be at least 1"));
        }
    }
    for (plan, &weight) in &b.along_road {
        validate_entry_key("buildings.along_road", plan)?;
        if weight == 0 {
            return Err(format!("buildings.along_road {plan}: weight 0 must be at least 1"));
        }
    }
    Ok(())
}
