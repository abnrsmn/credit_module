use chrono::NaiveDate;
use loan_core::{Installment, schedule};
use sqlx::Row;
use crate::ledger::post;
use crate::{Store, StoreError};

impl Store {
    /// Turns an approved application into a loan and saves its schedule.
    /// Returns the loan id.
    pub async fn release(
        &self,
        application_id: i64,
        released_on: NaiveDate,
        released_by: &str,
    ) -> Result<i64, StoreError> {
        let released_by = released_by.trim();
        if released_by.is_empty() || released_by == "system" {
            return Err(StoreError::MissingReviewerOrReason);
        }
        let mut tx = self.pool.begin().await?;

        let row = sqlx::query(
            "SELECT p.principal, p.annual_rate, p.term_months, d.outcome
             FROM applications p
             JOIN assessments a ON a.application_id = p.id
             LEFT JOIN decisions d ON d.assessment_id = a.id
             WHERE p.id = $1",
        )
        .bind(application_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::NotFound)?;

        if row.get::<Option<String>, _>("outcome").as_deref() != Some("approve") {
            return Err(StoreError::NotApproved);
        }
        let term =
            u32::try_from(row.get::<i64, _>("term_months")).map_err(|_| StoreError::BadLoan)?;
        let rows = schedule(
            row.get("principal"),
            row.get("annual_rate"),
            term,
            released_on,
        )
        .ok_or(StoreError::BadLoan)?;

        let loan_id: i64 = sqlx::query_scalar(
            "INSERT INTO loans (application_id, released_on, released_by)
             VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(application_id)
        .bind(released_on)
        .bind(released_by)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| match error.as_database_error() {
            Some(db) if db.is_unique_violation() => StoreError::AlreadyReleased,
            _ => StoreError::Database(error),
        })?;

        for item in &rows {
            sqlx::query(
                "INSERT INTO installments (loan_id, number, due_date, principal, interest)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(loan_id)
            .bind(i64::from(item.number))
            .bind(item.due_date)
            .bind(item.principal)
            .bind(item.interest)
            .execute(&mut *tx)
            .await?;
        }
        let entry = ledger_core::release(row.get("principal")).map_err(|_| StoreError::BadLoan)?;
        post(&mut tx, loan_id, &entry).await?;
        // Nothing is saved unless the loan and every installment are.
        tx.commit().await?;
        Ok(loan_id)
    }

    /// The saved schedule of a released application, oldest first.
    pub async fn installments(&self, application_id: i64) -> Result<Vec<Installment>, StoreError> {
        let rows = sqlx::query(
            "SELECT i.number, i.due_date, i.principal, i.interest,
                    (SUM(i.principal) OVER () - SUM(i.principal) OVER (ORDER BY i.number))::BIGINT
                        AS balance
             FROM installments i
             JOIN loans l ON l.id = i.loan_id
             WHERE l.application_id = $1
             ORDER BY i.number",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(StoreError::NotFound);
        }
        Ok(rows
            .iter()
            .map(|r| Installment {
                number: r.get::<i64, _>("number") as u32,
                due_date: r.get("due_date"),
                principal: r.get("principal"),
                interest: r.get("interest"),
                balance: r.get("balance"),
            })
            .collect())
    }
}