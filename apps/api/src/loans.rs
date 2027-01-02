use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::Local;
use serde::Serialize;
use storage::{Installment, StoreError};

use crate::AppState;
use crate::auth::Analyst;
use crate::handlers::to_api_error;

#[derive(Serialize)]
pub struct Released {
    loan_id: i64,
}

/// Amounts are in pesos, like the rest of the API.
#[derive(Serialize)]
pub struct ScheduleRow {
    number: u32,
    due_date: String,
    payment: f64,
    principal: f64,
    interest: f64,
    balance: f64,
}

fn pesos(centavos: i64) -> f64 {
    centavos as f64 / 100.0
}

impl From<Installment> for ScheduleRow {
    fn from(item: Installment) -> Self {
        ScheduleRow {
            number: item.number,
            due_date: item.due_date.to_string(),
            payment: pesos(item.payment()),
            principal: pesos(item.principal),
            interest: pesos(item.interest),
            balance: pesos(item.balance),
        }
    }
}

/// The release date is the server's today. Callers cannot choose it.
pub async fn release(
    Analyst(name): Analyst,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<(StatusCode, Json<Released>), (StatusCode, String)> {
    let today = Local::now().date_naive();
    let loan_id = state
        .store
        .release(id, today, &name)
        .await
        .map_err(to_api_error)?;
    Ok((StatusCode::CREATED, Json(Released { loan_id })))
}

pub async fn schedule(
    _analyst: Analyst,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<ScheduleRow>>, (StatusCode, String)> {
    let rows = state
        .store
        .installments(id)
        .await
        .map_err(|error| match error {
            StoreError::NotFound => (
                StatusCode::NOT_FOUND,
                "no loan for this application".to_string(),
            ),
            other => to_api_error(other),
        })?;
    Ok(Json(rows.into_iter().map(ScheduleRow::from).collect()))
}