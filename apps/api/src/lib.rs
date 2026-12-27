mod auth;
mod dto;
mod handlers;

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
        .with_state(state)
}