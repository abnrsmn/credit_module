use chrono::NaiveDate;
use risk_core::{Borrower, LoanRequest, assess_loan};
use storage::{Store, StoreError};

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

/// Saves an application that waits for an analyst.
async fn pending(store: &Store) -> i64 {
    let borrower = Borrower {
        monthly_income: 60_000.0,
        existing_monthly_debt: 15_000.0,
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
    store.save(&borrower, &loan, &assessment).await.unwrap()
}

async fn approved(store: &Store) -> i64 {
    let id = pending(store).await;
    store
        .review(id, true, "ana", "stable employer")
        .await
        .unwrap();
    id
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
}

#[tokio::test]
async fn release_saves_the_whole_schedule() {
    let store = store("t_release").await;
    let id = approved(&store).await;
    store.release(id, today(), "ana").await.unwrap();

    let rows = store.installments(id).await.unwrap();
    assert_eq!(rows.len(), 12);
    assert_eq!(rows[0].payment(), 916_800);
    assert_eq!(rows.iter().map(|r| r.principal).sum::<i64>(), 10_000_000);
    assert_eq!(rows[0].balance, 10_000_000 - rows[0].principal);
    assert_eq!(rows[11].balance, 0);
}

#[tokio::test]
async fn a_loan_is_released_only_once() {
    let store = store("t_twice").await;
    let id = approved(&store).await;
    store.release(id, today(), "ana").await.unwrap();
    let again = store.release(id, today(), "ana").await;
    assert!(matches!(again, Err(StoreError::AlreadyReleased)));
}

#[tokio::test]
async fn only_approved_applications_are_released() {
    let store = store("t_unapproved").await;
    let id = pending(&store).await;
    let waiting = store.release(id, today(), "ana").await;
    assert!(matches!(waiting, Err(StoreError::NotApproved)));
    let unknown = store.release(999, today(), "ana").await;
    assert!(matches!(unknown, Err(StoreError::NotFound)));
    let none = store.installments(id).await;
    assert!(matches!(none, Err(StoreError::NotFound)));
}
#[tokio::test]
async fn release_is_posted_to_the_ledger_once() {
    let store = store("t_ledger").await;
    let id = approved(&store).await;
    assert!(store.balances().await.unwrap().is_empty());

    store.release(id, today(), "ana").await.unwrap();
    // The refused second release must not post again.
    assert!(store.release(id, today(), "ana").await.is_err());

    assert_eq!(
        store.balances().await.unwrap(),
        [
            ("cash".to_string(), -10_000_000),
            ("loans_receivable".to_string(), 10_000_000),
        ]
    );
}