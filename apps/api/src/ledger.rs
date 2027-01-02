use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;

use crate::AppState;
use crate::auth::Analyst;
use crate::handlers::to_api_error;

#[derive(Serialize)]
pub struct AccountBalance {
    account: String,
    /// Pesos. Positive is a debit balance, negative a credit balance.
    balance: f64,
}

#[derive(Serialize)]
pub struct TrialBalance {
    accounts: Vec<AccountBalance>,
    /// False means the books are broken.
    balanced: bool,
}

pub async fn trial_balance(
    _analyst: Analyst,
    State(state): State<AppState>,
) -> Result<Json<TrialBalance>, (StatusCode, String)> {
    let rows = state.store.balances().await.map_err(to_api_error)?;
    // Checked in centavos, so no rounding can hide a difference.
    let balanced = rows.iter().map(|(_, centavos)| centavos).sum::<i64>() == 0;
    let accounts = rows
        .into_iter()
        .map(|(account, centavos)| AccountBalance {
            account,
            balance: centavos as f64 / 100.0,
        })
        .collect();
    Ok(Json(TrialBalance { accounts, balanced }))
}