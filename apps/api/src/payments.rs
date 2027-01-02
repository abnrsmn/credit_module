use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use storage::StoreError;

use crate::AppState;
use crate::auth::Analyst;
use crate::handlers::to_api_error;

type Failure = (StatusCode, String);

#[derive(Deserialize)]
pub struct NewPayment {
    /// Pesos, with at most two decimals.
    amount: f64,
    reference: String,
}

#[derive(Serialize)]
pub struct Receipt {
    payment_id: i64,
    interest: f64,
    principal: f64,
}

#[derive(Serialize)]
pub struct PaymentRow {
    reference: String,
    amount: f64,
    interest: f64,
    principal: f64,
    received_by: String,
}

#[derive(Serialize)]
pub struct History {
    outstanding: f64,
    payments: Vec<PaymentRow>,
}

fn pesos(centavos: i64) -> f64 {
    centavos as f64 / 100.0
}

/// None for anything that is not a whole number of centavos.
fn centavos(pesos: f64) -> Option<i64> {
    let exact = pesos * 100.0;
    let whole = exact.round();
    let valid = (1.0..=1e15).contains(&whole) && (exact - whole).abs() < 1e-6;
    valid.then_some(whole as i64)
}

fn not_found(error: StoreError) -> Failure {
    match error {
        StoreError::NotFound => (
            StatusCode::NOT_FOUND,
            "no loan for this application".to_string(),
        ),
        other => to_api_error(other),
    }
}

pub async fn pay(
    Analyst(name): Analyst,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<NewPayment>,
) -> Result<(StatusCode, Json<Receipt>), Failure> {
    let amount = centavos(body.amount).ok_or_else(|| to_api_error(StoreError::InvalidPayment))?;
    let receipt = state
        .store
        .pay(id, amount, &body.reference, &name)
        .await
        .map_err(not_found)?;
    Ok((
        StatusCode::CREATED,
        Json(Receipt {
            payment_id: receipt.payment_id,
            interest: pesos(receipt.interest),
            principal: pesos(receipt.principal),
        }),
    ))
}

pub async fn history(
    _analyst: Analyst,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<History>, Failure> {
    let history = state.store.history(id).await.map_err(not_found)?;
    let payments = history
        .payments
        .into_iter()
        .map(|p| PaymentRow {
            amount: pesos(p.interest + p.principal),
            interest: pesos(p.interest),
            principal: pesos(p.principal),
            reference: p.reference,
            received_by: p.received_by,
        })
        .collect();
    Ok(Json(History {
        outstanding: pesos(history.outstanding),
        payments,
    }))
}