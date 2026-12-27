use identity::{sessions, users};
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

#[tokio::test]
async fn account_events_are_recorded() {
    let pool = database("t_audit").await;
    let password = "correct horse battery";
    let user = users::create(&pool, "ana@example.com", password)
        .await
        .unwrap();
    users::check_login(&pool, "ana@example.com", "wrong password!")
        .await
        .unwrap();
    users::check_login(&pool, "ana@example.com", password)
        .await
        .unwrap();
    users::set_role(&pool, "ana@example.com", "analyst")
        .await
        .unwrap();
    let token = sessions::start(&pool, user.id).await.unwrap();
    sessions::end(&pool, &token).await.unwrap();

    let events: Vec<String> = sqlx::query_scalar("SELECT event FROM audit_log ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        events,
        [
            "registered",
            "login_failed",
            "login_ok",
            "role_changed",
            "logout"
        ]
    );
}

#[tokio::test]
async fn entries_cannot_be_changed_or_removed() {
    let pool = database("t_append").await;
    users::create(&pool, "ana@example.com", "correct horse battery")
        .await
        .unwrap();
    for sql in [
        "UPDATE audit_log SET event = 'x'",
        "DELETE FROM audit_log",
        "TRUNCATE audit_log",
    ] {
        assert!(sqlx::query(sql).execute(&pool).await.is_err(), "{sql}");
    }
}