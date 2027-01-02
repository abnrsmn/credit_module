mod auth;
mod dto;
mod handlers;
mod loans;
mod ledger;
mod payments;

use axum::{
    Router,
    routing::{get, post},
};
use storage::Store;

pub use auth::Identity;

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub identity: Identity,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(handlers::health))
        .route(
            "/applications",
            get(handlers::list_applications).post(handlers::create_application),
        )
        .route("/applications/{id}/review", post(handlers::review))
        .route("/applications/{id}/release", post(loans::release))
        .route("/applications/{id}/schedule", get(loans::schedule))
        .route("/accounts", get(ledger::trial_balance))
        .route(
            "/applications/{id}/payments",
            get(payments::history).post(payments::pay),
        )
        .with_state(state)
}