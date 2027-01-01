//! A line of the drawing that another line drawn across it takes: which wire it carries and where it is crossed. What a
//! cable's slash takes, and the points a PLC card's channels land on.

use ecad_model::{CorePosition, Pt, RouteId, WireId};

/// A line the slash takes: the wire it carries, or the line itself while it has no wire yet (a
/// loose line).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    /// The route crossed.
    pub route: RouteId,
    /// Where a core on it sits: the wire the route carries, else the route.
    pub position: CorePosition,
    /// Its first crossing point on the slash.
    pub at: Pt,
    /// The distance from the slash's first point to `at`.
    pub along: f64,
}

impl Crossing {
    /// The wire crossed, when the line carries one.
    pub fn wire(&self) -> Option<WireId> {
        self.position.wire()
    }
}
