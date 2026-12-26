use crate::domain::{Fund, FundStatus, Money};
use crate::error::AppError;
use crate::repository::ledger_repo::{EntryType, FundLedgerEntry};
use crate::repository::{fund_repo, ledger_repo, Store};

#[derive(Debug, Clone)]
pub struct CreateFundInput {
    pub idempotency_key: Option<String>,
    pub name: String,
    pub source_type: String,
    pub received_at: String,
    pub initial_amount: i64,
    pub allow_overdraft: bool,
    pub notes: Option<String>,
    pub actor_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct AdjustmentInput {
    pub fund_id: u64,
    pub actual_balance: i64,
    pub reason: String,
    pub idempotency_key: Option<String>,
    pub actor_id: Option<u64>,
}

pub struct FundService {
    store: Store,
}

impl FundService {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    pub fn create(&self, input: CreateFundInput) -> Result<Fund, AppError> {
        if input.initial_amount <= 0 {
            return Err(AppError::unprocessable(
                "nominal_awal harus lebih besar dari nol",
            ));
        }

        let mut state = self.store.state.lock().expect("store lock poisoned");
        if let Some(key) = &input.idempotency_key {
            if let Some(existing) = fund_repo::find_by_idempotency(&state, key) {
                return Ok(existing);
            }
        }

        state.next_fund_id += 1;
        let fund = Fund {
            id: state.next_fund_id,
            idempotency_key: input.idempotency_key.clone(),
            name: input.name,
            source_type: input.source_type,
            received_at: input.received_at,
            initial_amount: Money(input.initial_amount),
            current_balance: Money(input.initial_amount),
            allow_overdraft: input.allow_overdraft,
            status: FundStatus::Active,
            notes: input.notes,
            created_by: input.actor_id,
        };
        fund_repo::insert(&mut state, fund.clone())?;

        let ledger_key = input
            .idempotency_key
            .as_deref()
            .map(|key| format!("fund_credit:{key}"));
        ledger_repo::insert(
            &mut state,
            FundLedgerEntry {
                id: 0,
                idempotency_key: ledger_key,
                fund_id: fund.id,
                entry_type: EntryType::Credit,
                amount: input.initial_amount,
                balance_before: 0,
                balance_after: input.initial_amount,
                ref_table: "funds".to_string(),
                ref_id: fund.id,
                actor_id: input.actor_id,
                notes: None,
            },
        );
        Ok(fund)
    }

    pub fn adjust(&self, input: AdjustmentInput) -> Result<Fund, AppError> {
        if input.reason.trim().is_empty() {
            return Err(AppError::bad_request("alasan_penyesuaian wajib diisi"));
        }
        let mut state = self.store.state.lock().expect("store lock poisoned");
        if let Some(key) = &input.idempotency_key {
            if let Some(existing) = state.ledgers.iter().find(|entry| {
                entry.idempotency_key.as_deref() == Some(key)
                    && entry.entry_type == EntryType::Adjustment
            }) {
                if let Some(fund) = fund_repo::find_by_id(&state, existing.fund_id) {
                    return Ok(fund);
                }
            }
        }

        let mut fund = fund_repo::find_by_id(&state, input.fund_id)
            .ok_or_else(|| AppError::not_found(format!("Fund {} tidak ditemukan", input.fund_id)))?;
        let difference = input.actual_balance - fund.current_balance.0;
        if difference == 0 {
            return Err(AppError::unprocessable("Tidak ada perubahan saldo"));
        }
        if input.actual_balance < 0 && !fund.allow_overdraft {
            return Err(AppError::unprocessable(
                "Saldo aktual negatif tidak diizinkan untuk fund ini",
            ));
        }
        let before = fund.current_balance.0;
        fund.current_balance = Money(input.actual_balance);
        fund.apply_balance_status();
        fund_repo::update_balance(&mut state, fund.id, fund.clone())?;
        ledger_repo::insert(
            &mut state,
            FundLedgerEntry {
                id: 0,
                idempotency_key: input.idempotency_key,
                fund_id: fund.id,
                entry_type: EntryType::Adjustment,
                amount: difference.abs(),
                balance_before: before,
                balance_after: input.actual_balance,
                ref_table: "funds".to_string(),
                ref_id: fund.id,
                actor_id: input.actor_id,
                notes: Some(input.reason),
            },
        );
        Ok(fund)
    }
}
