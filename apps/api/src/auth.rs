use std::collections::HashMap;

use axum::{
    extract::FromRequestParts,
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
};

use crate::AppState;

/// A handler that takes `Analyst` can only run with a valid token.
pub struct Analyst(pub String);

impl FromRequestParts<AppState> for Analyst {
    type Rejection = StatusCode;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .and_then(|token| state.analysts.get(token))
            .map(|name| Analyst(name.clone()))
            .ok_or(StatusCode::UNAUTHORIZED)
    }
}

/// Reads "ana:token1,ben:token2". Tokens under 16 characters are refused.
pub fn parse_tokens(text: &str) -> Option<HashMap<String, String>> {
    text.split(',')
        .map(|pair| {
            let (name, token) = pair.trim().split_once(':')?;
            (!name.is_empty() && name != "system" && token.len() >= 16)
                .then(|| (token.to_string(), name.to_string()))
        })
        .collect()
}