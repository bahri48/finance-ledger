use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};

use crate::{
    domain::{AllocationInput, Expense, Fund, ItemInput},
    error::AppError,
    repository::Store,
    service::{
        AdjustmentInput, CreateFundInput, EditExpenseInput, ExpenseService, FundService,
        PostExpenseInput, ReportService, VoidExpenseInput,
    },
};

#[derive(Clone)]
struct ApiState {
    store: Store,
}

#[derive(Debug, Deserialize)]
struct CreateFundRequest {
    idempotency_key: Option<String>,
    name: String,
    source_type: String,
    received_at: String,
    initial_amount: i64,
    #[serde(default)]
    allow_overdraft: bool,
    notes: Option<String>,
    actor_id: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct AdjustmentRequest {
    actual_balance: i64,
    reason: String,
    idempotency_key: Option<String>,
    actor_id: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct PostExpenseRequest {
    code: String,
    idempotency_key: Option<String>,
    occurred_at: String,
    merchant_name: Option<String>,
    items: Vec<ItemInput>,
    allocations: Vec<AllocationInput>,
    receipt_url: Option<String>,
    notes: Option<String>,
    actor_id: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct VoidExpenseRequest {
    reason: String,
    idempotency_key: Option<String>,
    actor_id: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct EditExpenseRequest {
    code: String,
    idempotency_key: Option<String>,
    occurred_at: String,
    merchant_name: Option<String>,
    items: Vec<ItemInput>,
    allocations: Vec<AllocationInput>,
    receipt_url: Option<String>,
    notes: Option<String>,
    correction_reason: String,
    actor_id: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ItemTraceQuery {
    keyword: String,
    from_date: Option<String>,
    to_date: Option<String>,
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
}

#[derive(Debug, Serialize)]
struct ExpenseMutationResponse {
    expense: Expense,
    funds: Vec<Fund>,
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    error: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match self.status_code() {
            400 => StatusCode::BAD_REQUEST,
            404 => StatusCode::NOT_FOUND,
            409 => StatusCode::CONFLICT,
            422 => StatusCode::UNPROCESSABLE_ENTITY,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (
            status,
            Json(ErrorResponse {
                error: self.to_string(),
            }),
        )
            .into_response()
    }
}

pub fn router(store: Store) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/funds", post(create_fund))
        .route("/api/funds/{fund_id}/adjustments", post(adjust_fund))
        .route("/api/funds/{fund_id}/trace", get(trace_fund))
        .route("/api/expenses", post(post_expense))
        .route("/api/expenses/{expense_id}/void", post(void_expense))
        .route("/api/expenses/{expense_id}/revisions", post(edit_expense))
        .route("/api/items/trace", get(trace_item))
        .with_state(ApiState { store })
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn create_fund(
    State(state): State<ApiState>,
    Json(request): Json<CreateFundRequest>,
) -> Result<Json<Fund>, AppError> {
    let fund = FundService::new(state.store).create(CreateFundInput {
        idempotency_key: request.idempotency_key,
        name: request.name,
        source_type: request.source_type,
        received_at: request.received_at,
        initial_amount: request.initial_amount,
        allow_overdraft: request.allow_overdraft,
        notes: request.notes,
        actor_id: request.actor_id,
    })?;
    Ok(Json(fund))
}

async fn adjust_fund(
    State(state): State<ApiState>,
    Path(fund_id): Path<u64>,
    Json(request): Json<AdjustmentRequest>,
) -> Result<Json<Fund>, AppError> {
    let fund = FundService::new(state.store).adjust(AdjustmentInput {
        fund_id,
        actual_balance: request.actual_balance,
        reason: request.reason,
        idempotency_key: request.idempotency_key,
        actor_id: request.actor_id,
    })?;
    Ok(Json(fund))
}

async fn trace_fund(
    State(state): State<ApiState>,
    Path(fund_id): Path<u64>,
) -> Result<impl IntoResponse, AppError> {
    Ok(Json(ReportService::new(state.store).trace_fund(fund_id)?))
}

async fn post_expense(
    State(state): State<ApiState>,
    Json(request): Json<PostExpenseRequest>,
) -> Result<Json<ExpenseMutationResponse>, AppError> {
    let store = state.store;
    let expense = ExpenseService::new(store.clone()).post(PostExpenseInput {
        code: request.code,
        idempotency_key: request.idempotency_key,
        occurred_at: request.occurred_at,
        merchant_name: request.merchant_name,
        items: request.items,
        allocations: request.allocations,
        receipt_url: request.receipt_url,
        notes: request.notes,
        revision_of_expense_id: None,
        actor_id: request.actor_id,
    })?;
    let funds = funds_for_expense(&store, &expense);
    Ok(Json(ExpenseMutationResponse { expense, funds }))
}

async fn void_expense(
    State(state): State<ApiState>,
    Path(expense_id): Path<u64>,
    Json(request): Json<VoidExpenseRequest>,
) -> Result<Json<ExpenseMutationResponse>, AppError> {
    let store = state.store;
    let expense = ExpenseService::new(store.clone()).void(VoidExpenseInput {
        expense_id,
        reason: request.reason,
        idempotency_key: request.idempotency_key,
        actor_id: request.actor_id,
    })?;
    let funds = funds_for_expense(&store, &expense);
    Ok(Json(ExpenseMutationResponse { expense, funds }))
}

async fn edit_expense(
    State(state): State<ApiState>,
    Path(expense_id): Path<u64>,
    Json(request): Json<EditExpenseRequest>,
) -> Result<Json<ExpenseMutationResponse>, AppError> {
    let store = state.store;
    let expense = ExpenseService::new(store.clone()).edit(EditExpenseInput {
        expense_id,
        new_expense: PostExpenseInput {
            code: request.code,
            idempotency_key: request.idempotency_key,
            occurred_at: request.occurred_at,
            merchant_name: request.merchant_name,
            items: request.items,
            allocations: request.allocations,
            receipt_url: request.receipt_url,
            notes: request.notes,
            revision_of_expense_id: None,
            actor_id: request.actor_id,
        },
        correction_reason: request.correction_reason,
        actor_id: request.actor_id,
    })?;
    let funds = funds_for_expense(&store, &expense);
    Ok(Json(ExpenseMutationResponse { expense, funds }))
}

async fn trace_item(
    State(state): State<ApiState>,
    Query(query): Query<ItemTraceQuery>,
) -> Result<impl IntoResponse, AppError> {
    if query.keyword.trim().is_empty() {
        return Err(AppError::bad_request("keyword wajib diisi"));
    }
    let trace = ReportService::new(state.store).trace_item(
        &query.keyword,
        query.from_date.as_deref(),
        query.to_date.as_deref(),
    );
    Ok(Json(trace))
}

fn funds_for_expense(store: &Store, expense: &Expense) -> Vec<Fund> {
    let state = store.snapshot();
    let mut fund_ids: Vec<_> = state
        .allocations
        .iter()
        .filter(|allocation| allocation.expense_id == expense.id)
        .map(|allocation| allocation.fund_id)
        .collect();
    fund_ids.sort_unstable();
    fund_ids.dedup();
    state
        .funds
        .into_iter()
        .filter(|fund| fund_ids.contains(&fund.id))
        .collect()
}
