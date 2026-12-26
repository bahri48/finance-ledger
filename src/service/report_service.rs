use crate::domain::{ExpenseStatus, Fund};
use crate::error::AppError;
use crate::repository::Store;
use crate::repository::ledger_repo::EntryType;

#[derive(Debug, Clone, serde::Serialize)]
pub struct FundMutationSummary {
    pub id: u64,
    pub entry_type: String,
    pub amount: i64,
    pub balance_before: i64,
    pub balance_after: i64,
    pub ref_table: String,
    pub ref_id: u64,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FundTrace {
    pub fund: Fund,
    pub mutations: Vec<FundMutationSummary>,
    pub total_used: i64,
    pub total_reversed: i64,
    pub total_adjustments: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FundFundingSummary {
    pub fund_id: u64,
    pub fund_name: String,
    pub amount: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ItemTrace {
    pub keyword: String,
    pub total_qty: f64,
    pub frequency: u64,
    pub average_unit_price: f64,
    pub total_spending: i64,
    pub funding_sources: Vec<FundFundingSummary>,
}

pub struct ReportService {
    store: Store,
}

impl ReportService {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    pub fn trace_fund(&self, fund_id: u64) -> Result<FundTrace, AppError> {
        let state = self.store.state.lock().expect("store lock poisoned");
        let fund = state
            .funds
            .iter()
            .find(|fund| fund.id == fund_id)
            .cloned()
            .ok_or_else(|| AppError::not_found(format!("Fund {fund_id} tidak ditemukan")))?;

        let mut mutations: Vec<_> = state
            .ledgers
            .iter()
            .filter(|entry| entry.fund_id == fund_id)
            .rev()
            .map(|entry| FundMutationSummary {
                id: entry.id,
                entry_type: entry.entry_type.as_str().to_string(),
                amount: entry.amount,
                balance_before: entry.balance_before,
                balance_after: entry.balance_after,
                ref_table: entry.ref_table.clone(),
                ref_id: entry.ref_id,
                notes: entry.notes.clone(),
            })
            .collect();
        mutations.sort_by_key(|mutation| std::cmp::Reverse(mutation.id));

        let mut total_used = 0i64;
        let mut total_reversed = 0i64;
        let mut total_adjustments = 0i64;
        for entry in state
            .ledgers
            .iter()
            .filter(|entry| entry.fund_id == fund_id)
        {
            match entry.entry_type {
                EntryType::Debit => total_used = total_used.saturating_add(entry.amount),
                EntryType::Reversal => total_reversed = total_reversed.saturating_add(entry.amount),
                EntryType::Adjustment => {
                    total_adjustments = total_adjustments.saturating_add(entry.amount)
                }
                EntryType::Credit => {}
            }
        }

        Ok(FundTrace {
            fund,
            mutations,
            total_used,
            total_reversed,
            total_adjustments,
        })
    }

    pub fn trace_item(
        &self,
        keyword: &str,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> ItemTrace {
        let state = self.store.state.lock().expect("store lock poisoned");
        let keyword_lower = keyword.to_lowercase();
        let mut qty = 0.0f64;
        let mut frequency = 0u64;
        let mut unit_price_sum = 0.0f64;
        let mut spending = 0i64;
        let mut expense_ids = Vec::new();

        for item in &state.items {
            let expense = match state
                .expenses
                .iter()
                .find(|expense| expense.id == item.expense_id)
            {
                Some(expense) if expense.status == ExpenseStatus::Posted => expense,
                _ => continue,
            };
            if item
                .item_name_snapshot
                .to_lowercase()
                .contains(&keyword_lower)
                && date_in_range(&expense.occurred_at, from_date, to_date)
            {
                qty += item.qty;
                frequency += 1;
                unit_price_sum += item.unit_price as f64;
                spending = spending.saturating_add(item.subtotal.0);
                if !expense_ids.contains(&expense.id) {
                    expense_ids.push(expense.id);
                }
            }
        }

        let mut funding: Vec<(u64, i64)> = Vec::new();
        for expense_id in expense_ids {
            for allocation in state
                .allocations
                .iter()
                .filter(|allocation| allocation.expense_id == expense_id)
            {
                if let Some((_, amount)) = funding
                    .iter_mut()
                    .find(|(fund_id, _)| *fund_id == allocation.fund_id)
                {
                    *amount = amount.saturating_add(allocation.amount_used.0);
                } else {
                    funding.push((allocation.fund_id, allocation.amount_used.0));
                }
            }
        }
        funding.sort_by_key(|(fund_id, _)| *fund_id);
        let funding_sources = funding
            .into_iter()
            .map(|(fund_id, amount)| {
                let fund_name = state
                    .funds
                    .iter()
                    .find(|fund| fund.id == fund_id)
                    .map(|fund| fund.name.clone())
                    .unwrap_or_default();
                FundFundingSummary {
                    fund_id,
                    fund_name,
                    amount,
                }
            })
            .collect();

        ItemTrace {
            keyword: keyword.to_string(),
            total_qty: qty,
            frequency,
            average_unit_price: if frequency == 0 {
                0.0
            } else {
                unit_price_sum / frequency as f64
            },
            total_spending: spending,
            funding_sources,
        }
    }
}

fn date_in_range(occurred_at: &str, from_date: Option<&str>, to_date: Option<&str>) -> bool {
    if let Some(from) = from_date {
        if occurred_at < from {
            return false;
        }
    }
    if let Some(to) = to_date {
        if occurred_at > to {
            return false;
        }
    }
    true
}
