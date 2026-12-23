//! Body classes: what a graph is built for. Two kinds share a class only where movement and routing treat
//! them alike, which is equal box, step, drop limit and edge costs, with no rounding, since a rounded box can
//! admit a move the real one cannot.

use mork_core::content::MorkHabitus;
use mork_core::movement::SKIN;
use mork_core::world::coords::VOXEL_METRES;

use super::EDGE_I;

/// What an edge costs, in the integer units a field adds up: a straight or a diagonal step over level
/// ground, and what a rise or a drop adds to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EdgeCosts {
    pub walk: u16,
    pub diagonal: u16,
    pub rise: u16,
    pub drop: u16,
}

/// Where in a voxel column a cell of a class is anchored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lattice {
    /// At the column's centre: a box at most a voxel wide reads one column an axis, one over two and at most
    /// three reads three.
    Centre,
    /// At the column's low corner, a voxel corner: a box over a voxel and at most two wide reads two columns an
    /// axis there, wherever it stands, so a two-voxel doorway, whose middle is a voxel boundary, has cells in it.
    Corner,
}

impl Lattice {
    /// How far into a voxel, as a fraction of it, the anchors lie.
    pub(crate) fn offset(self) -> f32 {
        match self {
            Self::Centre => 0.5,
            Self::Corner => 0.0,
        }
    }
}

/// A body a graph is built for: movement's box and step, how far a route may drop, and what its edges cost.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BodyClass {
    /// The habitus the body moves by: the graph reads its box and step through movement's collider.
    pub habitus: MorkHabitus,
    /// The farthest a route drops, in metres.
    pub drop_limit_m: f32,
    pub costs: EdgeCosts,
}

impl BodyClass {
    /// Whether two bodies are one class: every value a graph reads is the same.
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        let (a, b) = (&self.habitus, &other.habitus);
        a.radius.to_bits() == b.radius.to_bits()
            && a.height.to_bits() == b.height.to_bits()
            && a.step_height.to_bits() == b.step_height.to_bits()
            && self.drop_limit_m.to_bits() == other.drop_limit_m.to_bits()
            && self.costs == other.costs
    }

    /// The lattice the class's cells are anchored on, decided from its box alone so that a graph is the same on
    /// every run (D-276Z5EFVMZJ73CIW): corners for a box over one voxel and at most two wide.
    pub(crate) fn lattice(&self) -> Lattice {
        let width = 2.0 * self.habitus.radius;
        if width > VOXEL_METRES && width <= 2.0 * VOXEL_METRES { Lattice::Corner } else { Lattice::Centre }
    }

    /// The voxel layers the box is tall.
    #[allow(clippy::cast_possible_truncation, reason = "content bounds a body's height to a few metres")]
    pub(crate) fn tall(&self) -> i32 {
        (self.habitus.height / VOXEL_METRES).ceil().max(1.0) as i32
    }

    /// The most rest heights one column of a place can hold: a support voxel and the box's clearance above it
    /// for each, and the first of them may rest on the layer below the place.
    pub(crate) fn levels(&self) -> usize {
        usize::try_from((EDGE_I - 1) / (self.tall() + 1) + 1).expect("a positive count")
    }

    /// The most cells a place holds.
    pub(crate) fn cells_per_place(&self) -> usize {
        super::COLUMNS * self.levels()
    }

    /// The most layers a rise walks, by the step.
    #[allow(clippy::cast_possible_truncation, reason = "content bounds the step")]
    pub(crate) fn step_layers(&self) -> i32 {
        (self.habitus.step_height / VOXEL_METRES).floor() as i32
    }

    /// The most layers a route drops.
    #[allow(clippy::cast_possible_truncation, reason = "bounded when sizing refuses a drop past a chunk")]
    pub(crate) fn drop_layers(&self) -> i32 {
        (self.drop_limit_m / VOXEL_METRES).floor().min(f32::from(i16::MAX)) as i32
    }

    /// The most an edge costs: the dearer of a straight and a diagonal step, and the dearer of a rise and a
    /// drop on it. A sum of u16s, so it fits a u32 whatever the content says.
    pub(crate) fn max_edge_cost(&self) -> u32 {
        u32::from(self.costs.walk.max(self.costs.diagonal)) + u32::from(self.costs.rise.max(self.costs.drop))
    }

    /// The least a walk can cost by each straight column it is across, and by each diagonal one, whatever edges it
    /// takes: the cheaper of a straight and a diagonal step, and the cheaper of a diagonal and two straight. Neither
    /// a rise nor a drop lowers a step, so no edge costs less than it brings the two down.
    pub(crate) fn least_apart(&self) -> [u32; 2] {
        let (walk, diagonal) = (u32::from(self.costs.walk), u32::from(self.costs.diagonal));
        [walk.min(diagonal), diagonal.min(2 * walk)]
    }

    /// Whether every step costs something: a field's cost must strictly grow along a route, or a pursuer
    /// following it downhill has no end.
    pub(crate) fn costs_are_positive(&self) -> bool {
        self.costs.walk > 0 && self.costs.diagonal > 0
    }

    /// How far the columns whose cells and edges read a voxel lie from its own along a horizontal axis, below it
    /// and above it: a box anchored in a column reads what it covers there and a column either way, as far as an
    /// edge sweeps it. Half the skin `Collider` ignores is ignored here: a sweep's samples add up with a rounding far
    /// smaller than the other half. The two differ where the anchor is off the column's middle.
    #[allow(clippy::cast_possible_truncation, reason = "content bounds a body's radius to a few metres")]
    pub(crate) fn columns_reading(&self) -> [i32; 2] {
        let offset = self.lattice().offset();
        let radius = (self.habitus.radius - 0.5 * SKIN) / VOXEL_METRES;
        // The lowest and the highest voxel a box in column 0 covers, standing and swept.
        let lowest = (offset - radius).floor() as i32 - 1;
        let highest = (offset + radius).floor() as i32 + 1;
        [highest, -lowest]
    }

    /// What an edge costs from a cell to another `rise` layers higher (negative for a drop), in direction
    /// `direction`.
    pub(crate) fn edge_cost(&self, direction: usize, rise: i32) -> u32 {
        let base = if direction < super::STRAIGHT { self.costs.walk } else { self.costs.diagonal };
        let extra = match rise.cmp(&0) {
            std::cmp::Ordering::Greater => self.costs.rise,
            std::cmp::Ordering::Less => self.costs.drop,
            std::cmp::Ordering::Equal => 0,
        };
        u32::from(base) + u32::from(extra)
    }
}

/// The classes of the loaded content: counted once, at load, and fixed at freeze.
#[derive(Debug)]
pub(crate) struct BodyClasses {
    classes: Box<[BodyClass]>,
}

impl BodyClasses {
    /// The classes of `bodies`, each distinct class once, in the order they first appear.
    pub(crate) fn of(bodies: impl IntoIterator<Item = BodyClass>) -> Self {
        let mut classes: Vec<BodyClass> = Vec::new();
        for body in bodies {
            if !classes.iter().any(|class| class.same_as(&body)) {
                classes.push(body);
            }
        }
        Self { classes: classes.into_boxed_slice() }
    }

    /// The class `body` falls in, by its number.
    pub(crate) fn class_of(&self, body: &BodyClass) -> Option<usize> {
        self.classes.iter().position(|class| class.same_as(body))
    }

    pub(crate) fn get(&self, class: usize) -> &BodyClass {
        &self.classes[class]
    }

    pub(crate) fn len(&self) -> usize {
        self.classes.len()
    }
}
