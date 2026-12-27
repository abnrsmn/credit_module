use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::{
    sessions,
    users::{self, User, UserError},
};

type Failure = (StatusCode, &'static str);

#[derive(Deserialize)]
struct Credentials {
    email: String,
    password: String,
}

#[derive(Serialize)]
struct Account {
    id: i64,
    role: String,
}

#[derive(Serialize)]
struct LoggedIn {
    token: String,
    role: String,
}

impl From<User> for Account {
    fn from(user: User) -> Self {
        Account {
            id: user.id,
            role: user.role,
        }
    }
}

pub fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me))
        .with_state(pool)
}

/// Details go to the server log, never to the caller.
fn internal(error: impl std::fmt::Debug) -> Failure {
    eprintln!("internal error: {error:?}");
    (StatusCode::INTERNAL_SERVER_ERROR, "something went wrong")
}

fn bearer(headers: &HeaderMap) -> Result<&str, Failure> {
    headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or((StatusCode::UNAUTHORIZED, "missing token"))
}

/// Healthy only if the database answers too.
async fn health(State(pool): State<PgPool>) -> Result<&'static str, Failure> {
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .map_err(|error| {
            eprintln!("health check failed: {error}");
            (StatusCode::SERVICE_UNAVAILABLE, "database unavailable")
        })?;
    Ok("ok")
}

async fn register(
    State(pool): State<PgPool>,
    Json(body): Json<Credentials>,
) -> Result<(StatusCode, Json<Account>), Failure> {
    let user = users::create(&pool, &body.email, &body.password)
        .await
        .map_err(|error| match error {
            UserError::InvalidEmail => (StatusCode::UNPROCESSABLE_ENTITY, "invalid email"),
            UserError::WeakPassword => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "password must be 12 to 128 characters",
            ),
            UserError::EmailTaken => (StatusCode::CONFLICT, "email already registered"),
            other => internal(other),
        })?;
    Ok((StatusCode::CREATED, Json(user.into())))
}

async fn login(
    State(pool): State<PgPool>,
    Json(body): Json<Credentials>,
) -> Result<Json<LoggedIn>, Failure> {
    let user = users::check_login(&pool, &body.email, &body.password)
        .await
        .map_err(internal)?
        .ok_or((StatusCode::UNAUTHORIZED, "wrong email or password"))?;
    let token = sessions::start(&pool, user.id).await.map_err(internal)?;
    Ok(Json(LoggedIn {
        token,
        role: user.role,
    }))
}

async fn me(State(pool): State<PgPool>, headers: HeaderMap) -> Result<Json<Account>, Failure> {
    let user = sessions::find(&pool, bearer(&headers)?)
        .await
        .map_err(internal)?
        .ok_or((StatusCode::UNAUTHORIZED, "invalid or expired token"))?;
    Ok(Json(user.into()))
}

async fn logout(State(pool): State<PgPool>, headers: HeaderMap) -> Result<StatusCode, Failure> {
    sessions::end(&pool, bearer(&headers)?)
        .await
        .map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}