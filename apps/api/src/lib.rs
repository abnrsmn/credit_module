mod auth;
mod dto;
mod handlers;

use std::collections::HashMap;
use std::sync::Arc;

use axum::{
    Router,
    routing::{get, post},
};
use storage::Store;

pub use auth::parse_tokens;

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    /// token -> analyst name
    pub analysts: Arc<HashMap<String, String>>,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(handlers::health))
        .route(
            "/applications",
            get(handlers::list_applications).post(handlers::create_application),
        )
        .route("/applications/{id}/review", post(handlers::review))
        .with_state(state)
}