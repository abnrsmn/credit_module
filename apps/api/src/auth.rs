use std::time::Duration;

use axum::{
    extract::FromRequestParts,
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
};
use serde::Deserialize;

use crate::AppState;

/// Asks the identity service who a token belongs to.
#[derive(Clone)]
pub struct Identity {
    url: String,
    client: reqwest::Client,
}

impl Identity {
    pub fn new(url: &str) -> reqwest::Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(3))
            .no_proxy()
            .build()?;
        let url = format!("{}/me", url.trim_end_matches('/'));
        Ok(Identity { url, client })
    }
}

#[derive(Deserialize)]
struct Account {
    id: i64,
    role: String,
}

/// A handler that takes `Analyst` only runs for an analyst or an admin.
pub struct Analyst(pub String);

impl FromRequestParts<AppState> for Analyst {
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .filter(|value| value.starts_with("Bearer "))
            .ok_or(StatusCode::UNAUTHORIZED)?;

        // If identity cannot answer, nobody gets in.
        let unavailable = |error: reqwest::Error| {
            eprintln!("identity check failed: {error}");
            StatusCode::SERVICE_UNAVAILABLE
        };
        let response = state
            .identity
            .client
            .get(&state.identity.url)
            .header(AUTHORIZATION.as_str(), header)
            .send()
            .await
            .map_err(unavailable)?;
        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(StatusCode::UNAUTHORIZED);
        }
        let account: Account = response
            .error_for_status()
            .map_err(unavailable)?
            .json()
            .await
            .map_err(unavailable)?;

        match account.role.as_str() {
            "analyst" | "admin" => Ok(Analyst(format!("user-{}", account.id))),
            _ => Err(StatusCode::FORBIDDEN),
        }
    }
}