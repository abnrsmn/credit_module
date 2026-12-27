use sqlx::PgPool;

use crate::password;

#[derive(Debug)]
pub enum UserError {
    InvalidEmail,
    WeakPassword,
    EmailTaken,
    Hashing,
    Database(sqlx::Error),
}

#[derive(Debug, PartialEq)]
pub struct User {
    pub id: i64,
    pub role: String,
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(include_str!("../schema.sql"))
        .execute(pool)
        .await?;
    Ok(())
}

fn normalize(email: &str) -> String {
    email.trim().to_lowercase()
}

/// New users are always applicants. Higher roles are granted separately.
pub async fn create(pool: &PgPool, email: &str, password: &str) -> Result<User, UserError> {
    let email = normalize(email);
    if !email.contains('@') || email.len() > 254 {
        return Err(UserError::InvalidEmail);
    }
    if !(12..=128).contains(&password.chars().count()) {
        return Err(UserError::WeakPassword);
    }
    let hash = password::hash(password).await.ok_or(UserError::Hashing)?;

    let (id, role): (i64, String) = sqlx::query_as(
        "WITH new AS (
             INSERT INTO users (email, password_hash) VALUES ($1, $2) RETURNING id, role
         ), logged AS (
             INSERT INTO audit_log (event, user_id) SELECT 'registered', id FROM new
         )
         SELECT id, role FROM new",
    )
    .bind(email)
    .bind(hash)
    .fetch_one(pool)
    .await
    .map_err(|error| match error.as_database_error() {
        Some(db) if db.is_unique_violation() => UserError::EmailTaken,
        _ => UserError::Database(error),
    })?;
    Ok(User { id, role })
}

/// None for an unknown email or a wrong password, so callers cannot tell which.
pub async fn check_login(
    pool: &PgPool,
    email: &str,
    password: &str,
) -> Result<Option<User>, UserError> {
    let row: Option<(i64, String, String)> =
        sqlx::query_as("SELECT id, role, password_hash FROM users WHERE email = $1")
            .bind(normalize(email))
            .fetch_optional(pool)
            .await
            .map_err(UserError::Database)?;

    let user = match row {
        Some((id, role, hash)) => password::verify(password, &hash)
            .await
            .then_some(User { id, role }),
        None => {
            // Do the same slow work, so timing does not reveal an unknown email.
            let _ = password::hash(password).await;
            None
        }
    };

    let event = if user.is_some() {
        "login_ok"
    } else {
        "login_failed"
    };
    sqlx::query("INSERT INTO audit_log (event, user_id, detail) VALUES ($1, $2, left($3, 254))")
        .bind(event)
        .bind(user.as_ref().map(|user| user.id))
        .bind(normalize(email))
        .execute(pool)
        .await
        .map_err(UserError::Database)?;
    Ok(user)
}

/// Returns false if there is no user with that email.
pub async fn set_role(pool: &PgPool, email: &str, role: &str) -> Result<bool, sqlx::Error> {
    // One statement, so a role never changes without its log entry.
    let changed = sqlx::query(
        "WITH changed AS (
             UPDATE users SET role = $1 WHERE email = $2 RETURNING id
         )
         INSERT INTO audit_log (event, user_id, detail)
         SELECT 'role_changed', id, $1 FROM changed",
    )
    .bind(role)
    .bind(normalize(email))
    .execute(pool)
    .await?;
    Ok(changed.rows_affected() == 1)
}