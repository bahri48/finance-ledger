use crate::domain::{
    Allocation, Expense, ExpenseItem, ExpenseStatus, ItemInput, Money,
};
pub use crate::domain::AllocationInput;
use crate::error::AppError;
use crate::repository::ledger_repo::{EntryType, FundLedgerEntry};
use crate::repository::{expense_repo, fund_repo, ledger_repo, State, Store};

#[derive(Debug, Clone)]
pub struct PostExpenseInput {
    pub code: String,
    pub idempotency_key: Option<String>,
    pub occurred_at: String,
    pub merchant_name: Option<String>,
    pub items: Vec<ItemInput>,
    pub allocations: Vec<AllocationInput>,
    pub receipt_url: Option<String>,
    pub notes: Option<String>,
    pub revision_of_expense_id: Option<u64>,
    pub actor_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct EditExpenseInput {
    pub expense_id: u64,
    pub new_expense: PostExpenseInput,
    pub correction_reason: String,
    pub actor_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct VoidExpenseInput {
    pub expense_id: u64,
    pub reason: String,
    pub idempotency_key: Option<String>,
    pub actor_id: Option<u64>,
}

pub struct ExpenseService {
    store: Store,
}

impl ExpenseService {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    pub fn post(&self, input: PostExpenseInput) -> Result<Expense, AppError> {
        let mut state = self.store.state.lock().expect("store lock poisoned");
        let backup = state.clone();
        match self.post_locked(&mut state, input) {
            Ok(expense) => Ok(expense),
            Err(error) => {
                *state = backup;
                Err(error)
            }
        }
    }

    fn post_locked(&self, state: &mut State, input: PostExpenseInput) -> Result<Expense, AppError> {
        if let Some(key) = &input.idempotency_key {
            if let Some(existing) = expense_repo::find_by_idempotency(state, key) {
                return Ok(existing);
            }
        }
        if expense_repo::find_by_code(state, &input.code).is_some() {
            return Err(AppError::conflict(format!(
                "Kode nota '{}' sudah terdaftar",
                input.code
            )));
        }
        if input.items.is_empty() {
            return Err(AppError::unprocessable("Daftar items tidak boleh kosong"));
        }
        if input.allocations.is_empty() {
            return Err(AppError::unprocessable(
                "Daftar allocations tidak boleh kosong",
            ));
        }

        let mut total = 0i64;
        let mut items = Vec::new();
        for item in &input.items {
            if !item.qty.is_finite() || item.qty <= 0.0 {
                return Err(AppError::unprocessable(
                    "Jumlah barang harus lebih besar dari nol",
                ));
            }
            if item.unit_price < 0 {
                return Err(AppError::unprocessable(
                    "Harga satuan tidak boleh bernilai negatif",
                ));
            }
            let subtotal = Money::round_item_subtotal(item.qty, item.unit_price);
            if let Some(next) = total.checked_add(subtotal) {
                total = next;
            } else {
                return Err(AppError::unprocessable("Total belanja melampaui batas angka"));
            }
            items.push(ExpenseItem {
                id: 0,
                expense_id: 0,
                item_name_snapshot: item.name.clone(),
                qty: item.qty,
                unit: item.unit.clone(),
                unit_price: item.unit_price,
                subtotal: Money(subtotal),
            });
        }

        let mut allocation_total = 0i64;
        let mut allocations = input.allocations.clone();
        allocations.sort_by_key(|allocation| allocation.fund_id);
        for allocation in &allocations {
            if allocation.amount <= 0 {
                return Err(AppError::unprocessable(
                    "Nominal dialokasikan harus lebih besar dari nol",
                ));
            }
            allocation_total = allocation_total
                .checked_add(allocation.amount)
                .ok_or_else(|| AppError::unprocessable("Total alokasi melampaui batas angka"))?;
        }
        if allocation_total != total {
            return Err(AppError::unprocessable(format!(
                "Total alokasi ({allocation_total}) tidak sama dengan total belanja ({total}); selisih {}",
                allocation_total - total
            )));
        }

        for allocation in &allocations {
            match fund_repo::find_by_id(state, allocation.fund_id) {
                Some(fund) if fund.status != crate::domain::FundStatus::Closed => {}
                Some(_) => {
                    return Err(AppError::conflict(format!(
                        "Fund {} sudah closed",
                        allocation.fund_id
                    )))
                }
                None => {
                    return Err(AppError::not_found(format!(
                        "Fund {} tidak ditemukan",
                        allocation.fund_id
                    )))
                }
            }
        }

        state.next_expense_id += 1;
        let expense = Expense {
            id: state.next_expense_id,
            code: input.code,
            idempotency_key: input.idempotency_key.clone(),
            occurred_at: input.occurred_at,
            merchant_name: input.merchant_name,
            total_amount: Money(total),
            status: ExpenseStatus::Posted,
            void_reason: None,
            voided_at: None,
            voided_by: None,
            replaced_by_expense_id: None,
            revision_of_expense_id: input.revision_of_expense_id,
            receipt_url: input.receipt_url,
            notes: input.notes,
            created_by: input.actor_id,
        };
        let expense = expense_repo::insert(state, expense)?;
        for item in &mut items {
            item.expense_id = expense.id;
        }
        expense_repo::insert_items(state, items);

        let mut allocation_rows = Vec::new();
        for (index, allocation) in allocations.iter().enumerate() {
            let mut fund = fund_repo::find_by_id(state, allocation.fund_id)
                .ok_or_else(|| AppError::not_found(format!("Fund {} tidak ditemukan", allocation.fund_id)))?;
            let before = fund.current_balance.0;
            let after = before - allocation.amount;
            if after < 0 && !fund.allow_overdraft {
                return Err(AppError::unprocessable(format!(
                    "Saldo tidak mencukupi untuk fund {}; tersedia {}, dibutuhkan {}",
                    fund.id, before, allocation.amount
                )));
            }
            fund.current_balance = Money(after);
            fund.apply_balance_status();
            fund_repo::update_balance(state, fund.id, fund)?;
            allocation_rows.push(Allocation {
                id: 0,
                expense_id: expense.id,
                fund_id: allocation.fund_id,
                amount_used: Money(allocation.amount),
            });
            let ledger_key = input.idempotency_key.as_deref().map(|key| {
                format!("expense_debit:{key}:fund:{}:allocation:{index}", allocation.fund_id)
            });
            ledger_repo::insert(
                state,
                FundLedgerEntry {
                    id: 0,
                    idempotency_key: ledger_key,
                    fund_id: allocation.fund_id,
                    entry_type: EntryType::Debit,
                    amount: allocation.amount,
                    balance_before: before,
                    balance_after: after,
                    ref_table: "expenses".to_string(),
                    ref_id: expense.id,
                    actor_id: input.actor_id,
                    notes: None,
                },
            );
        }
        expense_repo::insert_allocations(state, allocation_rows);
        Ok(expense_repo::find_by_id(state, expense.id).expect("just inserted expense"))
    }

    pub fn void(&self, input: VoidExpenseInput) -> Result<Expense, AppError> {
        if input.reason.trim().is_empty() {
            return Err(AppError::bad_request("alasan_void wajib diisi"));
        }
        let mut state = self.store.state.lock().expect("store lock poisoned");
        let backup = state.clone();
        let mut expense = expense_repo::find_by_id(&state, input.expense_id)
            .ok_or_else(|| AppError::not_found(format!("Expense {} tidak ditemukan", input.expense_id)))?;
        if expense.status == ExpenseStatus::Voided {
            return Err(AppError::conflict("Pengeluaran sudah dibatalkan"));
        }
        let allocations = expense_repo::allocations_for_expense(&state, expense.id);
        for allocation in allocations {
            let mut fund = fund_repo::find_by_id(&state, allocation.fund_id)
                .ok_or_else(|| AppError::not_found(format!("Fund {} tidak ditemukan", allocation.fund_id)))?;
            let before = fund.current_balance.0;
            let after = before + allocation.amount_used.0;
            fund.current_balance = Money(after);
            fund.apply_balance_status();
            fund_repo::update_balance(&mut state, fund.id, fund)?;
            ledger_repo::insert(
                &mut state,
                FundLedgerEntry {
                    id: 0,
                    idempotency_key: input.idempotency_key.as_deref().map(|key| {
                        format!("expense_reversal:{key}:fund:{}", allocation.fund_id)
                    }),
                    fund_id: allocation.fund_id,
                    entry_type: EntryType::Reversal,
                    amount: allocation.amount_used.0,
                    balance_before: before,
                    balance_after: after,
                    ref_table: "expenses".to_string(),
                    ref_id: expense.id,
                    actor_id: input.actor_id,
                    notes: Some(input.reason.clone()),
                },
            );
        }
        expense.status = ExpenseStatus::Voided;
        expense.void_reason = Some(input.reason);
        expense.voided_at = Some(now());
        expense.voided_by = input.actor_id;
        match expense_repo::update(&mut state, expense.clone()) {
            Ok(()) => Ok(expense),
            Err(error) => {
                *state = backup;
                Err(error)
            }
        }
    }

    pub fn edit(&self, input: EditExpenseInput) -> Result<Expense, AppError> {
        if input.correction_reason.trim().is_empty() {
            return Err(AppError::bad_request("alasan_koreksi wajib diisi"));
        }
        let mut state = self.store.state.lock().expect("store lock poisoned");
        let old = expense_repo::find_by_id(&state, input.expense_id)
            .ok_or_else(|| AppError::not_found(format!("Expense {} tidak ditemukan", input.expense_id)))?;
        if old.code == input.new_expense.code {
            return Err(AppError::unprocessable(
                "Kode nota baru harus berbeda dari kode nota lama",
            ));
        }

        let backup = state.clone();
        match self.edit_locked(&mut state, input) {
            Ok(expense) => Ok(expense),
            Err(error) => {
                *state = backup;
                Err(error)
            }
        }
    }

    fn edit_locked(&self, state: &mut State, input: EditExpenseInput) -> Result<Expense, AppError> {
        let mut old = expense_repo::find_by_id(state, input.expense_id)
            .ok_or_else(|| AppError::not_found(format!("Expense {} tidak ditemukan", input.expense_id)))?;
        if old.status == ExpenseStatus::Voided {
            return Err(AppError::conflict("Pengeluaran lama sudah dibatalkan"));
        }
        let allocations = expense_repo::allocations_for_expense(state, old.id);
        for allocation in allocations {
            let mut fund = fund_repo::find_by_id(state, allocation.fund_id)
                .ok_or_else(|| AppError::not_found(format!("Fund {} tidak ditemukan", allocation.fund_id)))?;
            let before = fund.current_balance.0;
            let after = before + allocation.amount_used.0;
            fund.current_balance = Money(after);
            fund.apply_balance_status();
            fund_repo::update_balance(state, fund.id, fund)?;
            ledger_repo::insert(
                state,
                FundLedgerEntry {
                    id: 0,
                    idempotency_key: None,
                    fund_id: allocation.fund_id,
                    entry_type: EntryType::Reversal,
                    amount: allocation.amount_used.0,
                    balance_before: before,
                    balance_after: after,
                    ref_table: "expenses".to_string(),
                    ref_id: old.id,
                    actor_id: input.actor_id,
                    notes: Some(input.correction_reason.clone()),
                },
            );
        }
        old.status = ExpenseStatus::Voided;
        old.void_reason = Some(input.correction_reason.clone());
        old.voided_at = Some(now());
        old.voided_by = input.actor_id;
        expense_repo::update(state, old.clone())?;

        let mut new_input = input.new_expense;
        new_input.revision_of_expense_id = Some(old.id);
        let replacement = self.post_locked(state, new_input)?;
        let mut old = expense_repo::find_by_id(state, old.id).expect("old expense");
        old.replaced_by_expense_id = Some(replacement.id);
        expense_repo::update(state, old)?;
        Ok(replacement)
    }
}

fn now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    millis.to_string()
}
