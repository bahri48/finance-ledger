#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, serde::Serialize)]
#[serde(transparent)]
pub struct Money(pub i64);

impl Money {
    pub fn as_i64(self) -> i64 {
        self.0
    }

    pub fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    pub fn round_item_subtotal(qty: f64, unit_price: i64) -> i64 {
        ((qty * unit_price as f64).round()) as i64
    }
}
