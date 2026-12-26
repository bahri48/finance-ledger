pub mod expense_repo;
pub mod fund_repo;
pub mod ledger_repo;

use std::sync::{Arc, Mutex};
use crate::domain::{Allocation, Expense, ExpenseItem, Fund};
use crate::repository::ledger_repo::FundLedgerEntry;

#[derive(Debug, Clone, Default)]
pub struct State {
    pub funds: Vec<Fund>,
    pub expenses: Vec<Expense>,
    pub items: Vec<ExpenseItem>,
    pub allocations: Vec<Allocation>,
    pub ledgers: Vec<FundLedgerEntry>,
    pub next_fund_id: u64,
    pub next_expense_id: u64,
    pub next_item_id: u64,
    pub next_allocation_id: u64,
    pub next_ledger_id: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Store {
    pub state: Arc<Mutex<State>>,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> State {
        self.state.lock().expect("store lock poisoned").clone()
    }
}
