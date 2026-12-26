use crate::domain::{Allocation, Expense, ExpenseItem};
use crate::error::AppError;
use super::State;

pub fn find_by_id(state: &State, expense_id: u64) -> Option<Expense> {
    state.expenses.iter().find(|expense| expense.id == expense_id).cloned()
}

pub fn find_by_idempotency(state: &State, key: &str) -> Option<Expense> {
    state
        .expenses
        .iter()
        .find(|expense| expense.idempotency_key.as_deref() == Some(key))
        .cloned()
}

pub fn find_by_code(state: &State, code: &str) -> Option<Expense> {
    state.expenses.iter().find(|expense| expense.code == code).cloned()
}

pub fn insert(state: &mut State, mut expense: Expense) -> Result<Expense, AppError> {
    if state.expenses.iter().any(|stored| stored.code == expense.code) {
        return Err(AppError::conflict(format!(
            "Kode nota '{}' sudah terdaftar",
            expense.code
        )));
    }
    if expense.id == 0 {
        state.next_expense_id += 1;
        expense.id = state.next_expense_id;
    }
    state.expenses.push(expense.clone());
    Ok(expense)
}

pub fn update(state: &mut State, expense: Expense) -> Result<(), AppError> {
    let found = state
        .expenses
        .iter_mut()
        .find(|stored| stored.id == expense.id)
        .ok_or_else(|| AppError::not_found(format!("Expense {} tidak ditemukan", expense.id)))?;
    *found = expense;
    Ok(())
}

pub fn insert_items(state: &mut State, mut items: Vec<ExpenseItem>) -> Vec<ExpenseItem> {
    for item in &mut items {
        state.next_item_id += 1;
        item.id = state.next_item_id;
        state.items.push(item.clone());
    }
    items
}

pub fn insert_allocations(state: &mut State, mut allocations: Vec<Allocation>) -> Vec<Allocation> {
    for allocation in &mut allocations {
        state.next_allocation_id += 1;
        allocation.id = state.next_allocation_id;
        state.allocations.push(allocation.clone());
    }
    allocations
}

pub fn allocations_for_expense(state: &State, expense_id: u64) -> Vec<Allocation> {
    let mut allocations: Vec<_> = state
        .allocations
        .iter()
        .filter(|allocation| allocation.expense_id == expense_id)
        .cloned()
        .collect();
    allocations.sort_by_key(|allocation| allocation.fund_id);
    allocations
}

pub fn items_for_expense(state: &State, expense_id: u64) -> Vec<ExpenseItem> {
    state
        .items
        .iter()
        .filter(|item| item.expense_id == expense_id)
        .cloned()
        .collect()
}
