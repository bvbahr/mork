//! One sizing description of navigation: derived once at load from the loaded content, it is what allocation
//! makes the slabs from and what accounting counts, so the footprint counted is the footprint made
//! (D-NQZOY45L24TQMRQ7, D-PSG42SGCEEZ762OS). A world past a bound is refused here, at load, and never grown.

use mork_core::world::coords::EDGE;

use super::class::BodyClasses;
use super::field::{Field, FieldBuild};
use super::graph::GraphPool;

/// The most body classes: a limit of the mechanism, as each class carries its own slabs.
pub(crate) const MAX_CLASSES: usize = 8;

/// What the content and the server's capacities give: the places residency holds, the extent of the box of
/// places one field covers, and how many complete fields are kept per class (the count the pursuit sets,
/// whatever it keys them by).
#[derive(Clone, Copy, Debug)]
pub(crate) struct NavLimits {
    pub places: usize,
    pub field_box: [i32; 3],
    pub fields: usize,
}

/// A bound the loaded content or capacities passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SizingError {
    NoClasses,
    TooManyClasses,
    /// A count that must be at least one is none.
    Empty,
    /// A class's drop limit is not a finite length of less than a chunk.
    DropLimit {
        class: usize,
    },
    /// A class's step reaches a chunk or more.
    Step {
        class: usize,
    },
    /// A class's costs, summed over a longest route, overflow a field's cost.
    Costs {
        class: usize,
    },
    /// A class's straight or diagonal step costs nothing, so a field's cost would not grow along a route.
    ZeroCost {
        class: usize,
    },
    /// A count, a byte size or a cell index overflows what it is held in: the box's places past an `i32`,
    /// its cells past the queue's index, or any product or sum of sizes past a `usize`.
    TooLarge,
}

/// What one class's slabs take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ClassSizing {
    /// One place's graph.
    pub graph_per_place: usize,
    /// Every place's graph.
    pub graphs: usize,
    /// One complete field.
    pub field: usize,
    /// The one build in progress, its queue included.
    pub build: usize,
}

impl ClassSizing {
    /// Every slab of the class with `fields` complete fields; `None` where the sum overflows.
    pub(crate) fn total(&self, fields: usize) -> Option<usize> {
        self.graphs.checked_add(fields.checked_mul(self.field)?)?.checked_add(self.build)
    }
}

/// The sizes navigation's slabs are made at.
#[derive(Debug)]
pub(crate) struct NavSizing {
    limits: NavLimits,
    /// What each class's slabs take, for the tests that count them one by one.
    #[cfg(test)]
    classes: Box<[ClassSizing]>,
    bytes: usize,
}

impl NavSizing {
    pub(crate) fn new(classes: &BodyClasses, limits: NavLimits) -> Result<Self, SizingError> {
        if classes.len() == 0 {
            return Err(SizingError::NoClasses);
        }
        if classes.len() > MAX_CLASSES {
            return Err(SizingError::TooManyClasses);
        }
        let positive = |value: i32| usize::try_from(value).ok().filter(|&count| count > 0);
        let sides: Option<Vec<usize>> = limits.field_box.iter().map(|&side| positive(side)).collect();
        let sides = sides.ok_or(SizingError::Empty)?;
        if limits.places == 0 || limits.fields == 0 {
            return Err(SizingError::Empty);
        }
        // The box's places are numbered in an i32, so its count is held to one.
        let box_places = sides
            .iter()
            .try_fold(1usize, |places, &side| places.checked_mul(side))
            .filter(|&places| i32::try_from(places).is_ok())
            .ok_or(SizingError::TooLarge)?;
        let edge = i32::try_from(EDGE).expect("a chunk's edge");
        #[cfg(test)]
        let mut sized = Vec::with_capacity(classes.len());
        let mut bytes = 0usize;
        for class in 0..classes.len() {
            let body = classes.get(class);
            if !body.costs_are_positive() {
                return Err(SizingError::ZeroCost { class });
            }
            let limit = body.drop_limit_m;
            if !limit.is_finite() || limit < 0.0 || body.drop_layers() >= edge {
                return Err(SizingError::DropLimit { class });
            }
            if body.step_layers() >= edge {
                return Err(SizingError::Step { class });
            }
            // A cell is numbered in a u32 whose top value means none, in the queue's links.
            let cells = box_places
                .checked_mul(body.cells_per_place())
                .filter(|&cells| u32::try_from(cells).is_ok_and(|cells| cells < u32::MAX))
                .ok_or(SizingError::TooLarge)?;
            // At most `cells` edges on a route, so under 2^32 of them at under 2^17: it fits a u64, and
            // a cost past a u32 is refused.
            let longest = u64::try_from(cells).map_err(|_| SizingError::TooLarge)? * u64::from(body.max_edge_cost());
            // What a cell's key adds to its cost, from one corner of the box to the other, and the steps a build goes
            // on for past its farthest follower with the look after them.
            let across = u64::try_from(sides[0].max(sides[2]) * EDGE).map_err(|_| SizingError::TooLarge)?;
            let apart = across * u64::from(body.least_apart()[1]);
            let past = u64::from(super::routes::STEPS_PAST + 1) * u64::from(body.costs.walk);
            if longest + apart + past >= u64::from(u32::MAX) {
                return Err(SizingError::Costs { class });
            }
            let one = ClassSizing {
                graph_per_place: GraphPool::bytes_per_place(body),
                graphs: GraphPool::bytes(body, limits.places).ok_or(SizingError::TooLarge)?,
                field: Field::bytes(body, box_places).ok_or(SizingError::TooLarge)?,
                build: FieldBuild::bytes(body, box_places).ok_or(SizingError::TooLarge)?,
            };
            bytes = one.total(limits.fields).and_then(|total| bytes.checked_add(total)).ok_or(SizingError::TooLarge)?;
            #[cfg(test)]
            sized.push(one);
        }
        Ok(Self {
            limits,
            #[cfg(test)]
            classes: sized.into_boxed_slice(),
            bytes,
        })
    }

    #[cfg(test)]
    pub(crate) fn class(&self, class: usize) -> &ClassSizing {
        &self.classes[class]
    }

    pub(crate) fn limits(&self) -> &NavLimits {
        &self.limits
    }

    /// The places one field covers at most.
    pub(crate) fn box_places(&self) -> usize {
        self.limits.field_box.iter().map(|&side| usize::try_from(side).expect("sizing checked")).product()
    }

    /// Every slab navigation makes, in bytes, summed with the overflow checked when sized.
    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }
}
