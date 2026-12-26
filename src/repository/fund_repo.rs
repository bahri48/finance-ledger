use crate::domain::Fund;
use crate::error::AppError;
use super::State;

pub fn find_by_id(state: &State, fund_id: u64) -> Option<Fund> {
    state.funds.iter().find(|fund| fund.id == fund_id).cloned()
}

pub fn find_by_idempotency(state: &State, key: &str) -> Option<Fund> {
    state
        .funds
        .iter()
        .find(|fund| fund.idempotency_key.as_deref() == Some(key))
        .cloned()
}

pub fn insert(state: &mut State, mut fund: Fund) -> Result<Fund, AppError> {
    if state.next_fund_id < fund.id {
        state.next_fund_id = fund.id;
    }
    if fund.id == 0 {
        state.next_fund_id += 1;
        fund.id = state.next_fund_id;
    }
    state.funds.push(fund.clone());
    Ok(fund)
}

pub fn update_balance(state: &mut State, fund_id: u64, fund: Fund) -> Result<(), AppError> {
    let found = state
        .funds
        .iter_mut()
        .find(|stored| stored.id == fund_id)
        .ok_or_else(|| AppError::not_found(format!("Fund {fund_id} tidak ditemukan")))?;
    *found = fund;
    Ok(())
}
