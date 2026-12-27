use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use identity::{api, users};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn app(schema: &str) -> (Router, PgPool) {
    let base = std::env::var("TEST_IDENTITY_DATABASE_URL").expect("set TEST_IDENTITY_DATABASE_URL");
    let admin = PgPool::connect(&base).await.unwrap();
    let reset = format!("DROP SCHEMA IF EXISTS {schema} CASCADE; CREATE SCHEMA {schema}");
    sqlx::raw_sql(sqlx::AssertSqlSafe(reset))
        .execute(&admin)
        .await
        .unwrap();
    let url = format!("{base}?options=-csearch_path%3D{schema}");
    let pool = PgPool::connect(&url).await.unwrap();
    users::migrate(&pool).await.unwrap();
    (api::router(pool.clone()), pool)
}

async fn send(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 10_000).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

fn ana() -> Value {
    json!({ "email": "ana@example.com", "password": "correct horse battery" })
}

#[tokio::test]
async fn register_login_me_logout() {
    let (app, _) = app("t_flow").await;
    let (status, _) = send(&app, "POST", "/register", "", ana()).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = send(&app, "POST", "/register", "", ana()).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, body) = send(&app, "POST", "/login", "", ana()).await;
    assert_eq!(status, StatusCode::OK);
    let token = body["token"].as_str().unwrap().to_string();

    let (status, body) = send(&app, "GET", "/me", &token, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["role"], "applicant");

    let (status, _) = send(&app, "POST", "/logout", &token, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(&app, "GET", "/me", &token, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn bad_or_expired_tokens_are_refused() {
    let (app, pool) = app("t_expiry").await;
    send(&app, "POST", "/register", "", ana()).await;
    let wrong = json!({ "email": "ana@example.com", "password": "wrong password!" });
    let (status, _) = send(&app, "POST", "/login", "", wrong).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = send(&app, "GET", "/me", "made-up", Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (_, body) = send(&app, "POST", "/login", "", ana()).await;
    let token = body["token"].as_str().unwrap();
    sqlx::query("UPDATE sessions SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = send(&app, "GET", "/me", token, Value::Null).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}