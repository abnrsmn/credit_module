use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use risk_core::assess_loan;
use storage::StoreError;

use crate::AppState;
use crate::auth::Analyst;
use crate::dto::{ApplicationRow, Created, NewApplication, Outcome, Review};

type ApiError = (StatusCode, String);

pub(crate) fn to_api_error(error: StoreError) -> ApiError {
    let (status, message) = match error {
        StoreError::NotFound => (StatusCode::NOT_FOUND, "no such application"),
        StoreError::NotPendingReview => (StatusCode::CONFLICT, "already decided"),
        StoreError::MissingReviewerOrReason => (StatusCode::BAD_REQUEST, "reason is required"),
        StoreError::NotApproved => (StatusCode::CONFLICT, "application is not approved"),
        StoreError::AlreadyReleased => (StatusCode::CONFLICT, "loan already released"),
        StoreError::BadLoan => (StatusCode::UNPROCESSABLE_ENTITY, "cannot schedule this loan"),
        StoreError::InvalidPayment => (StatusCode::UNPROCESSABLE_ENTITY, "payment not accepted"),
        StoreError::DuplicatePayment => (StatusCode::CONFLICT, "reference already used"),
        StoreError::Database(error) => {
            eprintln!("database error: {error}");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal error")
        }
    };
    (status, message.to_string())
}

pub async fn health() -> &'static str {
    "ok"
}

// 3.3: assess and save
pub async fn create_application(
    State(state): State<AppState>,
    Json(body): Json<NewApplication>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let (borrower, loan) = body.split();
    let assessment = assess_loan(&borrower, &loan)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("invalid {}", e.0)))?;
    let id = state
        .store
        .save(&borrower, &loan, &assessment)
        .await
        .map_err(to_api_error)?;
    Ok((StatusCode::CREATED, Json(Created::new(id, &assessment))))
}

pub async fn list_applications(
    _analyst: Analyst,
    State(state): State<AppState>,
) -> Result<Json<Vec<ApplicationRow>>, ApiError> {
    let rows = state.store.list().await.map_err(to_api_error)?;
    Ok(Json(rows.into_iter().map(ApplicationRow::from).collect()))
}

// 3.4: analyst review
pub async fn review(
    Analyst(name): Analyst,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Review>,
) -> Result<StatusCode, ApiError> {
    let approve = matches!(body.outcome, Outcome::Approve);
    state
        .store
        .review(id, approve, &name, &body.reason)
        .await
        .map_err(to_api_error)?;
    Ok(StatusCode::NO_CONTENT)
}