use ledger_core::{Account, Entry, Side};
use sqlx::{PgConnection, Row};

use crate::{Store, StoreError};

fn account_code(account: Account) -> &'static str {
    match account {
        Account::Cash => "cash",
        Account::LoansReceivable => "loans_receivable",
        Account::InterestIncome => "interest_income",
    }
}

/// Writes an entry using the caller's transaction, so it is saved only if the
/// event it records is saved too.
pub(crate) async fn post(
    conn: &mut PgConnection,
    loan_id: i64,
    entry: &Entry,
) -> Result<(), sqlx::Error> {
    let entry_id: i64 = sqlx::query_scalar(
        "INSERT INTO journal_entries (loan_id, description) VALUES ($1, $2) RETURNING id",
    )
    .bind(loan_id)
    .bind(entry.description())
    .fetch_one(&mut *conn)
    .await?;

    for line in entry.lines() {
        let side = match line.side {
            Side::Debit => "debit",
            Side::Credit => "credit",
        };
        sqlx::query(
            "INSERT INTO journal_lines (entry_id, account, side, amount) VALUES ($1, $2, $3, $4)",
        )
        .bind(entry_id)
        .bind(account_code(line.account))
        .bind(side)
        .bind(line.amount)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

impl Store {
    /// Debits minus credits per account, in centavos.
    pub async fn balances(&self) -> Result<Vec<(String, i64)>, StoreError> {
        let rows = sqlx::query(
            "SELECT account,
                    SUM(CASE side WHEN 'debit' THEN amount ELSE -amount END)::BIGINT AS balance
             FROM journal_lines GROUP BY account ORDER BY account",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| (r.get("account"), r.get("balance")))
            .collect())
    }
}