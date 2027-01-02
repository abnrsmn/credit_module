use loan_core::allocate;
use sqlx::Row;
use crate::ledger::post;
use crate::{Store, StoreError};

/// What one payment was used for, in centavos.
#[derive(Debug, PartialEq)]
pub struct Receipt {
    pub payment_id: i64,
    pub interest: i64,
    pub principal: i64,
}

impl Store {
    /// Records money received for a released loan and posts it to the ledger.
    pub async fn pay(
        &self,
        application_id: i64,
        amount: i64,
        reference: &str,
        received_by: &str,
    ) -> Result<Receipt, StoreError> {
        let (reference, received_by) = (reference.trim(), received_by.trim());
        if reference.is_empty() || received_by.is_empty() {
            return Err(StoreError::InvalidPayment);
        }
        let schedule = self.installments(application_id).await?;
        let mut tx = self.pool.begin().await?;

        // Locks this loan, so two payments cannot both read the same "paid so far".
        let loan_id: i64 =
            sqlx::query_scalar("SELECT id FROM loans WHERE application_id = $1 FOR UPDATE")
                .bind(application_id)
                .fetch_one(&mut *tx)
                .await?;

        let seen: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM payments WHERE reference = $1)")
                .bind(reference)
                .fetch_one(&mut *tx)
                .await?;
        if seen {
            return Err(StoreError::DuplicatePayment);
        }

        let paid_before: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(interest + principal), 0)::BIGINT FROM payments WHERE loan_id = $1",
        )
        .bind(loan_id)
        .fetch_one(&mut *tx)
        .await?;

        let applied =
            allocate(&schedule, paid_before, amount).map_err(|_| StoreError::InvalidPayment)?;
        let interest: i64 = applied.iter().map(|part| part.interest).sum();
        let principal: i64 = applied.iter().map(|part| part.principal).sum();

        let payment_id: i64 = sqlx::query_scalar(
            "INSERT INTO payments (loan_id, reference, interest, principal, received_by)
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(loan_id)
        .bind(reference)
        .bind(interest)
        .bind(principal)
        .bind(received_by)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| match error.as_database_error() {
            // The same reference arrived for another loan at the same moment.
            Some(db) if db.is_unique_violation() => StoreError::DuplicatePayment,
            _ => StoreError::Database(error),
        })?;

        let entry = ledger_core::repayment(principal, interest)
            .map_err(|_| StoreError::InvalidPayment)?;
        post(&mut tx, loan_id, &entry).await?;

        tx.commit().await?;
        Ok(Receipt {
            payment_id,
            interest,
            principal,
        })
    }
}

#[derive(Debug)]
pub struct PaymentRow {
    pub reference: String,
    pub interest: i64,
    pub principal: i64,
    pub received_by: String,
}

/// A loan's payments, oldest first, and what is still owed, in centavos.
#[derive(Debug)]
pub struct History {
    pub outstanding: i64,
    pub payments: Vec<PaymentRow>,
}

impl Store {
    pub async fn history(&self, application_id: i64) -> Result<History, StoreError> {
        // Fails with NotFound when no loan was released.
        let scheduled: i64 = self
            .installments(application_id)
            .await?
            .iter()
            .map(|item| item.payment())
            .sum();
        let rows = sqlx::query(
            "SELECT p.reference, p.interest, p.principal, p.received_by
             FROM payments p
             JOIN loans l ON l.id = p.loan_id
             WHERE l.application_id = $1
             ORDER BY p.id",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?;
        let payments: Vec<PaymentRow> = rows
            .iter()
            .map(|r| PaymentRow {
                reference: r.get("reference"),
                interest: r.get("interest"),
                principal: r.get("principal"),
                received_by: r.get("received_by"),
            })
            .collect();
        let paid: i64 = payments.iter().map(|p| p.interest + p.principal).sum();
        Ok(History {
            outstanding: scheduled - paid,
            payments,
        })
    }
}