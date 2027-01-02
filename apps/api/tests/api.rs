use api::{AppState, Identity, router};
use axum::{
    Json, Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode},
    routing::get,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use storage::Store;
use tower::ServiceExt;

const TOKEN: &str = "analyst-token";

/// A stand-in for the identity service with two fixed tokens.
async fn fake_identity() -> String {
    async fn me(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
        match headers.get("authorization").and_then(|v| v.to_str().ok()) {
            Some("Bearer analyst-token") => Ok(Json(json!({"id": 7, "role": "analyst"}))),
            Some("Bearer applicant-token") => Ok(Json(json!({"id": 8, "role": "applicant"}))),
            _ => Err(StatusCode::UNAUTHORIZED),
        }
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().route("/me", get(me));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

async fn app(schema: &str) -> Router {
    app_with(schema, &fake_identity().await).await
}

async fn app_with(schema: &str, identity_url: &str) -> Router {
    let base = std::env::var("TEST_DATABASE_URL").expect("set TEST_DATABASE_URL");
    let pool = sqlx::PgPool::connect(&base).await.unwrap();
    let reset = format!("DROP SCHEMA IF EXISTS {schema} CASCADE; CREATE SCHEMA {schema}");
    sqlx::raw_sql(sqlx::AssertSqlSafe(reset))
        .execute(&pool)
        .await
        .unwrap();
    let url = format!("{base}?options=-csearch_path%3D{schema}");
    router(AppState {
        store: Store::open(&url).await.unwrap(),
        identity: Identity::new(identity_url).unwrap(),
    })
}
/// Sends one request without opening a network port.
async fn send(
    app: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let request = match body {
        Some(json) => request
            .header("content-type", "application/json")
            .body(Body::from(json.to_string())),
        None => request.body(Body::empty()),
    };
    let response = app.clone().oneshot(request.unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn application(existing_debt: f64) -> Value {
    json!({
        "monthly_income": 60000, "existing_monthly_debt": existing_debt,
        "utilization": 0.6, "late_payments_12m": 0, "years_employed": 5,
        "principal": 100000, "term_months": 12, "annual_rate": 0.18, "collateral": 0
    })
}

#[tokio::test]
async fn creates_and_rejects_applications() {
    let app = app("t_api_create").await;
    let good = Some(application(5000.0));
    let (status, body) = send(&app, "POST", "/applications", None, good).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["id"], 1);

    let mut bad = application(5000.0);
    bad["term_months"] = json!(0);
    let (status, _) = send(&app, "POST", "/applications", None, Some(bad)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn analyst_routes_need_a_valid_token() {
    let app = app("t_api_auth").await;
    for token in [None, Some("wrong-token-000000")] {
        let (status, _) = send(&app, "GET", "/applications", token, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn analyst_reviews_once() {
    let app = app("t_api_review").await;
    let pending = Some(application(15000.0));
    send(&app, "POST", "/applications", None, pending).await;

    let review = json!({"outcome": "approve", "reason": "stable employer"});
    let path = "/applications/1/review";
    let (status, _) = send(&app, "POST", path, Some(TOKEN), Some(review.clone())).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(&app, "POST", path, Some(TOKEN), Some(review)).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (_, rows) = send(&app, "GET", "/applications", Some(TOKEN), None).await;
    assert_eq!(rows[0]["decided_by"], "user-7");
}

#[tokio::test]
async fn only_analysts_get_in() {
    let app = app("t_api_role").await;
    let token = Some("applicant-token");
    let (status, _) = send(&app, "GET", "/applications", token, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn closed_when_identity_is_down() {
    // Nothing listens on port 1.
    let app = app_with("t_api_down", "http://127.0.0.1:1").await;
    let (status, _) = send(&app, "GET", "/applications", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}
#[tokio::test]
async fn approved_loan_is_released_with_a_schedule() {
    let app = app("t_api_release").await;
    let pending = Some(application(15000.0));
    send(&app, "POST", "/applications", None, pending).await;
    let release = "/applications/1/release";
    let schedule = "/applications/1/schedule";

    let (status, _) = send(&app, "POST", release, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = send(&app, "GET", schedule, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let review = json!({"outcome": "approve", "reason": "stable employer"});
    let path = "/applications/1/review";
    send(&app, "POST", path, Some(TOKEN), Some(review)).await;

    let applicant = Some("applicant-token");
    let (status, _) = send(&app, "POST", release, applicant, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, body) = send(&app, "POST", release, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["loan_id"], 1);
    let (status, _) = send(&app, "POST", release, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, list) = send(&app, "GET", "/applications", Some(TOKEN), None).await;
    assert_eq!(list[0]["released"], true);
    let (status, rows) = send(&app, "GET", schedule, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rows.as_array().unwrap().len(), 12);
    assert_eq!(rows[0]["payment"], 9168.0);
    assert_eq!(rows[11]["balance"], 0.0);
}

#[tokio::test]
async fn analysts_see_a_balanced_ledger() {
    let app = app("t_api_ledger").await;
    let pending = Some(application(15000.0));
    send(&app, "POST", "/applications", None, pending).await;
    let review = json!({"outcome": "approve", "reason": "stable employer"});
    let path = "/applications/1/review";
    send(&app, "POST", path, Some(TOKEN), Some(review)).await;
    let release = "/applications/1/release";
    send(&app, "POST", release, Some(TOKEN), None).await;

    let applicant = Some("applicant-token");
    let (status, _) = send(&app, "GET", "/accounts", applicant, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, body) = send(&app, "GET", "/accounts", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["balanced"], true);
    assert_eq!(
        body["accounts"],
        json!([
            {"account": "cash", "balance": -100000.0},
            {"account": "loans_receivable", "balance": 100000.0}
        ])
    );
}
#[tokio::test]
async fn analysts_record_payments() {
    let app = app("t_api_pay").await;
    let pending = Some(application(15000.0));
    send(&app, "POST", "/applications", None, pending).await;
    let review = json!({"outcome": "approve", "reason": "stable employer"});
    let path = "/applications/1/review";
    send(&app, "POST", path, Some(TOKEN), Some(review)).await;

    let payments = "/applications/1/payments";
    let body = json!({"amount": 9168.0, "reference": "OR-1"});
    let (status, _) = send(&app, "POST", payments, Some(TOKEN), Some(body.clone())).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let release = "/applications/1/release";
    send(&app, "POST", release, Some(TOKEN), None).await;

    let applicant = Some("applicant-token");
    let (status, _) = send(&app, "POST", payments, applicant, Some(body.clone())).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, receipt) = send(&app, "POST", payments, Some(TOKEN), Some(body.clone())).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(receipt["interest"], 1500.0);
    assert_eq!(receipt["principal"], 7668.0);
    let (status, _) = send(&app, "POST", payments, Some(TOKEN), Some(body)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let odd = json!({"amount": 10.005, "reference": "OR-2"});
    let (status, _) = send(&app, "POST", payments, Some(TOKEN), Some(odd)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, history) = send(&app, "GET", payments, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(history["payments"].as_array().unwrap().len(), 1);
    assert_eq!(history["payments"][0]["received_by"], "user-7");
    assert_eq!(history["outstanding"], 100847.99);
}