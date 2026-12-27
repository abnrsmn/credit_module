use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::users::User;

/// The database keeps only this digest, so a leaked table cannot be used to log in.
fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn new_token() -> Option<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Starts a session that ends after 8 hours and returns its token.
pub async fn start(pool: &PgPool, user_id: i64) -> Result<String, sqlx::Error> {
    let token = new_token().ok_or_else(|| sqlx::Error::Protocol("no randomness".into()))?;
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at)
         VALUES ($1, $2, now() + interval '8 hours')",
    )
    .bind(digest(&token))
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(token)
}

/// The user behind a token, or None if it is unknown, expired or logged out.
pub async fn find(pool: &PgPool, token: &str) -> Result<Option<User>, sqlx::Error> {
    let row: Option<(i64, String)> = sqlx::query_as(
        "SELECT users.id, users.role FROM sessions
         JOIN users ON users.id = sessions.user_id
         WHERE token_hash = $1 AND expires_at > now()",
    )
    .bind(digest(token))
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id, role)| User { id, role }))
}

pub async fn end(pool: &PgPool, token: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH ended AS (
             DELETE FROM sessions WHERE token_hash = $1 RETURNING user_id
         )
         INSERT INTO audit_log (event, user_id) SELECT 'logout', user_id FROM ended",
    )
    .bind(digest(token))
    .execute(pool)
    .await?;
    Ok(())
}