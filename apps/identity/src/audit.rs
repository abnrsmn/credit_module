use sqlx::PgPool;

/// The newest entries first, one readable line each.
pub async fn recent(pool: &PgPool, limit: i64) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT concat_ws('  ', to_char(happened_at, 'YYYY-MM-DD HH24:MI:SS'),
                          event, 'user=' || user_id, nullif(detail, ''))
         FROM audit_log ORDER BY id DESC LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}