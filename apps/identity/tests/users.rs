use identity::users::{self, UserError};
use sqlx::PgPool;

async fn database(schema: &str) -> PgPool {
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
    pool
}

const PASSWORD: &str = "correct horse battery";

#[tokio::test]
async fn password_is_stored_as_a_hash() {
    let pool = database("t_hash").await;
    users::create(&pool, "ana@example.com", PASSWORD)
        .await
        .unwrap();
    let (hash,): (String,) = sqlx::query_as("SELECT password_hash FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(hash.starts_with("$argon2id$"));
    assert!(!hash.contains(PASSWORD));
}

#[tokio::test]
async fn only_the_right_password_logs_in() {
    let pool = database("t_login").await;
    let created = users::create(&pool, " Ana@Example.com ", PASSWORD)
        .await
        .unwrap();
    assert_eq!(created.role, "applicant");

    let ok = users::check_login(&pool, "ana@example.com", PASSWORD)
        .await
        .unwrap();
    assert_eq!(ok, Some(created));
    let wrong = users::check_login(&pool, "ana@example.com", "wrong password!")
        .await
        .unwrap();
    assert_eq!(wrong, None);
    let unknown = users::check_login(&pool, "ben@example.com", PASSWORD)
        .await
        .unwrap();
    assert_eq!(unknown, None);
}

#[tokio::test]
async fn bad_accounts_are_refused() {
    let pool = database("t_refuse").await;
    let short = users::create(&pool, "ana@example.com", "short").await;
    assert!(matches!(short, Err(UserError::WeakPassword)));
    let email = users::create(&pool, "not-an-email", PASSWORD).await;
    assert!(matches!(email, Err(UserError::InvalidEmail)));

    users::create(&pool, "ana@example.com", PASSWORD)
        .await
        .unwrap();
    let again = users::create(&pool, "ANA@example.com", PASSWORD).await;
    assert!(matches!(again, Err(UserError::EmailTaken)));
}

#[tokio::test]
async fn roles_can_be_granted() {
    let pool = database("t_roles").await;
    users::create(&pool, "ana@example.com", PASSWORD)
        .await
        .unwrap();
    assert!(users::set_role(&pool, "Ana@example.com", "analyst").await.unwrap());
    assert!(!users::set_role(&pool, "ben@example.com", "analyst").await.unwrap());
    assert!(users::set_role(&pool, "ana@example.com", "boss").await.is_err());
}