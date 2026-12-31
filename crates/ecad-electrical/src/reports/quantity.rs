//! A quantity on the BOM.

use serde_json::{Value, json};
use std::fmt;

/// A quantity in thousandths: a count of pieces, or metres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Qty(pub u64);

impl Qty {
    pub const ONE: Qty = Qty(1000);

    /// A whole count.
    pub fn count(n: usize) -> Qty {
        Qty(u64::try_from(n).unwrap_or(u64::MAX / 1000).saturating_mul(1000))
    }

    /// Whether it is a whole number.
    pub fn whole(self) -> bool {
        self.0.is_multiple_of(1000)
    }

    /// The sum, or `None` on overflow (never a panic).
    pub fn checked_add(self, o: Qty) -> Option<Qty> {
        self.0.checked_add(o.0).map(Qty)
    }

    /// The product with a count, or `None` on overflow.
    pub fn checked_mul(self, n: usize) -> Option<Qty> {
        u64::try_from(n).ok().and_then(|n| self.0.checked_mul(n)).map(Qty)
    }

    /// As a JSON number: whole numbers as integers, others with their decimals.
    pub fn json(self) -> Value {
        if self.whole() { json!(self.0 / 1000) } else { json!(self.0 as f64 / 1000.0) }
    }
}

impl fmt::Display for Qty {
    /// `4`, `5.6`, `0.75`: at most three decimals, trailing zeros trimmed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (w, r) = (self.0 / 1000, self.0 % 1000);
        if r == 0 {
            return write!(f, "{w}");
        }
        let frac = format!("{r:03}");
        write!(f, "{w}.{}", frac.trim_end_matches('0'))
    }
}
