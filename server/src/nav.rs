//! Navigation's two derived layers over the held chunks (D-ZCXI4AUT53R6AEKI): a walkability graph per
//! residency place and body class, and a flow field per goal and class, built backwards from the goal under
//! a work budget. Nothing here is sent or saved, and nothing allocates after a pool is made
//! (D-PSG42SGCEEZ762OS): every slab is sized by `NavSizing`, and a world past its bounds is refused at load.
//!
//! The graph asks movement's own collider (`mork_core::movement::Collider`) what a body can stand on and
//! pass, never a copy of its rules, so an edge the graph admits is a move `movement::step` makes. A cell is a
//! voxel column's anchor at a rest height (`BodyClass::lattice`: a corner for a box between one and two voxels
//! wide, the centre otherwise), so a place where only a box anchored elsewhere fits has no cell: the graph
//! misses routes, never invents them.
//!
//! The module reads voxels through `Solids` and chunks through `Places`, so its tests need no sim.

mod class;
mod descent;
mod field;
mod graph;
pub(crate) mod price;
pub(crate) mod proto;
mod routes;
mod separation;
mod sizing;
#[cfg(test)]
mod tests;

#[cfg(test)]
use class::{BodyClass, BodyClasses, EdgeCosts};
#[cfg(test)]
pub(crate) use field::UNREACHED;
#[cfg(test)]
pub(crate) use field::{CellRef, Field, FieldBox, FieldBuild, Progress};
#[cfg(test)]
pub(crate) use graph::GRAPH_UNIT;
pub(crate) use graph::Places;
#[cfg(test)]
pub(crate) use graph::{Cell, GraphPool};
#[cfg(test)]
pub(crate) use routes::{Why, edit_region, why_not};
pub(crate) use routes::{Heading, Held, Plan, Routes, Want};
pub(crate) use sizing::SizingError;
#[cfg(test)]
use sizing::{NavLimits, NavSizing};

use mork_core::world::coords::EDGE;

/// A place's edge as a signed voxel count, for the coordinate arithmetic.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)] // 16
pub(crate) const EDGE_I: i32 = EDGE as i32;

/// Columns in a place.
pub(crate) const COLUMNS: usize = EDGE * EDGE;

/// An edge's direction: the eight neighbouring columns in a fixed order, the four straight ones first, so
/// that a diagonal reads the straight edges it rounds from the same cell's mask, and so that a field is the
/// same on every run of a build (D-276Z5EFVMZJ73CIW).
pub(crate) const DIRECTIONS: [[i32; 2]; 8] = [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]];

/// How many of the directions are straight.
pub(crate) const STRAIGHT: usize = 4;

/// The straight edges a diagonal direction rounds.
pub(crate) const ROUNDED: [[usize; 2]; 4] = [[0, 2], [0, 3], [1, 2], [1, 3]];
