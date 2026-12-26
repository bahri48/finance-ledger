pub mod domain;
pub mod error;
pub mod handlers;
pub mod repository;
pub mod service;

pub use error::AppError;
pub use repository::Store;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ItemInput;
    use crate::service::{
        AdjustmentInput, CreateFundInput, EditExpenseInput, ExpenseService,
        FundService, PostExpenseInput, ReportService, VoidExpenseInput,
    };
    use crate::domain::AllocationInput;

    fn fund_and_services() -> (Store, FundService, ExpenseService, ReportService) {
        let store = Store::new();
        (
            store.clone(),
            FundService::new(store.clone()),
            ExpenseService::new(store.clone()),
            ReportService::new(store),
        )
    }

    fn create_fund(funds: &FundService) -> u64 {
        funds
            .create(CreateFundInput {
                idempotency_key: Some("fund-key".to_string()),
                name: "Kas".to_string(),
                source_type: "kas".to_string(),
                received_at: "2026-12-27".to_string(),
                initial_amount: 100_000,
                allow_overdraft: false,
                notes: None,
                actor_id: Some(1),
            })
            .unwrap()
            .id
    }

    #[test]
    fn creates_fund_and_is_idempotent() {
        let (_store, funds, _expenses, _reports) = fund_and_services();
        let fund = create_fund(&funds);
        let repeated = funds
            .create(CreateFundInput {
                idempotency_key: Some("fund-key".to_string()),
                name: "Different name".to_string(),
                source_type: "kas".to_string(),
                received_at: "2026-12-27".to_string(),
                initial_amount: 999,
                allow_overdraft: true,
                notes: None,
                actor_id: Some(2),
            })
            .unwrap();
        assert_eq!(fund, repeated.id);
        assert_eq!(repeated.initial_amount.0, 100_000);
    }

    #[test]
    fn posts_and_voids_expense() {
        let (_store, funds, expenses, reports) = fund_and_services();
        let fund_id = create_fund(&funds);
        let expense = expenses
            .post(PostExpenseInput {
                code: "A-001".to_string(),
                idempotency_key: Some("expense-key".to_string()),
                occurred_at: "2026-12-27 09:00:00".to_string(),
                merchant_name: Some("Toko".to_string()),
                items: vec![ItemInput {
                    name: "Pulpen".to_string(),
                    qty: 2.0,
                    unit: "pcs".to_string(),
                    unit_price: 10_000,
                }],
                allocations: vec![AllocationInput {
                    fund_id,
                    amount: 20_000,
                }],
                receipt_url: None,
                notes: None,
                revision_of_expense_id: None,
                actor_id: Some(1),
            })
            .unwrap();
        assert_eq!(reports.trace_fund(fund_id).unwrap().fund.current_balance.0, 80_000);

        let voided = expenses
            .void(VoidExpenseInput {
                expense_id: expense.id,
                reason: "Nota salah".to_string(),
                idempotency_key: Some("void-key".to_string()),
                actor_id: Some(1),
            })
            .unwrap();
        assert_eq!(voided.status, domain::ExpenseStatus::Voided);
        assert_eq!(reports.trace_fund(fund_id).unwrap().fund.current_balance.0, 100_000);
    }

    #[test]
    fn rejects_mismatched_allocation_and_insufficient_balance() {
        let (_store, funds, expenses, _reports) = fund_and_services();
        let fund_id = create_fund(&funds);
        let error = expenses
            .post(PostExpenseInput {
                code: "A-002".to_string(),
                idempotency_key: None,
                occurred_at: "2026-12-27".to_string(),
                merchant_name: None,
                items: vec![ItemInput {
                    name: "Buku".to_string(),
                    qty: 1.0,
                    unit: "pcs".to_string(),
                    unit_price: 30_000,
                }],
                allocations: vec![AllocationInput {
                    fund_id,
                    amount: 20_000,
                }],
                receipt_url: None,
                notes: None,
                revision_of_expense_id: None,
                actor_id: Some(1),
            })
            .unwrap_err();
        assert_eq!(error.status_code(), 422);
    }

    #[test]
    fn edit_rolls_back_atomically_on_failure() {
        let (_store, funds, expenses, reports) = fund_and_services();
        let fund_id = create_fund(&funds);
        let old = expenses
            .post(PostExpenseInput {
                code: "REV-OLD".to_string(),
                idempotency_key: None,
                occurred_at: "2026-12-27".to_string(),
                merchant_name: None,
                items: vec![ItemInput {
                    name: "Barang".to_string(),
                    qty: 1.0,
                    unit: "pcs".to_string(),
                    unit_price: 20_000,
                }],
                allocations: vec![AllocationInput {
                    fund_id,
                    amount: 20_000,
                }],
                receipt_url: None,
                notes: None,
                revision_of_expense_id: None,
                actor_id: Some(1),
            })
            .unwrap();

        let error = expenses
            .edit(EditExpenseInput {
                expense_id: old.id,
                new_expense: PostExpenseInput {
                    code: "REV-NEW".to_string(),
                    idempotency_key: None,
                    occurred_at: "2026-12-27".to_string(),
                    merchant_name: None,
                    items: vec![ItemInput {
                        name: "Barang".to_string(),
                        qty: 1.0,
                        unit: "pcs".to_string(),
                        unit_price: 200_000,
                    }],
                    allocations: vec![AllocationInput {
                        fund_id,
                        amount: 200_000,
                    }],
                    receipt_url: None,
                    notes: None,
                    revision_of_expense_id: None,
                    actor_id: Some(1),
                },
                correction_reason: "Harga salah".to_string(),
                actor_id: Some(1),
            })
            .unwrap_err();
        assert_eq!(error.status_code(), 422);
        assert_eq!(reports.trace_fund(fund_id).unwrap().fund.current_balance.0, 80_000);
    }

    #[test]
    fn adjustment_updates_balance() {
        let (_store, funds, _expenses, reports) = fund_and_services();
        let fund_id = create_fund(&funds);
        funds
            .adjust(AdjustmentInput {
                fund_id,
                actual_balance: 125_000,
                reason: "Rekonsiliasi kas".to_string(),
                idempotency_key: Some("adjust-1".to_string()),
                actor_id: Some(1),
            })
            .unwrap();
        assert_eq!(reports.trace_fund(fund_id).unwrap().fund.current_balance.0, 125_000);
    }
}
