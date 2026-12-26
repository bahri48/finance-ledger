use super::money::Money;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ExpenseStatus {
    Posted,
    Voided,
}

impl ExpenseStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Posted => "posted",
            Self::Voided => "voided",
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ItemInput {
    pub name: String,
    pub qty: f64,
    pub unit: String,
    pub unit_price: i64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ExpenseItem {
    pub id: u64,
    pub expense_id: u64,
    pub item_name_snapshot: String,
    pub qty: f64,
    pub unit: String,
    pub unit_price: i64,
    pub subtotal: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AllocationInput {
    pub fund_id: u64,
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Allocation {
    pub id: u64,
    pub expense_id: u64,
    pub fund_id: u64,
    pub amount_used: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Expense {
    pub id: u64,
    pub code: String,
    pub idempotency_key: Option<String>,
    pub occurred_at: String,
    pub merchant_name: Option<String>,
    pub total_amount: Money,
    pub status: ExpenseStatus,
    pub void_reason: Option<String>,
    pub voided_at: Option<String>,
    pub voided_by: Option<u64>,
    pub replaced_by_expense_id: Option<u64>,
    pub revision_of_expense_id: Option<u64>,
    pub receipt_url: Option<String>,
    pub notes: Option<String>,
    pub created_by: Option<u64>,
}
