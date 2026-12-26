use risk_core::{Borrower, Decision, LoanRequest, assess_loan};
use storage::{Store, StoreError};

// Each test gets its own schema, so tests don't see each other's rows.
async fn store(schema: &str) -> Store {
    let base = std::env::var("TEST_DATABASE_URL").expect("set TEST_DATABASE_URL");
    let pool = sqlx::PgPool::connect(&base).await.unwrap();
    let reset = format!("DROP SCHEMA IF EXISTS {schema} CASCADE; CREATE SCHEMA {schema}");
    sqlx::raw_sql(sqlx::AssertSqlSafe(reset))
        .execute(&pool)
        .await
        .unwrap();
    Store::open(&format!("{base}?options=-csearch_path%3D{schema}"))
        .await
        .unwrap()
}

// Existing debt: 5,000 is approved, 15,000 reviewed, 25,000 declined.
async fn save(store: &Store, existing_debt: f64) -> (i64, Decision) {
    let borrower = Borrower {
        monthly_income: 60_000.0,
        existing_monthly_debt: existing_debt,
        utilization: 0.60,
        late_payments_12m: 0,
        years_employed: 5.0,
    };
    let loan = LoanRequest {
        principal: 100_000.0,
        term_months: 12,
        annual_rate: 0.18,
        collateral: 0.0,
    };
    let assessment = assess_loan(&borrower, &loan).unwrap();
    let id = store.save(&borrower, &loan, &assessment).await.unwrap();
    (id, assessment.decision)
}

#[tokio::test]
async fn automatic_decision_is_recorded() {
    let store = store("t_automatic").await;
    let (_, decision) = save(&store, 25_000.0).await;
    assert_eq!(decision, Decision::Decline);
    let row = &store.list().await.unwrap()[0];
    assert_eq!(row.outcome.as_deref(), Some("decline"));
    assert_eq!(row.decided_by.as_deref(), Some("system"));
    assert_eq!(row.principal, 100_000.0);
}

#[tokio::test]
async fn analyst_decides_a_review_only_once() {
    let store = store("t_analyst").await;
    let (id, decision) = save(&store, 15_000.0).await;
    assert_eq!(decision, Decision::Review);
    assert_eq!(store.list().await.unwrap()[0].outcome, None);

    store.review(id, true, "ana", "stable employer").await.unwrap();
    assert_eq!(
        store.list().await.unwrap()[0].outcome.as_deref(),
        Some("approve")
    );

    let again = store.review(id, false, "ben", "second thoughts").await;
    assert!(matches!(again, Err(StoreError::NotPendingReview)));
}

#[tokio::test]
async fn review_needs_a_reason_and_a_real_application() {
    let store = store("t_review").await;
    let (id, _) = save(&store, 15_000.0).await;
    let blank = store.review(id, true, "ana", "  ").await;
    assert!(matches!(blank, Err(StoreError::MissingReviewerOrReason)));
    let unknown = store.review(999, true, "ana", "ok").await;
    assert!(matches!(unknown, Err(StoreError::NotFound)));
}