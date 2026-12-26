use super::money::Money;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FundStatus {
    Active,
    Depleted,
    Closed,
}

impl FundStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Depleted => "depleted",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Fund {
    pub id: u64,
    pub idempotency_key: Option<String>,
    pub name: String,
    pub source_type: String,
    pub received_at: String,
    pub initial_amount: Money,
    pub current_balance: Money,
    pub allow_overdraft: bool,
    pub status: FundStatus,
    pub notes: Option<String>,
    pub created_by: Option<u64>,
}

impl Fund {
    pub fn apply_balance_status(&mut self) {
        if self.status != FundStatus::Closed {
            self.status = if self.current_balance.0 == 0 {
                FundStatus::Depleted
            } else if self.current_balance.0 > 0 || self.allow_overdraft {
                FundStatus::Active
            } else {
                FundStatus::Depleted
            };
        }
    }
}
