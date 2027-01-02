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

/// A released loan of ₱100,000 at 18% for 12 months.
async fn released(store: &Store) -> i64 {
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
    let id = store.save(&borrower, &loan, &assessment).await.unwrap();
    store
        .review(id, true, "ana", "stable employer")
        .await
        .unwrap();
    let day = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
    store.release(id, day, "ana").await.unwrap();
    id
}

#[tokio::test]
async fn payment_is_split_and_posted() {
    let store = store("t_pay").await;
    let id = released(&store).await;
    let receipt = store.pay(id, 916_800, "OR-1", "ana").await.unwrap();
    assert_eq!((receipt.interest, receipt.principal), (150_000, 766_800));
    assert_eq!(
        store.balances().await.unwrap(),
        [
            ("cash".to_string(), -9_083_200),
            ("interest_income".to_string(), -150_000),
            ("loans_receivable".to_string(), 9_233_200),
        ]
    );
}

#[tokio::test]
async fn the_same_reference_is_posted_once() {
    let store = store("t_dup").await;
    let id = released(&store).await;
    store.pay(id, 100_000, "OR-1", "ana").await.unwrap();
    let again = store.pay(id, 100_000, "OR-1", "ana").await;
    assert!(matches!(again, Err(StoreError::DuplicatePayment)));
}

#[tokio::test]
async fn two_payments_at_once_cannot_overpay() {
    let store = store("t_race").await;
    let id = released(&store).await;
    // Each is more than half of what is owed, so only one can fit.
    let (first, second) = tokio::join!(
        store.pay(id, 6_000_000, "OR-1", "ana"),
        store.pay(id, 6_000_000, "OR-2", "ben"),
    );
    assert_eq!(usize::from(first.is_ok()) + usize::from(second.is_ok()), 1);
}

#[tokio::test]
async fn bad_payments_are_refused() {
    let store = store("t_badpay").await;
    let unknown = store.pay(999, 100, "OR-1", "ana").await;
    assert!(matches!(unknown, Err(StoreError::NotFound)));
    let id = released(&store).await;
    for (amount, reference) in [(0, "OR-2"), (100_000_000, "OR-3"), (100, "  ")] {
        let result = store.pay(id, amount, reference, "ana").await;
        assert!(matches!(result, Err(StoreError::InvalidPayment)));
    }
}