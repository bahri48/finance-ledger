use super::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryType {
    Credit,
    Debit,
    Reversal,
    Adjustment,
}

impl EntryType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Credit => "credit",
            Self::Debit => "debit",
            Self::Reversal => "reversal",
            Self::Adjustment => "adjustment",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundLedgerEntry {
    pub id: u64,
    pub idempotency_key: Option<String>,
    pub fund_id: u64,
    pub entry_type: EntryType,
    pub amount: i64,
    pub balance_before: i64,
    pub balance_after: i64,
    pub ref_table: String,
    pub ref_id: u64,
    pub actor_id: Option<u64>,
    pub notes: Option<String>,
}

pub fn insert(state: &mut State, mut entry: FundLedgerEntry) -> u64 {
    if entry.id == 0 {
        state.next_ledger_id += 1;
        entry.id = state.next_ledger_id;
    }
    state.ledgers.push(entry);
    state.next_ledger_id
}
